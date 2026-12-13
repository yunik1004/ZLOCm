// hipblaslt_ext's C++ API, compiled against the image's header and run on zlocm's libhipblaslt: Gemm, GroupedGemm
// with device user arguments, the algorithm functions, moves, and deletion through the base class, and the benchmark
// client's values. Checks the products against the CPU's; prints "ok" and exits 0 when all pass.
#include <hip/hip_runtime.h>
#include <hipblaslt/hipblaslt-ext-op.h>
#include <hipblaslt/hipblaslt-ext.hpp>

#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <memory>
#include <vector>

using namespace hipblaslt_ext;

#define CHECK(e)                                                                         \
    do {                                                                                 \
        auto s_ = (e);                                                                   \
        if (s_ != 0) {                                                                   \
            std::fprintf(stderr, "%s:%d: %s -> %d\n", __FILE__, __LINE__, #e, (int)s_); \
            std::exit(1);                                                                \
        }                                                                                \
    } while (0)
#define EXPECT(c)                                                                \
    do {                                                                         \
        if (!(c)) {                                                              \
            std::fprintf(stderr, "%s:%d: expected %s\n", __FILE__, __LINE__, #c); \
            std::exit(1);                                                        \
        }                                                                        \
    } while (0)

// A column-major m x n matrix on the device, filled from a seed, with its host copy.
struct Matrix {
    int m, n;
    std::vector<float> host;
    float* dev = nullptr;
    Matrix(int m, int n, int seed) : m(m), n(n), host(size_t(m) * n) {
        for (size_t i = 0; i < host.size(); i++) host[i] = float((i * 7 + seed * 13) % 11) - 5.0f;
        CHECK(hipMalloc(&dev, host.size() * sizeof(float)));
        CHECK(hipMemcpy(dev, host.data(), host.size() * sizeof(float), hipMemcpyHostToDevice));
    }
    std::vector<float> read() const {
        std::vector<float> out(host.size());
        CHECK(hipMemcpy(out.data(), dev, out.size() * sizeof(float), hipMemcpyDeviceToHost));
        return out;
    }
};

// Checks D = alpha A B + beta C (all column-major, packed).
static void check(const Matrix& a, const Matrix& b, const Matrix& c, const Matrix& d, float alpha, float beta) {
    auto got = d.read();
    for (int i = 0; i < d.m; i++)
        for (int j = 0; j < d.n; j++) {
            float want = beta * c.host[i + j * c.m];
            for (int k = 0; k < a.n; k++) want += alpha * a.host[i + k * a.m] * b.host[k + j * b.m];
            if (std::fabs(got[i + j * d.m] - want) > 1e-3f * (1 + std::fabs(want))) {
                std::fprintf(stderr, "D[%d,%d] = %f, want %f\n", i, j, got[i + j * d.m], want);
                std::exit(1);
            }
        }
}

int main() {
    hipblasLtHandle_t handle;
    CHECK(hipblasLtCreate(&handle));
    hipStream_t stream;
    CHECK(hipStreamCreate(&stream));
    const size_t max_workspace = 32 << 20;
    void* workspace;
    CHECK(hipMalloc(&workspace, max_workspace));
    float alpha = 2.0f, beta = 0.5f;

    // Gemm: heuristics, a supported algorithm, a run timed by events.
    {
        int m = 64, n = 48, k = 32;
        Matrix a(m, k, 1), b(k, n, 2), c(m, n, 3), d(m, n, 4);
        Gemm gemm(handle, HIPBLAS_OP_N, HIPBLAS_OP_N, HIP_R_32F, HIP_R_32F, HIP_R_32F, HIP_R_32F, HIPBLAS_COMPUTE_32F);
        GemmEpilogue epilogue;
        GemmInputs inputs;
        inputs.setA(a.dev);
        inputs.setB(b.dev);
        inputs.setC(c.dev);
        inputs.setD(d.dev);
        inputs.setAlpha(&alpha);
        inputs.setBeta(&beta);
        EXPECT(inputs.getA() == a.dev && inputs.getBeta() == &beta);
        CHECK(gemm.setProblem(m, n, k, 1, epilogue, inputs));
        EXPECT(gemm.getGemmType() == GemmType::HIPBLASLT_GEMM && gemm.getGemmCount() == 1);
        GemmProblemType type = gemm.getProblemTypes();
        EXPECT(type.getOpA() == HIPBLAS_OP_N && type.getTypeD() == HIP_R_32F && type.getTypeCompute() == HIPBLAS_COMPUTE_32F);

        GemmPreference pref;
        pref.setMaxWorkspaceBytes(max_workspace);
        EXPECT(pref.getMaxWorkspaceBytes() == max_workspace);
        std::vector<hipblasLtMatmulHeuristicResult_t> results;
        CHECK(gemm.algoGetHeuristic(4, pref, results));
        EXPECT(!results.empty() && results.size() <= 4);
        size_t need = 0;
        CHECK(gemm.isAlgoSupported(results[0].algo, need));
        EXPECT(need <= max_workspace);

        // Moved, then run.
        Gemm moved(std::move(gemm));
        CHECK(moved.initialize(results[0].algo, workspace));
        hipEvent_t start, stop;
        CHECK(hipEventCreate(&start));
        CHECK(hipEventCreate(&stop));
        CHECK(moved.run(stream, start, stop));
        CHECK(hipStreamSynchronize(stream));
        float ms = -1;
        CHECK(hipEventElapsedTime(&ms, start, stop));
        EXPECT(ms >= 0);
        check(a, b, c, d, alpha, beta);
        const auto solution_name = getSolutionNameFromAlgo(handle, results[0].algo);
        EXPECT(!solution_name.empty() && moved.getSolutionName() == solution_name);
    }

    // Gemm with explicit strides and a transposed A, batched.
    {
        int m = 32, n = 16, k = 24, batch = 3;
        Matrix at(k, m * batch, 5), b(k, n * batch, 6), c(m, n * batch, 7), d(m, n * batch, 8);
        Gemm gemm(handle, HIPBLAS_OP_T, HIPBLAS_OP_N, HIP_R_32F, HIP_R_32F, HIP_R_32F, HIP_R_32F, HIPBLAS_COMPUTE_32F);
        GemmProblemType type(HIPBLAS_OP_T, HIPBLAS_OP_N, HIP_R_32F, HIP_R_32F, HIP_R_32F, HIP_R_32F, HIPBLAS_COMPUTE_32F);
        GemmEpilogue epilogue;
        GemmInputs inputs;
        inputs.setA(at.dev);
        inputs.setB(b.dev);
        inputs.setC(c.dev);
        inputs.setD(d.dev);
        inputs.setAlpha(&alpha);
        inputs.setBeta(&beta);
        CHECK(gemm.setProblem(m, n, k, batch, k, k, m, m, k * m, k * n, m * n, m * n, epilogue, inputs, type));
        GemmPreference pref;
        pref.setMaxWorkspaceBytes(max_workspace);
        std::vector<hipblasLtMatmulHeuristicResult_t> results;
        CHECK(gemm.algoGetHeuristic(1, pref, results));
        EXPECT(!results.empty());
        CHECK(gemm.initialize(results[0].algo, workspace));
        CHECK(gemm.run(stream));
        CHECK(hipStreamSynchronize(stream));
        auto got = d.read();
        for (int q = 0; q < batch; q++)
            for (int i = 0; i < m; i++)
                for (int j = 0; j < n; j++) {
                    float want = beta * c.host[q * m * n + i + j * m];
                    for (int l = 0; l < k; l++)
                        want += alpha * at.host[q * k * m + l + i * k] * b.host[q * k * n + l + j * k];
                    EXPECT(std::fabs(got[q * m * n + i + j * m] - want) <= 1e-3f * (1 + std::fabs(want)));
                }
    }

    // GroupedGemm: default user arguments, changed on the host, run from the device.
    {
        std::vector<int64_t> m{16, 40}, n{24, 8}, k{8, 32}, batch{1, 1};
        Matrix a0(16, 8, 9), b0(8, 24, 10), c0(16, 24, 11), d0(16, 24, 12);
        Matrix a1(40, 32, 13), b1(32, 8, 14), c1(40, 8, 15), d1(40, 8, 16);
        std::vector<GemmEpilogue> epilogues(2);
        std::vector<GemmInputs> inputs(2);
        const Matrix* mats[2][4] = {{&a0, &b0, &c0, &d0}, {&a1, &b1, &c1, &d1}};
        for (int g = 0; g < 2; g++) {
            inputs[g].setA(mats[g][0]->dev);
            inputs[g].setB(mats[g][1]->dev);
            inputs[g].setC(mats[g][2]->dev);
            inputs[g].setD(mats[g][3]->dev);
            inputs[g].setAlpha(&alpha);
            inputs[g].setBeta(&beta);
        }
        auto grouped = std::make_unique<GroupedGemm>(handle, HIPBLAS_OP_N, HIPBLAS_OP_N, HIP_R_32F, HIP_R_32F,
                                                     HIP_R_32F, HIP_R_32F, HIPBLAS_COMPUTE_32F);
        CHECK(grouped->setProblem(m, n, k, batch, epilogues, inputs));
        EXPECT(grouped->getGemmCount() == 2 && grouped->getProblemTypes().size() == 2);
        GemmPreference pref;
        pref.setMaxWorkspaceBytes(max_workspace);
        std::vector<hipblasLtMatmulHeuristicResult_t> results;
        CHECK(grouped->algoGetHeuristic(1, pref, results));
        // The AMD library can return success with no solution for this grouped problem. zlocm's
        // device-arguments path also runs without a selected solution.
        if (!results.empty())
            CHECK(grouped->initialize(results[0].algo, workspace));

        std::vector<UserArguments> args(2);
        CHECK(grouped->getDefaultValueForDeviceUserArguments(args.data()));
        EXPECT(args[1].m == 40 && args[1].k == 32 && args[1].strideA1 == 40 && args[0].d == d0.dev);
        float alpha1 = -1.0f;
        std::memcpy(args[1].alpha, &alpha1, sizeof alpha1);
        void* dargs;
        CHECK(hipMalloc(&dargs, sizeof(UserArguments) * 2));
        CHECK(hipMemcpyAsync(dargs, args.data(), sizeof(UserArguments) * 2, hipMemcpyHostToDevice, stream));
        CHECK(grouped->run(dargs, stream));
        CHECK(hipStreamSynchronize(stream));
        check(a0, b0, c0, d0, alpha, beta);
        check(a1, b1, c1, d1, alpha1, beta);

        // Deleted through the base class.
        std::unique_ptr<GemmInstance> base(grouped.release());
        EXPECT(base->getGemmType() == GemmType::HIPBLASLT_GROUPED_GEMM);
    }

    // The algorithm functions, with the C API's descriptors.
    {
        int m = 128, n = 64, k = 96;
        std::vector<hipblasLtMatmulHeuristicResult_t> all;
        CHECK(getAllAlgos(handle, GemmType::HIPBLASLT_GEMM, HIPBLAS_OP_N, HIPBLAS_OP_N, HIP_R_32F, HIP_R_32F,
                          HIP_R_32F, HIP_R_32F, HIPBLAS_COMPUTE_32F, all));
        EXPECT(!all.empty());
        std::vector<int> index;
        for (auto& r : all) index.push_back(getIndexFromAlgo(r.algo));
        EXPECT(index[0] >= 0);
        std::vector<hipblasLtMatmulHeuristicResult_t> again;
        CHECK(getAlgosFromIndex(handle, index, again));
        EXPECT(again.size() == all.size());

        Matrix a(m, k, 17), b(k, n, 18), c(m, n, 19), d(m, n, 20);
        hipblasLtMatmulDesc_t desc;
        hipblasLtMatrixLayout_t la, lb, lc, ld;
        CHECK(hipblasLtMatmulDescCreate(&desc, HIPBLAS_COMPUTE_32F, HIP_R_32F));
        CHECK(hipblasLtMatrixLayoutCreate(&la, HIP_R_32F, m, k, m));
        CHECK(hipblasLtMatrixLayoutCreate(&lb, HIP_R_32F, k, n, k));
        CHECK(hipblasLtMatrixLayoutCreate(&lc, HIP_R_32F, m, n, m));
        CHECK(hipblasLtMatrixLayoutCreate(&ld, HIP_R_32F, m, n, m));
        int supported = -1;
        size_t need = 0;
        for (size_t i = 0; i < again.size() && supported < 0; i++)
            if (matmulIsAlgoSupported(handle, desc, &alpha, la, lb, &beta, lc, ld, again[i].algo, need) == 0
                && need <= max_workspace)
                supported = int(i);
        EXPECT(supported >= 0);
        // This shape has no tuned solution in the gfx950 TensileLite library.
        EXPECT(matmulIsTuned(handle, desc, la, lb, lc, ld) == 0);
        EXPECT(matmulIsTuned(handle, desc, la, nullptr, lc, ld) == -1);
        // The benchmark client's values: none until HIPBLASLT_BENCH_PERF asks for those of a matmul.
        EXPECT(hipblasltGetCUs() == 0 && hipblasltGetTotalGranularityValue() == 0);
        setenv("HIPBLASLT_BENCH_PERF", "1", 1);
        CHECK(hipblasLtMatmul(handle, desc, &alpha, a.dev, la, b.dev, lb, &beta, c.dev, lc, d.dev, ld,
                              &again[supported].algo, workspace, need, stream));
        unsetenv("HIPBLASLT_BENCH_PERF");
        CHECK(hipStreamSynchronize(stream));
        check(a, b, c, d, alpha, beta);
        int cus = 0;
        CHECK(hipDeviceGetAttribute(&cus, hipDeviceAttributeMultiprocessorCount, 0));
        double t0 = hipblasltGetTile0Granularity(), t1 = hipblasltGetTile1Granularity();
        double cu = hipblasltGetCuGranularity(), wave = hipblasltGetWaveGranularity();
        EXPECT(hipblasltGetCUs() == cus && cus > 0);
        EXPECT(t0 > 0 && t0 <= 1 && t1 > 0 && t1 <= 1 && cu > 0 && cu <= 1 && wave == 1);
        EXPECT(hipblasltGetTotalGranularityValue() == t0 * t1 * cu * wave && hipblasltGetTilesPerCuValue() > 0);
        size_t d_bytes = size_t(m) * n * sizeof(float);
        EXPECT(hipblasltGetMemWriteBytesD() == d_bytes || hipblasltGetMemWriteBytesD() == 3 * d_bytes);
        EXPECT(hipblasltGetMemReadBytes() > d_bytes); // C, then A and B

        // A Gemm on the same descriptors.
        Matrix d2(m, n, 21);
        Gemm gemm(handle, desc, &alpha, a.dev, la, b.dev, lb, &beta, c.dev, lc, d2.dev, ld);
        CHECK(gemm.initialize(again[supported].algo, workspace));
        CHECK(gemm.run(stream));
        CHECK(hipStreamSynchronize(stream));
        check(a, b, c, d2, alpha, beta);

        hipblasLtMatmulDesc_t copy;
        CHECK(hipblasLtMatmulDescCreate(&copy, HIPBLAS_COMPUTE_32F, HIP_R_32F));
        hipblasOperation_t t = HIPBLAS_OP_T, got;
        CHECK(hipblasLtMatmulDescSetAttribute(desc, HIPBLASLT_MATMUL_DESC_TRANSA, &t, sizeof t));
        CHECK(copyMatmul(desc, copy));
        size_t written;
        CHECK(hipblasLtMatmulDescGetAttribute(copy, HIPBLASLT_MATMUL_DESC_TRANSA, &got, sizeof got, &written));
        EXPECT(got == HIPBLAS_OP_T);
        EXPECT(gemmType2String(GemmType::HIPBLASLT_GROUPED_GEMM) == "HIPBLASLT_GROUPED_GEMM");
    }

    std::printf("ok\n");
    return 0;
}
