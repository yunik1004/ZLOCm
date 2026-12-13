// rocRAND's outputs on the device, as lines to compare between two librocrand builds (the rocrand_bits image test
// runs it on zlocm's and on the image's own, translated): every generator type and ordering, after a seed and an
// offset, and every output (integers, uniforms, normals and log-normals of float, double and half, Poisson below and
// above the normal approximation), each generated twice to an output one element past an aligned address (both
// calls in one generator, so the second continues the first); the Poisson tables and a discrete distribution's.
// A line: case, status and an FNV-1a hash of the output's bytes. With ROCRAND_BITS_DUMP=CASE, every value of that
// case (in hex) follows its line.
#include <hip/hip_runtime.h>
#include <rocrand/rocrand.h>

#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>

static const char* dump = std::getenv("ROCRAND_BITS_DUMP");

static void report(const std::string& name, int status, const void* host, size_t bytes, size_t size)
{
    uint64_t h = 1469598103934665603ull;
    for(size_t i = 0; i < bytes; ++i)
        h = (h ^ static_cast<const unsigned char*>(host)[i]) * 1099511628211ull;
    std::printf("%s %d %016llx\n", name.c_str(), status, static_cast<unsigned long long>(status ? 0 : h));
    if(dump && name == dump)
        for(size_t i = 0; i < bytes / size; ++i)
        {
            uint64_t v = 0;
            std::memcpy(&v, static_cast<const char*>(host) + i * size, size);
            std::printf("  %zu %0*llx\n", i, static_cast<int>(size * 2), static_cast<unsigned long long>(v));
        }
}

static void report_device(const std::string& name, int status, const void* device, size_t n, size_t size)
{
    std::vector<char> host(n * size);
    if(status == 0)
        (void)hipMemcpy(host.data(), device, n * size, hipMemcpyDeviceToHost);
    report(name, status, host.data(), host.size(), size);
}

static __half half_of(uint16_t bits)
{
    __half h;
    std::memcpy(&h, &bits, 2);
    return h;
}

