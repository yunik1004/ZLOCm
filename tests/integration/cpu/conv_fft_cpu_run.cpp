// MIOpen's `fft` solver on the CPU (`fft::GetSolution`, `projects/miopen/src/solver/conv/fft.cpp:47-111` and
// `:205-507`): its workspace, the seven kernels with their launch shapes and arguments, each work-item of a group a
// thread, groups one after another. The kernels are the GPU's source compiled for the CPU (`conv_fft_cpu.cpp`).
#include <barrier>
#include <cstdint>
#include <cstring>
#include <string>
#include <thread>
#include <vector>

struct CffDim {
    unsigned x, y, z;
};
thread_local CffDim cff_tid, cff_bid;
static std::barrier<>* cff_group_barrier;
void cff_host_barrier() { cff_group_barrier->arrive_and_wait(); }

struct CffParams {
    int batch, nfilter, channels, halfw;
};

typedef int (*Entry)(const char*, void* const*);
#define CFF_VARIANT(n) extern "C" int n(const char*, void* const*);
CFF_VARIANT(zlocm_fft_cpu_7_f_c0)
CFF_VARIANT(zlocm_fft_cpu_7_f_c2)
CFF_VARIANT(zlocm_fft_cpu_7_b_c0)
CFF_VARIANT(zlocm_fft_cpu_7_b_c2)
CFF_VARIANT(zlocm_fft_cpu_14_f_c0)
CFF_VARIANT(zlocm_fft_cpu_14_f_c2)
CFF_VARIANT(zlocm_fft_cpu_14_b_c0)
CFF_VARIANT(zlocm_fft_cpu_14_b_c2)
CFF_VARIANT(zlocm_fft_cpu_27_f_c0)
CFF_VARIANT(zlocm_fft_cpu_27_f_c1)
CFF_VARIANT(zlocm_fft_cpu_27_b_c0)
CFF_VARIANT(zlocm_fft_cpu_27_b_c1)
CFF_VARIANT(zlocm_fft_cpu_28_f_c0)
CFF_VARIANT(zlocm_fft_cpu_28_f_c2)
CFF_VARIANT(zlocm_fft_cpu_28_b_c0)
CFF_VARIANT(zlocm_fft_cpu_28_b_c2)

static Entry entry(int img, bool bwd, int choice)
{
    const Entry e[4][2][2] = {
        {{zlocm_fft_cpu_7_f_c0, zlocm_fft_cpu_7_f_c2}, {zlocm_fft_cpu_7_b_c0, zlocm_fft_cpu_7_b_c2}},
        {{zlocm_fft_cpu_14_f_c0, zlocm_fft_cpu_14_f_c2}, {zlocm_fft_cpu_14_b_c0, zlocm_fft_cpu_14_b_c2}},
        {{zlocm_fft_cpu_27_f_c0, zlocm_fft_cpu_27_f_c1}, {zlocm_fft_cpu_27_b_c0, zlocm_fft_cpu_27_b_c1}},
        {{zlocm_fft_cpu_28_f_c0, zlocm_fft_cpu_28_f_c2}, {zlocm_fft_cpu_28_b_c0, zlocm_fft_cpu_28_b_c2}},
    };
    int i = img == 7 ? 0 : img == 14 ? 1 : img == 27 ? 2 : 3;
    return e[i][bwd][choice != 0];
}

/// Runs `name` over `global` work-items in groups of `local` (OpenCL sizes), each work-item a thread of its group.
static int launch(Entry e, const char* name, const size_t global[3], const size_t local[3], void* const* args)
{
    unsigned groups[3], threads = 1;
    for(int d = 0; d < 3; d++)
    {
        groups[d] = static_cast<unsigned>(global[d] / local[d]);
        threads *= static_cast<unsigned>(local[d]);
    }
    std::barrier<> group_barrier(threads);
    cff_group_barrier = &group_barrier;
    std::vector<int> status(threads, 0);
    std::vector<std::thread> pool;
    for(unsigned t = 0; t < threads; t++)
    {
        pool.emplace_back([&, t] {
            cff_tid = CffDim{static_cast<unsigned>(t % local[0]),
                             static_cast<unsigned>(t / local[0] % local[1]),
                             static_cast<unsigned>(t / (local[0] * local[1]))};
            for(unsigned z = 0; z < groups[2]; z++)
                for(unsigned y = 0; y < groups[1]; y++)
                    for(unsigned x = 0; x < groups[0]; x++)
                    {
                        cff_bid = CffDim{x, y, z};
                        status[t] |= e(name, args);
                        group_barrier.arrive_and_wait();
                    }
        });
    }
    for(auto& th : pool)
        th.join();
    for(int s : status)
        if(s != 0)
            return s;
    return 0;
}

