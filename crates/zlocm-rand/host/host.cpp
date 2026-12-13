// Copyright (c) 2017-2025 Advanced Micro Devices, Inc. All rights reserved.
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in
// all copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.  IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
// THE SOFTWARE.

// zlocm-rand's host generators: rocRAND 7.2.4's host generators as its library runs them on the CPU. The kernels are
// rocRAND's own (rng/, library/src/rng of rocRAND, compiled by the host compiler as rocRAND's host code is), launched
// by rocRAND's `host_system` (rng/system.hpp): block by block and thread by thread on the calling thread for a
// blocking generator (`rocrand_create_generator_host_blocking`), or in a host function enqueued in the generator's
// stream (`rocrand_create_generator_host`). What each generator class's `generate` and `init` compute before its
// launch (the configuration, the output's split around its alignment, MT19937's short or long kernel) is computed
// here as there; the state between calls (engines, positions) is kept by zlocm-rand (src/generator.rs), as for its
// device generators.
//
// Each launch is named as the device kernel of cu/rand.cu that does the same, and takes the same parameters (an array
// of pointers to them, as a kernel launch does): `zlocm_rand_host_launch`.

#define ZLOCM_RAND_HOST 1

#include "rng/lfsr113.hpp"
#include "rng/mrg.hpp"
#include "rng/mt19937.hpp"
#include "rng/mtgp32.hpp"
#include "rng/philox4x32_10.hpp"
#include "rng/sobol.hpp"
#include "rng/threefry.hpp"
#include "rng/xorwow.hpp"

#include <stdlib.h>
#include <string.h>

// The C++ runtime is not linked into zlocm-rand's libraries: the global allocation functions rocRAND's host_system
// takes (`new` and `delete` of its launch arguments) are malloc's.
void* operator new(size_t size)
{
    void* p = malloc(size ? size : 1);
    if(p == nullptr)
    {
        abort();
    }
    return p;
}

void operator delete(void* p) noexcept
{
    free(p);
}

void operator delete(void* p, size_t) noexcept
{
    free(p);
}

extern "C" void __cxa_pure_virtual()
{
    abort();
}

using namespace rocrand_impl::host;

namespace zlocm
{

/// The parameters of a launch, as cu/rand.cu's kernels take them.
struct launch_args
{
    bool         use_host_func;
    hipStream_t  stream;
    unsigned int grid_x;
    unsigned int grid_y;
    void**       args;