int main()
{
    struct Type
    {
        const char*      name;
        rocrand_rng_type type;
    };
    const Type types[] = {
        {"xorwow", ROCRAND_RNG_PSEUDO_XORWOW},
        {"mrg32k3a", ROCRAND_RNG_PSEUDO_MRG32K3A},
        {"mtgp32", ROCRAND_RNG_PSEUDO_MTGP32},
        {"philox", ROCRAND_RNG_PSEUDO_PHILOX4_32_10},
        {"mrg31k3p", ROCRAND_RNG_PSEUDO_MRG31K3P},
        {"lfsr113", ROCRAND_RNG_PSEUDO_LFSR113},
        {"mt19937", ROCRAND_RNG_PSEUDO_MT19937},
        {"threefry2x32", ROCRAND_RNG_PSEUDO_THREEFRY2_32_20},
        {"threefry2x64", ROCRAND_RNG_PSEUDO_THREEFRY2_64_20},
        {"threefry4x32", ROCRAND_RNG_PSEUDO_THREEFRY4_32_20},
        {"threefry4x64", ROCRAND_RNG_PSEUDO_THREEFRY4_64_20},
        {"sobol32", ROCRAND_RNG_QUASI_SOBOL32},
        {"scrambled_sobol32", ROCRAND_RNG_QUASI_SCRAMBLED_SOBOL32},
        {"sobol64", ROCRAND_RNG_QUASI_SOBOL64},
        {"scrambled_sobol64", ROCRAND_RNG_QUASI_SCRAMBLED_SOBOL64},
    };
    const rocrand_ordering orderings[] = {ROCRAND_ORDERING_PSEUDO_DEFAULT,
                                          ROCRAND_ORDERING_PSEUDO_LEGACY,
                                          ROCRAND_ORDERING_PSEUDO_SEEDED,
                                          ROCRAND_ORDERING_QUASI_DEFAULT};
    const size_t dims = 3, n = 3 * 1367; // a whole number of Sobol points, odd
    char*        buffer;
    (void)hipMalloc(&buffer, (n + 1) * 8);
    for(const Type& t : types)
        for(rocrand_ordering order : orderings)
        {
            rocrand_generator g;
            if(rocrand_create_generator(&g, t.type) != ROCRAND_STATUS_SUCCESS)
            {
                std::printf("%s create failed\n", t.name);
                continue;
            }
            if(rocrand_set_ordering(g, order) != ROCRAND_STATUS_SUCCESS)
            {
                rocrand_destroy_generator(g);
                continue;
            }
            const bool quasi = order == ROCRAND_ORDERING_QUASI_DEFAULT;
            if(quasi)
                rocrand_set_quasi_random_generator_dimensions(g, dims);
            else
                rocrand_set_seed(g, 0x1234567890abcdefull);
            rocrand_set_offset(g, 5 * dims);
            const std::string prefix = std::string(t.name) + "/" + std::to_string(order) + "/";
            for(int call = 0; call < 2; ++call)
            {
                auto run = [&](const char* kind, size_t size, auto generate)
                {
                    void* out = buffer + size;
                    int   s   = generate(out);
                    report_device(prefix + kind + "/" + std::to_string(call), s, out, n, size);
                };
                run("u32", 4, [&](void* p) { return rocrand_generate(g, (unsigned int*)p, n); });
                run("u8", 1, [&](void* p) { return rocrand_generate_char(g, (unsigned char*)p, n); });
                run("u16", 2, [&](void* p) { return rocrand_generate_short(g, (unsigned short*)p, n); });
                run("u64",
                    8,
                    [&](void* p) { return rocrand_generate_long_long(g, (unsigned long long*)p, n); });
                run("uniform_f32", 4, [&](void* p) { return rocrand_generate_uniform(g, (float*)p, n); });
                run("uniform_f64", 8, [&](void* p) { return rocrand_generate_uniform_double(g, (double*)p, n); });
                run("uniform_f16", 2, [&](void* p) { return rocrand_generate_uniform_half(g, (half*)p, n); });
                run("normal_f32", 4, [&](void* p) { return rocrand_generate_normal(g, (float*)p, n, 0.5f, 2.0f); });
                run("normal_f64",
                    8,
                    [&](void* p) { return rocrand_generate_normal_double(g, (double*)p, n, 0.5, 2.0); });
                run("normal_f16",
                    2,
                    [&](void* p)
                    {
                        return rocrand_generate_normal_half(g, (half*)p, n, half_of(0x3800), half_of(0x4000));
                    });
                run("log_normal_f32",
                    4,
                    [&](void* p) { return rocrand_generate_log_normal(g, (float*)p, n, 0.25f, 0.5f); });
                run("log_normal_f64",
                    8,
                    [&](void* p) { return rocrand_generate_log_normal_double(g, (double*)p, n, 0.25, 0.5); });
                run("log_normal_f16",
                    2,
                    [&](void* p)
                    {
                        return rocrand_generate_log_normal_half(g,
                                                                (half*)p,
                                                                n,
                                                                half_of(0x3400),
                                                                half_of(0x3800));
                    });
                for(double lambda : {0.5, 10.0, 300.0, 5000.0, 1e6})
                    run(("poisson_" + std::to_string(static_cast<long>(lambda * 10))).c_str(),
                        4,
                        [&](void* p) { return rocrand_generate_poisson(g, (unsigned int*)p, n, lambda); });
            }
            rocrand_destroy_generator(g);
        }
    auto table = [](const std::string& name, rocrand_discrete_distribution d)
    {
        rocrand_discrete_distribution_st h;
        (void)hipMemcpy(&h, d, sizeof h, hipMemcpyDefault);
        std::printf("%s size %u offset %u\n", name.c_str(), h.size, h.offset);
        report_device(name + "/alias", 0, h.alias, h.size, 4);
        report_device(name + "/probability", 0, h.probability, h.size, 8);
        report_device(name + "/cdf", 0, h.cdf, h.size, 8);
    };
    for(double lambda : {0.5, 10.0, 300.0, 3999.0})
    {
        rocrand_discrete_distribution d;
        const std::string name = "poisson_table_" + std::to_string(lambda);
        int               s    = rocrand_create_poisson_distribution(lambda, &d);
        if(s != ROCRAND_STATUS_SUCCESS)
        {
            std::printf("%s %d\n", name.c_str(), s);
            continue;
        }
        table(name, d);
        rocrand_destroy_discrete_distribution(d);
    }
    std::vector<double> p(37);
    for(size_t i = 0; i < p.size(); ++i)
        p[i] = 1.0 / (1.0 + i * 0.37) + (i % 5) * 0.11;
    rocrand_discrete_distribution d;
    if(rocrand_create_discrete_distribution(p.data(), p.size(), 3, &d) == ROCRAND_STATUS_SUCCESS)
    {
        table("discrete", d);
        rocrand_destroy_discrete_distribution(d);
    }
    (void)hipFree(buffer);
    return 0;
}