/// The convolution `fft` computes for float NCHW tensors (5x5 filter, pad 2, stride 1, `img` x `img` images):
/// forward y from x and w (`backward` 0), or backward data dx from dy and w; the result into `out`. 0 on success.
extern "C" int zlocm_fft_cpu(int backward, int n, int c, int k, int img, const float* x, const float* w,
                             const float* dy, float* out)
{
    const bool bwd = backward != 0;
    // MIOpen's `in` is x forward and dy backward.
    const int in_n = n, in_c = bwd ? k : c, out_n = n, out_c = bwd ? c : k;
    const int N = img == 7 ? 12 * (1 + 12 / 2) : img == 14 ? 18 * (1 + 18 / 2) : 32 * (1 + 32 / 2);
    const int pad = 64;
    // `fft::GetWorkspaceSize` (in = x, out = y there).
    int temp1 = bwd ? (k * n + pad) + (k * c + pad) : (c * n + pad) + (k * c + pad);
    int temp2 = bwd ? c * n + pad : k * n + pad;
    size_t ws = size_t(2) * 2 * N * (temp1 > temp2 ? temp1 : temp2) * sizeof(float);
    const int halfw = static_cast<int>(ws) / (2 * 2 * static_cast<int>(sizeof(float)));
    std::vector<float> workspace(ws / sizeof(float), 0.0f);

    size_t gws[7][3], lws[7][3];
    for(int i = 0; i < 7; i++)
        for(int d = 0; d < 3; d++)
            gws[i][d] = lws[i][d] = 1;
    const int fl = img == 7 ? 192 : img == 14 ? 128 : 64, per = img == 7 ? 16 : img == 14 ? 4 : 1;
    lws[0][0] = lws[1][0] = lws[6][0] = fl;
    gws[0][0] = size_t(in_c * out_n / per) * fl;
    gws[1][0] = size_t(in_c * out_c / per) * fl;
    gws[6][0] = size_t(out_n * out_c / per) * fl;
    bool in_t = false, wt_t = false, ot_t = false;
    if(img == 7 || img == 14)
    {
        for(int i : {2, 3, 5})
            lws[i][0] = 256;
        gws[2][0] = size_t((1 + N / 16) * (in_c * out_n / 16)) * 256;
        gws[3][0] = size_t((1 + N / 16) * (in_c * out_c / 16)) * 256;
        gws[5][0] = size_t((1 + N / 16) * (out_n * out_c / 16)) * 256;
    }
    else
    {
        in_t = in_n * in_c >= 64 && (in_n * in_c) % 32 == 0;
        wt_t = out_c * in_c >= 64 && (out_c * in_c) % 32 == 0;
        ot_t = out_n * out_c >= 64 && (out_n * out_c) % 32 == 0;
        int bi = in_t ? 32 : 16, bw = wt_t ? 32 : 16, bo = ot_t ? 32 : 16;
        for(int i : {2, 3, 5})
            lws[i][0] = 256;
        gws[2][0] = size_t((N / bi) * (in_c * out_n / bi)) * 256;
        gws[3][0] = size_t((N / bw) * (in_c * out_c / bw)) * 256;
        gws[5][0] = size_t((N / bo) * (out_n * out_c / bo)) * 256;
    }
    int choice = img == 27 ? 1 : 2;
    if(in_n < 16 || in_c < 16 || out_c < 16 || (choice == 1 && in_c % 16 != 0))
        choice = 0;
    {
        unsigned tt = choice == 0 ? 2 : 4, gs0 = choice == 1 ? 16 : 4, gs1 = gs0;
        lws[4][0] = choice == 1 ? 16 : 64;
        lws[4][1] = choice == 1 ? 16 : 1;
        gws[4][2] = N;
        unsigned m0 = gs0 * tt, m1 = gs1 * tt;
        unsigned g0 = out_c / m0, g1 = out_n / m1;
        if(g0 * m0 < unsigned(out_c))
            g0++;
        if(g1 * m1 < unsigned(out_n))
            g1++;
        gws[4][0] = g0 * lws[4][0];
        gws[4][1] = g1 * lws[4][1];
    }
    Entry e = entry(img, bwd, choice);
    CffParams cff{in_n, out_c, in_c, halfw};
    void* wsp = workspace.data();
    const void* pin = bwd ? dy : x;
    const void* pw = w;
    void* pout = out;
    int r = 0;
    {
        void* a[] = {&pin, &wsp, &cff};
        r |= launch(e, "MIOpenConvFFT_fwd_in", gws[0], lws[0], a);
    }
    {
        void* a[] = {&pw, &wsp, &cff};
        r |= launch(e, "MIOpenConvFFT_fwd_we", gws[1], lws[1], a);
    }
    auto transpose = [&](const char* base, bool wide, int i) {
        std::string name = base;
        if((img == 27 || img == 28) && !wide)
            name += "_mod16";
        void* a[] = {&wsp, &cff};
        return launch(e, name.c_str(), gws[i], lws[i], a);
    };
    if(img != 7)
    {
        r |= transpose("MIOpenConvFFT_transpose_in", in_t, 2);
        r |= transpose("MIOpenConvFFT_transpose_we", wt_t, 3);
    }
    {
        unsigned v[13] = {0,
                          unsigned(halfw + N * (in_n * in_c + pad)),
                          unsigned(halfw),
                          unsigned(out_c),
                          unsigned(out_n * out_c + pad),
                          unsigned(in_c),
                          unsigned(in_c * out_c + pad),
                          unsigned(in_c),
                          unsigned(in_n * in_c + pad),
                          unsigned(out_c),
                          unsigned(in_n),
                          unsigned(N),
                          unsigned(in_c)};
        void* a[15] = {&wsp};
        for(int i = 0; i < 13; i++)
            a[1 + i] = &v[i];
        a[14] = &cff;
        r |= launch(e, "MIOpenConvFFT_cgemm", gws[4], lws[4], a);
    }
    r |= transpose("MIOpenConvFFT_transpose_out", ot_t, 5);
    {
        void* a[] = {&wsp, &pout, &cff};
        r |= launch(e, "MIOpenConvFFT_inv_out", gws[6], lws[6], a);
    }
    return r;
}