    template<class T>
    T& arg(unsigned int i) const
    {
        return *static_cast<T*>(args[i]);
    }
};

/// `system_type::launch` of a host generator.
template<class Kernel, class ConfigProvider, class T, class... Args>
rocrand_status launch(const launch_args& l, dim3 blocks, dim3 threads, Args... args)
{
    if(l.use_host_func)
    {
        return rocrand_impl::system::host_system<true>::
            template launch<Kernel, ConfigProvider, T, false>(target_arch::unknown,
                                                              blocks,
                                                              threads,
                                                              0,
                                                              l.stream,
                                                              args...);
    }
    return rocrand_impl::system::host_system<false>::
        template launch<Kernel, ConfigProvider, T, false>(target_arch::unknown,
                                                          blocks,
                                                          threads,
                                                          0,
                                                          l.stream,
                                                          args...);
}

/// The configuration of a generator's launch for `T` (host generators have no dynamic ordering, so it is the
/// default one: `get_generator_config`).
template<rocrand_rng_type Rng, class T>
generator_config config()
{
    return generator_config{generator_config_defaults<Rng, T>::threads,
                            generator_config_defaults<Rng, T>::blocks};
}

// Threefry and PHILOX4_32_10 (threefry.hpp, philox4x32_10.hpp): the engine is made from the seed and the position of
// its next number, as the class's `init` and `discard` keep it.

template<rocrand_rng_type Rng, class Engine, class T, class D>
rocrand_status generate_threefry(const launch_args& l, D distribution)
{
    const Engine           engine(l.arg<unsigned long long>(0), 0, l.arg<unsigned long long>(1));
    const generator_config c = config<Rng, T>();
    return launch<rocrand_impl::host::generate_threefry<Engine, T, D>, default_config_provider<Rng>, T>(
        l,
        dim3(c.blocks),
        dim3(c.threads),
        engine,
        static_cast<T*>(l.arg<void*>(2)),
        l.arg<size_t>(3),
        distribution);
}

template<class T, class D>
rocrand_status generate_philox(const launch_args& l, D distribution)
{
    const philox4x32_10_device_engine engine(l.arg<unsigned long long>(0), 0, l.arg<unsigned long long>(1));
    const generator_config            c = config<ROCRAND_RNG_PSEUDO_PHILOX4_32_10, T>();
    return launch<rocrand_impl::host::generate_philox<T, D>,
                  default_config_provider<ROCRAND_RNG_PSEUDO_PHILOX4_32_10>,
                  T>(l,
                     dim3(c.blocks),
                     dim3(c.threads),
                     engine,
                     static_cast<T*>(l.arg<void*>(2)),
                     l.arg<size_t>(3),
                     distribution);
}

// XORWOW (xorwow.hpp), MRG32K3A and MRG31K3P (mrg.hpp), LFSR113 (lfsr113.hpp): the engines and the index of the next.

template<class T, class D>
rocrand_status generate_xorwow(const launch_args& l, D distribution)
{
    using config_provider     = default_config_provider<ROCRAND_RNG_PSEUDO_XORWOW>;
    auto*              engines = static_cast<xorwow_device_engine*>(l.arg<void*>(0));
    const unsigned int start   = l.arg<unsigned int>(1);
    T*                 data    = static_cast<T*>(l.arg<void*>(2));
    const size_t       n       = l.arg<size_t>(3);
    const generator_config c   = config<ROCRAND_RNG_PSEUDO_XORWOW, T>();

    const uintptr_t uintptr = reinterpret_cast<uintptr_t>(data);
    const size_t    misalignment
        = (D::output_width - uintptr / sizeof(T) % D::output_width) % D::output_width;
    const unsigned int head_size = rocrand_impl::cpp_utils::min(n, misalignment);
    const unsigned int tail_size = (n - head_size) % D::output_width;
    if(head_size > 0 || tail_size > 0)
    {
        return launch<rocrand_impl::host::generate_xorwow<config_provider, false, T, D, true>,
                      config_provider,
                      T>(l,
                         dim3(c.blocks),
                         dim3(c.threads),
                         engines,
                         start,
                         data,
                         n,
                         distribution,
                         head_size,
                         tail_size,
                         misalignment);
    }
    return launch<rocrand_impl::host::generate_xorwow<config_provider, false, T, D, false>, config_provider, T>(
        l,
        dim3(c.blocks),
        dim3(c.threads),
        engines,
        start,
        data,
        n,
        distribution,
        head_size,
        tail_size,
        misalignment);
}

template<rocrand_rng_type Rng, class Engine, class T, class D>
rocrand_status generate_mrg(const launch_args& l, D distribution)
{
    using config_provider   = default_config_provider<Rng>;
    const generator_config c = config<Rng, T>();
    return launch<rocrand_impl::host::generate_mrg<config_provider, false, Engine, T, D>, config_provider, T>(
        l,
        dim3(c.blocks),
        dim3(c.threads),
        static_cast<Engine*>(l.arg<void*>(0)),
        l.arg<unsigned int>(1),
        static_cast<T*>(l.arg<void*>(2)),
        l.arg<size_t>(3),
        distribution);
}

template<class T, class D>
rocrand_status generate_lfsr113(const launch_args& l, D distribution)
{
    using config_provider   = default_config_provider<ROCRAND_RNG_PSEUDO_LFSR113>;
    const generator_config c = config<ROCRAND_RNG_PSEUDO_LFSR113, T>();
    return launch<rocrand_impl::host::generate_lfsr113<config_provider, false, T, D>, config_provider, T>(
        l,
        dim3(c.blocks),
        dim3(c.threads),
        static_cast<lfsr113_device_engine*>(l.arg<void*>(0)),
        l.arg<unsigned int>(1),
        static_cast<T*>(l.arg<void*>(2)),
        l.arg<size_t>(3),
        distribution);
}

// MTGP32 (mtgp32.hpp): "the host generator uses a block of size one to emulate a device generator that uses a shared
// memory state".

template<class T, class D>
rocrand_status generate_mtgp32(const launch_args& l, D distribution)
{
    using config_provider   = default_config_provider<ROCRAND_RNG_PSEUDO_MTGP32>;
    const generator_config c = config<ROCRAND_RNG_PSEUDO_MTGP32, T>();
    return launch<rocrand_impl::host::generate_mtgp<config_provider, false, T, D>, config_provider, T>(
        l,
        dim3(c.blocks),
        dim3(1),
        static_cast<mtgp32_device_engine*>(l.arg<void*>(0)),
        static_cast<T*>(l.arg<void*>(1)),
        l.arg<size_t>(2),
        distribution);
}

// MT19937 (mt19937.hpp): the short or long kernel, as zlocm-rand chose it from the inputs left.

template<bool Short, class T, class D>
rocrand_status generate_mt19937(const launch_args& l, D distribution)
{
    using config_provider               = default_config_provider<ROCRAND_RNG_PSEUDO_MT19937>;
    constexpr unsigned int output_width = D::output_width;
    using vec_type                      = rocrand_impl::aligned_vec_type<T, output_width>;
    unsigned int*          engines      = static_cast<unsigned int*>(l.arg<void*>(0));
    const unsigned int     start_input  = l.arg<unsigned int>(1);
    T*                     data         = static_cast<T*>(l.arg<void*>(2));
    const size_t           size         = l.arg<size_t>(3);
    const generator_config c            = config<ROCRAND_RNG_PSEUDO_MT19937, T>();

    const uintptr_t    uintptr      = reinterpret_cast<uintptr_t>(data);
    const size_t       misalignment = (output_width - uintptr / sizeof(T) % output_width) % output_width;
    const unsigned int head_size    = rocrand_impl::cpp_utils::min(size, misalignment);
    const unsigned int tail_size    = (size - head_size) % output_width;
    const size_t       vec_size     = (size - head_size) / output_width;
    vec_type*          vec_data     = reinterpret_cast<vec_type*>(data + misalignment);

    using kernel
        = std::conditional_t<Short,
                             generate_short_mt19937<config_provider, false, T, vec_type, D>,
                             generate_long_mt19937<config_provider, false, T, vec_type, D>>;
    return launch<kernel, config_provider, T>(l,
                                              dim3(c.blocks),
                                              dim3(c.threads),
                                              engines,
                                              start_input,
                                              data,
                                              size,
                                              vec_data,
                                              vec_size,
                                              head_size,
                                              tail_size,
                                              distribution);
}

// Sobol (sobol.hpp): blocks of 256 threads, a row of the grid per dimension (the grid zlocm-rand computed as rocRAND
// does), each value from one point.

template<bool Is64, bool Scrambled, class T, class D>
rocrand_status generate_sobol(const launch_args& l, D distribution)
{
    using constant_type                      = std::conditional_t<Is64, unsigned long long, unsigned int>;
    using engine_type                        = sobol_device_engine_t<Is64, Scrambled, false>;
    constexpr unsigned int output_per_thread = sizeof(T) >= sizeof(int) ? 1 : sizeof(int) / sizeof(T);
    return launch<generate_sobol_host<output_per_thread, Scrambled, engine_type, constant_type, T, D>,
                  static_block_size_config_provider<256>,
                  T>(l,
                     dim3(l.grid_x, l.grid_y),
                     dim3(256),
                     static_cast<T*>(l.arg<void*>(3)),
                     l.arg<size_t>(4),
                     static_cast<const constant_type*>(l.arg<const void*>(0)),
                     static_cast<const constant_type*>(l.arg<const void*>(1)),
                     l.arg<unsigned int>(2),
                     distribution);
}

// Engine initialization.

template<class Kernel, class Engine>
rocrand_status init_engines(const launch_args& l)
{
    const unsigned int engines_size = l.arg<unsigned int>(2);
    return launch<Kernel, static_block_size_config_provider<ROCRAND_DEFAULT_MAX_BLOCK_SIZE>, unsigned int>(
        l,
        dim3((engines_size + ROCRAND_DEFAULT_MAX_BLOCK_SIZE - 1) / ROCRAND_DEFAULT_MAX_BLOCK_SIZE),
        dim3(ROCRAND_DEFAULT_MAX_BLOCK_SIZE),
        static_cast<Engine*>(l.arg<void*>(0)),
        l.arg<unsigned int>(1),
        engines_size,
        l.arg<unsigned long long>(3),
        l.arg<unsigned long long>(4));
}

rocrand_status init_lfsr113(const launch_args& l)
{
    const unsigned int engines_size = l.arg<unsigned int>(2);
    return launch<init_lfsr113_engines, static_block_size_config_provider<256>, unsigned int>(
        l,
        dim3((engines_size + 255) / 256),
        dim3(256),
        static_cast<lfsr113_device_engine*>(l.arg<void*>(0)),
        l.arg<unsigned int>(1),
        engines_size,
        l.arg<uint4>(3),
        l.arg<unsigned int>(4));
}

/// MTGP32's engines: `rocrand_make_state_mtgp32`, which the class's `init` calls directly.
rocrand_status init_mtgp32(const launch_args& l)
{
    return rocrand_make_state_mtgp32(static_cast<rocrand_state_mtgp32*>(l.arg<void*>(0)),
                                     mtgp32dc_params_fast_11213,
                                     l.arg<int>(1),
                                     l.arg<unsigned long long>(2));
}

using mt19937_config_provider = default_config_provider<ROCRAND_RNG_PSEUDO_MT19937>;

rocrand_status jump_mt19937(const launch_args& l)
{
    constexpr unsigned int jump_ahead_thread_count = 128;
    const generator_config c = config<ROCRAND_RNG_PSEUDO_MT19937, void>();
    const unsigned int     generator_count = c.threads * c.blocks / mt19937_octo_engine::threads_per_generator;
    return launch<jump_ahead_mt19937<jump_ahead_thread_count, mt19937_config_provider, false>,
                  static_block_size_config_provider<jump_ahead_thread_count>,
                  unsigned int>(l,
                                dim3(generator_count),
                                dim3(jump_ahead_thread_count),
                                static_cast<unsigned int*>(l.arg<void*>(0)),
                                l.arg<unsigned long long>(1),
                                static_cast<const unsigned int*>(l.arg<const void*>(2)));
}

rocrand_status init_mt19937(const launch_args& l)
{
    const generator_config c = config<ROCRAND_RNG_PSEUDO_MT19937, void>();
    return launch<init_engines_mt19937<mt19937_config_provider, false>, mt19937_config_provider, unsigned int>(
        l,
        dim3(c.blocks),
        dim3(c.threads),
        static_cast<unsigned int*>(l.arg<void*>(0)),
        static_cast<const unsigned int*>(l.arg<const void*>(1)));
}

} // namespace zlocm

// The functors of each generator class's `generate_*`, from the parameters every generation launch ends with (at
// `T` of the parameter array: the output, its length, the two scalars and the Poisson table).
#define ZLOCM_A (l.arg<double>(T + 2))
#define ZLOCM_B (l.arg<double>(T + 3))
#define ZLOCM_DIS (l.arg<rocrand_discrete_distribution_st>(T + 4))
#define ZLOCM_HALF(x) __double2half(x)

#define ZLOCM_UNIVERSAL_KINDS(K, S, W64)                                                                 \
    K(u8, unsigned char, (uniform_distribution<unsigned char, S>()))                                     \
    K(u16, unsigned short, (uniform_distribution<unsigned short, S>()))                                  \
    K(u32, unsigned int, (uniform_distribution<unsigned int, S>()))                                      \
    K(f16, __half, (uniform_distribution<__half, S>()))                                                  \
    K(f32, float, (uniform_distribution<float, S>()))                                                    \
    K(f64, double, (uniform_distribution<double, S>()))                                                  \
    K(normal_f16, __half, (normal_distribution<__half, S, 4>(ZLOCM_HALF(ZLOCM_A), ZLOCM_HALF(ZLOCM_B)))) \
    K(normal_f32, float, (normal_distribution<float, S, 4>((float)ZLOCM_A, (float)ZLOCM_B)))             \
    K(normal_f64, double, (normal_distribution<double, S, W64>(ZLOCM_A, ZLOCM_B)))                       \
    K(lognormal_f16,                                                                                     \
      __half,                                                                                            \
      (log_normal_distribution<__half, S, 4>(ZLOCM_HALF(ZLOCM_A), ZLOCM_HALF(ZLOCM_B))))                 \
    K(lognormal_f32, float, (log_normal_distribution<float, S, 4>((float)ZLOCM_A, (float)ZLOCM_B)))      \
    K(lognormal_f64, double, (log_normal_distribution<double, S, W64>(ZLOCM_A, ZLOCM_B)))                \
    K(poisson, unsigned int, (poisson_distribution<DISCRETE_METHOD_ALIAS>(ZLOCM_DIS)))                   \
    K(poisson_huge, unsigned int, (poisson_distribution_huge(ZLOCM_A)))

#define ZLOCM_MRG_KINDS(K, E)                                                                               \
    K(u8, unsigned char, (mrg_engine_uniform_distribution<unsigned char, E>()))                             \
    K(u16, unsigned short, (mrg_engine_uniform_distribution<unsigned short, E>()))                          \
    K(u32, unsigned int, (mrg_engine_uniform_distribution<unsigned int, E>()))                              \
    K(f16, __half, (mrg_engine_uniform_distribution<__half, E>()))                                          \
    K(f32, float, (mrg_engine_uniform_distribution<float, E>()))                                            \
    K(f64, double, (mrg_engine_uniform_distribution<double, E>()))                                          \
    K(normal_f16, __half, (mrg_engine_normal_distribution<__half, E>(ZLOCM_HALF(ZLOCM_A), ZLOCM_HALF(ZLOCM_B)))) \
    K(normal_f32, float, (mrg_engine_normal_distribution<float, E>((float)ZLOCM_A, (float)ZLOCM_B)))        \
    K(normal_f64, double, (mrg_engine_normal_distribution<double, E>(ZLOCM_A, ZLOCM_B)))                    \
    K(lognormal_f16,                                                                                        \
      __half,                                                                                               \
      (mrg_engine_log_normal_distribution<__half, E>(ZLOCM_HALF(ZLOCM_A), ZLOCM_HALF(ZLOCM_B))))            \
    K(lognormal_f32, float, (mrg_engine_log_normal_distribution<float, E>((float)ZLOCM_A, (float)ZLOCM_B))) \
    K(lognormal_f64, double, (mrg_engine_log_normal_distribution<double, E>(ZLOCM_A, ZLOCM_B)))             \
    K(poisson,                                                                                              \
      unsigned int,                                                                                         \
      (mrg_engine_poisson_distribution<E, poisson_distribution<DISCRETE_METHOD_ALIAS>>(                     \
          poisson_distribution<DISCRETE_METHOD_ALIAS>(ZLOCM_DIS))))                                         \
    K(poisson_huge,                                                                                         \
      unsigned int,                                                                                         \
      (mrg_engine_poisson_distribution<E, poisson_distribution_huge>(poisson_distribution_huge(ZLOCM_A))))

#define ZLOCM_SOBOL_KINDS(K)                                                                                 \
    K(u8, unsigned char, (sobol_uniform_distribution<unsigned char>()))                                      \
    K(u16, unsigned short, (sobol_uniform_distribution<unsigned short>()))                                   \
    K(u32, unsigned int, (sobol_uniform_distribution<unsigned int>()))                                       \
    K(f16, __half, (sobol_uniform_distribution<__half>()))                                                   \
    K(f32, float, (sobol_uniform_distribution<float>()))                                                     \
    K(f64, double, (sobol_uniform_distribution<double>()))                                                   \
    K(normal_f16, __half, (sobol_normal_distribution<__half>(ZLOCM_HALF(ZLOCM_A), ZLOCM_HALF(ZLOCM_B))))     \
    K(normal_f32, float, (sobol_normal_distribution<float>((float)ZLOCM_A, (float)ZLOCM_B)))                 \
    K(normal_f64, double, (sobol_normal_distribution<double>(ZLOCM_A, ZLOCM_B)))                             \
    K(lognormal_f16, __half, (sobol_log_normal_distribution<__half>(ZLOCM_HALF(ZLOCM_A), ZLOCM_HALF(ZLOCM_B)))) \
    K(lognormal_f32, float, (sobol_log_normal_distribution<float>((float)ZLOCM_A, (float)ZLOCM_B)))          \
    K(lognormal_f64, double, (sobol_log_normal_distribution<double>(ZLOCM_A, ZLOCM_B)))                      \
    K(poisson, unsigned int, (poisson_distribution<DISCRETE_METHOD_CDF>(ZLOCM_DIS)))                         \
    K(poisson_huge, unsigned int, (poisson_distribution_huge(ZLOCM_A)))

// One launch function per kernel name: NAME is the kernel's, T the index of its output parameter, CALL the generation
// with the functor F of output type TY.
#define ZLOCM_ENTRY(NAME, T_, CALL)                                \
    static rocrand_status NAME(const zlocm::launch_args& l)       \
    {                                                              \
        constexpr unsigned int T = T_;                             \
        (void)T;                                                   \
        return CALL;                                               \
    }

#define ZLOCM_TF(GEN, RNG, ENGINE, KIND, TY, F) \
    ZLOCM_ENTRY(rand_##GEN##_##KIND, 2, (zlocm::generate_threefry<RNG, ENGINE, TY>(l, F)))
#define ZLOCM_TF_2X32(KIND, TY, F)                       \
    ZLOCM_TF(threefry2x32_20,                            \
             ROCRAND_RNG_PSEUDO_THREEFRY2_32_20,         \
             threefry_device_engine<rocrand_device::threefry2x32_20_engine>, \
             KIND,                                       \
             TY,                                         \
             F)
#define ZLOCM_TF_2X64(KIND, TY, F)                       \
    ZLOCM_TF(threefry2x64_20,                            \
             ROCRAND_RNG_PSEUDO_THREEFRY2_64_20,         \
             threefry_device_engine<rocrand_device::threefry2x64_20_engine>, \
             KIND,                                       \
             TY,                                         \
             F)
#define ZLOCM_TF_4X32(KIND, TY, F)                       \
    ZLOCM_TF(threefry4x32_20,                            \
             ROCRAND_RNG_PSEUDO_THREEFRY4_32_20,         \
             threefry_device_engine<rocrand_device::threefry4x32_20_engine>, \
             KIND,                                       \
             TY,                                         \
             F)
#define ZLOCM_TF_4X64(KIND, TY, F)                       \
    ZLOCM_TF(threefry4x64_20,                            \
             ROCRAND_RNG_PSEUDO_THREEFRY4_64_20,         \
             threefry_device_engine<rocrand_device::threefry4x64_20_engine>, \
             KIND,                                       \
             TY,                                         \
             F)
#define ZLOCM_PHILOX(KIND, TY, F) \
    ZLOCM_ENTRY(rand_philox4x32_10_##KIND, 2, (zlocm::generate_philox<TY>(l, F)))

// Threefry2x32's double normals take at most 2 inputs (`normal_distribution_max_input_width`).
ZLOCM_UNIVERSAL_KINDS(ZLOCM_TF_2X32, unsigned int, 2)
ZLOCM_UNIVERSAL_KINDS(ZLOCM_TF_4X32, unsigned int, 4)
ZLOCM_UNIVERSAL_KINDS(ZLOCM_TF_2X64, unsigned long long, 4)
ZLOCM_UNIVERSAL_KINDS(ZLOCM_TF_4X64, unsigned long long, 4)
ZLOCM_TF_2X64(u64, unsigned long long, (uniform_distribution<unsigned long long, unsigned long long>()))
ZLOCM_TF_4X64(u64, unsigned long long, (uniform_distribution<unsigned long long, unsigned long long>()))
ZLOCM_UNIVERSAL_KINDS(ZLOCM_PHILOX, unsigned int, 4)

#define ZLOCM_XORWOW(KIND, TY, F) ZLOCM_ENTRY(rand_xorwow_##KIND, 2, (zlocm::generate_xorwow<TY>(l, F)))
#define ZLOCM_MRG32K3A(KIND, TY, F)                                                                          \
    ZLOCM_ENTRY(rand_mrg32k3a_##KIND,                                                                       \
                2,                                                                                          \
                (zlocm::generate_mrg<ROCRAND_RNG_PSEUDO_MRG32K3A, rocrand_device::mrg32k3a_engine, TY>(l, F)))
#define ZLOCM_MRG31K3P(KIND, TY, F)                                                                          \
    ZLOCM_ENTRY(rand_mrg31k3p_##KIND,                                                                       \
                2,                                                                                          \
                (zlocm::generate_mrg<ROCRAND_RNG_PSEUDO_MRG31K3P, rocrand_device::mrg31k3p_engine, TY>(l, F)))
#define ZLOCM_LFSR113(KIND, TY, F) ZLOCM_ENTRY(rand_lfsr113_##KIND, 2, (zlocm::generate_lfsr113<TY>(l, F)))
ZLOCM_UNIVERSAL_KINDS(ZLOCM_XORWOW, unsigned int, 4)
ZLOCM_MRG_KINDS(ZLOCM_MRG32K3A, rocrand_device::mrg32k3a_engine)
ZLOCM_MRG_KINDS(ZLOCM_MRG31K3P, rocrand_device::mrg31k3p_engine)
ZLOCM_UNIVERSAL_KINDS(ZLOCM_LFSR113, unsigned int, 4)

#define ZLOCM_MTGP32(KIND, TY, F) ZLOCM_ENTRY(rand_mtgp32_##KIND, 1, (zlocm::generate_mtgp32<TY>(l, F)))
ZLOCM_UNIVERSAL_KINDS(ZLOCM_MTGP32, unsigned int, 4)

#define ZLOCM_MT19937(KIND, TY, F)                                                                        \
    ZLOCM_ENTRY(rand_mt19937_short_##KIND, 2, (zlocm::generate_mt19937<true, TY>(l, F)))                 \
    ZLOCM_ENTRY(rand_mt19937_long_##KIND, 2, (zlocm::generate_mt19937<false, TY>(l, F)))
ZLOCM_UNIVERSAL_KINDS(ZLOCM_MT19937, unsigned int, 4)

#define ZLOCM_SOBOL(NAME, IS64, SCRAMBLED, KIND, TY, F) \
    ZLOCM_ENTRY(rand_##NAME##_##KIND, 3, (zlocm::generate_sobol<IS64, SCRAMBLED, TY>(l, F)))
#define ZLOCM_SOBOL32(KIND, TY, F) ZLOCM_SOBOL(sobol32, false, false, KIND, TY, F)
#define ZLOCM_SCRAMBLED_SOBOL32(KIND, TY, F) ZLOCM_SOBOL(scrambled_sobol32, false, true, KIND, TY, F)
#define ZLOCM_SOBOL64(KIND, TY, F) ZLOCM_SOBOL(sobol64, true, false, KIND, TY, F)
#define ZLOCM_SCRAMBLED_SOBOL64(KIND, TY, F) ZLOCM_SOBOL(scrambled_sobol64, true, true, KIND, TY, F)
ZLOCM_SOBOL_KINDS(ZLOCM_SOBOL32)
ZLOCM_SOBOL_KINDS(ZLOCM_SCRAMBLED_SOBOL32)
ZLOCM_SOBOL_KINDS(ZLOCM_SOBOL64)
ZLOCM_SOBOL_KINDS(ZLOCM_SCRAMBLED_SOBOL64)
ZLOCM_SOBOL64(u64, unsigned long long, (sobol_uniform_distribution<unsigned long long>()))
ZLOCM_SCRAMBLED_SOBOL64(u64, unsigned long long, (sobol_uniform_distribution<unsigned long long>()))

ZLOCM_ENTRY(rand_xorwow_init, 0, (zlocm::init_engines<init_xorwow_engines, xorwow_device_engine>(l)))
ZLOCM_ENTRY(rand_mrg32k3a_init,
            0,
            (zlocm::init_engines<init_engines_mrg<rocrand_device::mrg32k3a_engine>, rocrand_device::mrg32k3a_engine>(
                l)))
ZLOCM_ENTRY(rand_mrg31k3p_init,
            0,
            (zlocm::init_engines<init_engines_mrg<rocrand_device::mrg31k3p_engine>, rocrand_device::mrg31k3p_engine>(
                l)))
ZLOCM_ENTRY(rand_lfsr113_init, 0, (zlocm::init_lfsr113(l)))
ZLOCM_ENTRY(rand_mtgp32_init, 0, (zlocm::init_mtgp32(l)))
ZLOCM_ENTRY(rand_mt19937_jump, 0, (zlocm::jump_mt19937(l)))
ZLOCM_ENTRY(rand_mt19937_init, 0, (zlocm::init_mt19937(l)))

// The table of launch functions by name: the same lists again, as names and functions.
struct zlocm_entry
{
    const char* name;
    rocrand_status (*run)(const zlocm::launch_args&);
};

#define ZLOCM_ROW(NAME) {#NAME, NAME},
#define ZLOCM_ROW_K(PREFIX, KIND) ZLOCM_ROW(rand_##PREFIX##_##KIND)
#define ZLOCM_ROWS(PREFIX)                \
    ZLOCM_ROW_K(PREFIX, u8)               \
    ZLOCM_ROW_K(PREFIX, u16)              \
    ZLOCM_ROW_K(PREFIX, u32)              \
    ZLOCM_ROW_K(PREFIX, f16)              \
    ZLOCM_ROW_K(PREFIX, f32)              \
    ZLOCM_ROW_K(PREFIX, f64)              \
    ZLOCM_ROW_K(PREFIX, normal_f16)       \
    ZLOCM_ROW_K(PREFIX, normal_f32)       \
    ZLOCM_ROW_K(PREFIX, normal_f64)       \
    ZLOCM_ROW_K(PREFIX, lognormal_f16)    \
    ZLOCM_ROW_K(PREFIX, lognormal_f32)    \
    ZLOCM_ROW_K(PREFIX, lognormal_f64)    \
    ZLOCM_ROW_K(PREFIX, poisson)          \
    ZLOCM_ROW_K(PREFIX, poisson_huge)

static const zlocm_entry zlocm_entries[] = {
    ZLOCM_ROWS(threefry2x32_20) ZLOCM_ROWS(threefry4x32_20) ZLOCM_ROWS(threefry2x64_20)
    ZLOCM_ROWS(threefry4x64_20) ZLOCM_ROW(rand_threefry2x64_20_u64) ZLOCM_ROW(rand_threefry4x64_20_u64)
    ZLOCM_ROWS(philox4x32_10) ZLOCM_ROWS(xorwow) ZLOCM_ROWS(mrg32k3a) ZLOCM_ROWS(mrg31k3p) ZLOCM_ROWS(lfsr113)
    ZLOCM_ROWS(mtgp32) ZLOCM_ROWS(mt19937_short) ZLOCM_ROWS(mt19937_long) ZLOCM_ROWS(sobol32)
    ZLOCM_ROWS(scrambled_sobol32) ZLOCM_ROWS(sobol64) ZLOCM_ROWS(scrambled_sobol64) ZLOCM_ROW(rand_sobol64_u64)
    ZLOCM_ROW(rand_scrambled_sobol64_u64) ZLOCM_ROW(rand_xorwow_init) ZLOCM_ROW(rand_mrg32k3a_init)
    ZLOCM_ROW(rand_mrg31k3p_init) ZLOCM_ROW(rand_lfsr113_init) ZLOCM_ROW(rand_mtgp32_init)
    ZLOCM_ROW(rand_mt19937_jump) ZLOCM_ROW(rand_mt19937_init)};

/// Runs the host generator launch `name` with the parameters `args` (as its device kernel's): on the calling thread,
/// or, with `use_host_func`, in a host function enqueued in `stream`. `grid_x` and `grid_y` are the Sobol grid. An
/// unknown name is `ROCRAND_STATUS_LAUNCH_FAILURE`.
extern "C" rocrand_status zlocm_rand_host_launch(const char*  name,
                                                 int          use_host_func,
                                                 hipStream_t  stream,
                                                 unsigned int grid_x,
                                                 unsigned int grid_y,
                                                 void**       args)
{
    const zlocm::launch_args l{use_host_func != 0, stream, grid_x, grid_y, args};
    for(const zlocm_entry& e : zlocm_entries)
    {
        if(strcmp(e.name, name) == 0)
        {
            return e.run(l);
        }
    }
    return ROCRAND_STATUS_LAUNCH_FAILURE;
}

/// The bytes of an engine's state on the host, which zlocm-rand allocates.
static_assert(sizeof(xorwow_device_engine) == 24, "XORWOW state");
static_assert(sizeof(rocrand_device::mrg32k3a_engine) == 24, "MRG32K3A state");
static_assert(sizeof(rocrand_device::mrg31k3p_engine) == 24, "MRG31K3P state");
static_assert(sizeof(lfsr113_device_engine) == 32, "LFSR113 state");
static_assert(sizeof(mtgp32_device_engine) == 4312, "MTGP32 state");
