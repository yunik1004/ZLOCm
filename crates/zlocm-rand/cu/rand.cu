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

// zlocm-rand's kernels, launched by name from Rust: every generator of rocRAND 7.2.4 as its library runs it, from its
// device engines (rocrand/, unchanged), its distribution functors (rng/distributions.hpp) and MT19937's octo engine
// (rng/mt19937_octo_engine.hpp), with the device paths of its generation and engine-initialization kernels below (from
// library/src/rng/*.hpp; the per-thread output arrays are aligned, as the functors store them through wider types).
// The kernels of a generator take its state (engines, or the seed and position of its next number), the output, its
// length, two scalars (mean and standard deviation, or the Poisson lambda) and the Poisson table.

#define ROCRAND_DETAIL_BM_NOT_IN_STATE

#include <hip/hip_runtime.h>

// The device math rocRAND's distributions take is librocrand's on gfx950 (crates/zlocm-kernels/cu/amd_math.h), and
// half normals and log-normals are computed in half precision, as there. In nvcc's device pass, the
// using-declarations below make rocRAND's unqualified calls in `rocrand_device::detail` (rocrand_normal.h) and
// `rocrand_impl::host` (rng/distributions.hpp) take these functions, and the half functions (whose `__half` arguments
// would find CUDA's by argument-dependent lookup too) are macros.
#include "amd_math.h"

#ifdef __CUDA_ARCH__
namespace rocrand_device::detail
{
using zlocm_amd::__sincosf;
using zlocm_amd::exp;
using zlocm_amd::expf;
using zlocm_amd::log;
using zlocm_amd::logf;
using zlocm_amd::sincospi;
using zlocm_amd::sqrt;
} // namespace rocrand_device::detail
namespace rocrand_impl::host
{
using zlocm_amd::exp;
using zlocm_amd::expf;
} // namespace rocrand_impl::host
#define hlog zlocm_amd::hlog
#define hsqrt zlocm_amd::hsqrt
#define hsin zlocm_amd::hsin
#define hcos zlocm_amd::hcos
#define h2exp zlocm_amd::h2exp
#endif

#include "rocrand/rocrand_common.h"

#include "rng/distributions.hpp"
#include "rng/mt19937_octo_engine.hpp"
#include "rocrand/rocrand_mtgp32.h"

#include <stddef.h>
#include <stdint.h>

// MTGP32's parameter sets (a host array in rocRAND, which makes MTGP32's engines on the host), in device memory for
// the engine-initialization kernel below.
#define static static __device__
#include "rocrand/rocrand_mtgp32_11213.h"
#undef static

using namespace rocrand_impl::host;

namespace zlocm
{

/// rocRAND's launch size of every generator here on a device its tuned tables do not list (gfx950 among them).
constexpr unsigned int block_size = 256;

template<class T, unsigned int N>
struct alignas(sizeof(T) * N) aligned_vec_type
{
    T data[N];
};

template<class T>
__host__ __device__ constexpr T min(const T& a, const T& b)
{
    return a < b ? a : b;
}

template<class V>
struct vector_traits;
template<>
struct vector_traits<uint2>
{
    using element = unsigned int;
    static constexpr unsigned int size = 2;
};
template<>
struct vector_traits<uint4>
{
    using element = unsigned int;
    static constexpr unsigned int size = 4;
};
template<>
struct vector_traits<ulonglong2>
{
    using element = unsigned long long;
    static constexpr unsigned int size = 2;
};
template<>
struct vector_traits<ulonglong4>
{
    using element = unsigned long long;
    static constexpr unsigned int size = 4;
};

/// Element `i` of a vector type.
template<class V>
__device__ __forceinline__ typename vector_traits<V>::element element(const V& v, unsigned int i)
{
    return (&v.x)[i];
}

// ---------------------------------------------------------------------------------------------------------------
// Threefry (library/src/rng/threefry.hpp)

template<class BaseType>
struct threefry_device_engine : public BaseType
{
    using base_type   = BaseType;
    using vector_type = typename base_type::state_vector_type;
    using scalar_type = typename vector_traits<vector_type>::element;

    static constexpr unsigned int vector_dim = vector_traits<vector_type>::size;

    __forceinline__ __device__ __host__ threefry_device_engine() {}

    __forceinline__ __device__ __host__ threefry_device_engine(const unsigned long long seed,
                                                             const unsigned long long subsequence,
                                                             const unsigned long long offset)
        : base_type(seed, subsequence, offset)
    {}

    __forceinline__ __device__ __host__ vector_type next_leap(unsigned int leap)
    {
        vector_type ret = this->m_state.result;
        if(this->m_state.substate > 0)
        {
            const vector_type next_counter = this->bump_counter(this->m_state.counter);
            const vector_type next         = this->threefry_rounds(next_counter, this->m_state.key);
            ret                            = this->interleave(ret, next);
        }

        this->discard_state(leap);
        this->m_state.result = this->threefry_rounds(this->m_state.counter, this->m_state.key);
        return ret;
    }
};

template<class Engine, class T, class Distribution>
__device__ __forceinline__ void
    generate_threefry(Engine engine, T* data, const size_t n, Distribution distribution)
{
    using engine_scalar_type = typename Engine::scalar_type;

    constexpr unsigned int input_width  = Distribution::input_width;
    constexpr unsigned int output_width = Distribution::output_width;
    constexpr unsigned int vector_dim   = Engine::vector_dim;

    static_assert(vector_dim % input_width == 0 && input_width <= vector_dim, "Incorrect input_width");
    constexpr unsigned int output_per_thread = vector_dim / input_width;
    constexpr unsigned int full_output_width = output_per_thread * output_width;

    using vec_type = aligned_vec_type<T, output_per_thread * output_width>;

    const unsigned int thread_id = blockIdx.x * blockDim.x + threadIdx.x;
    const unsigned int stride    = gridDim.x * blockDim.x;

    engine_scalar_type input[input_width];
    alignas(vec_type) T output[output_per_thread][output_width];

    const uintptr_t uintptr = reinterpret_cast<uintptr_t>(data);
    const size_t    misalignment
        = (full_output_width - uintptr / sizeof(T) % full_output_width) % full_output_width;
    const unsigned int head_size = min<size_t>(n, misalignment);
    const unsigned int tail_size = (n - head_size) % full_output_width;
    const size_t       vec_n     = (n - head_size) / full_output_width;

    // Each thread saves output_per_thread * output_width values of vec_type.
    // The first thread also saves head and the last thread saves tail.
    const unsigned int engine_offset
        = vector_dim * thread_id + (thread_id == 0 ? 0 : head_size / output_width * input_width);
    engine.discard(engine_offset);

    // If data is not aligned by sizeof(vec_type)
    if(thread_id == 0 && head_size > 0)
    {
        for(unsigned int s = 0; s < output_per_thread; ++s)
        {
            if(s * output_width >= head_size)
            {
                break;
            }

            for(unsigned int i = 0; i < input_width; ++i)
            {
                input[i] = engine();
            }
            distribution(input, output[s]);

            for(unsigned int o = 0; o < output_width; ++o)
            {
                if(s * output_width + o < head_size)
                {
                    data[s * output_width + o] = output[s][o];
                }
            }
        }
    }

    // Save multiple values as one vec_type
    vec_type* vec_data = reinterpret_cast<vec_type*>(data + misalignment);
    size_t    index    = thread_id;
    while(index < vec_n)
    {
        const auto v = engine.next_leap(stride);
        for(unsigned int s = 0; s < output_per_thread; s++)
        {
            for(unsigned int i = 0; i < input_width; i++)
            {
                input[i] = element(v, s * input_width + i);
            }
            distribution(input, output[s]);
        }

        vec_data[index] = *reinterpret_cast<vec_type*>(output);
        // Next position
        index += stride;
    }

    // Check if we need to save tail.
    // Those numbers should be generated by the thread that would
    // save next vec_type.
    if(index == vec_n && tail_size > 0)
    {
        for(unsigned int s = 0; s < output_per_thread; ++s)
        {
            if(s * output_width >= tail_size)
            {
                break;
            }

            for(unsigned int i = 0; i < input_width; ++i)
            {
                input[i] = engine();
            }
            distribution(input, output[s]);

            for(unsigned int o = 0; o < output_width; ++o)
            {
                if(s * output_width + o < tail_size)
                {
                    data[n - tail_size + s * output_width + o] = output[s][o];
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// XORWOW (library/src/rng/xorwow.hpp), MRG32K3A and MRG31K3P (library/src/rng/mrg.hpp) and LFSR113
// (library/src/rng/lfsr113.hpp): one engine a thread of a fixed grid, kept between launches. The generation kernels
// differ only in how they wrap the engine index (modulo, or against a mask for LFSR113), which is the same for
// rocRAND's power-of-two grid; each is kept as written. Their engine-initialization kernels are one.

template<class Engine>
__device__ __forceinline__ void init_engines_mrg(Engine*            engines,
                                                 const unsigned int start_engine_id,
                                                 const unsigned int engines_size,
                                                 unsigned long long seed,
                                                 unsigned long long offset)
{
    const unsigned int engine_id = blockIdx.x * blockDim.x + threadIdx.x;
    if(engine_id < engines_size)
    {
        engines[engine_id] = Engine(seed, engine_id, offset + (engine_id < start_engine_id ? 1 : 0));
    }
}

template<bool Lfsr, class Engine, class T, class Distribution>
__device__ __forceinline__ void generate_stateful(Engine*            engines,
                                                  const unsigned int start_engine_id,
                                                  T*                 data,
                                                  const size_t       n,
                                                  Distribution       distribution)
{
    constexpr unsigned int input_width  = Distribution::input_width;
    constexpr unsigned int output_width = Distribution::output_width;

    using vec_type = aligned_vec_type<T, output_width>;

    const unsigned int id     = blockIdx.x * block_size + threadIdx.x;
    const unsigned int stride = gridDim.x * block_size;

    // Stride must be a power of two
    const unsigned int engine_id = Lfsr ? (id + start_engine_id) & (stride - 1) : (id + start_engine_id) % stride;
    Engine             engine    = engines[engine_id];

    unsigned int input[input_width];
    alignas(vec_type) T output[output_width];

    const uintptr_t    uintptr      = reinterpret_cast<uintptr_t>(data);
    const size_t       misalignment = (output_width - uintptr / sizeof(T) % output_width) % output_width;
    const unsigned int head_size    = min<size_t>(n, misalignment);
    const unsigned int tail_size    = (n - head_size) % output_width;
    const size_t       vec_n        = (n - head_size) / output_width;

    vec_type* vec_data = reinterpret_cast<vec_type*>(data + misalignment);
    size_t    index    = id;
    while(index < vec_n)
    {
        for(unsigned int i = 0; i < input_width; i++)
        {
            input[i] = engine();
        }
        distribution(input, output);

        vec_data[index] = *reinterpret_cast<vec_type*>(output);
        // Next position
        index += stride;
    }

    // Check if we need to save head and tail.
    // Those numbers should be generated by the thread that would
    // save next vec_type.
    if(output_width > 1 && index == vec_n)
    {
        // If data is not aligned by sizeof(vec_type)
        if(head_size > 0)
        {
            for(unsigned int i = 0; i < input_width; i++)
            {
                input[i] = engine();
            }
            distribution(input, output);

            for(unsigned int o = 0; o < output_width; o++)
            {
                if(o < head_size)
                {
                    data[o] = output[o];
                }
            }
        }

        if(tail_size > 0)
        {
            for(unsigned int i = 0; i < input_width; i++)
            {
                input[i] = engine();
            }
            distribution(input, output);

            for(unsigned int o = 0; o < output_width; o++)
            {
                if(o < tail_size)
                {
                    data[n - tail_size + o] = output[o];
                }
            }
        }
    }

    // Save engine with its state
    engines[engine_id] = engine;
}

// ---------------------------------------------------------------------------------------------------------------
// PHILOX4_32_10 (library/src/rng/philox4x32_10.hpp): like Threefry, but its first thread's offset counts the head's
// values, not their inputs.

struct philox4x32_10_device_engine : public ::rocrand_device::philox4x32_10_engine
{
    typedef ::rocrand_device::philox4x32_10_engine base_type;
    typedef base_type::philox4x32_10_state         state_type;

    __forceinline__ philox4x32_10_device_engine() = default;

    __forceinline__ __device__ __host__ philox4x32_10_device_engine(const unsigned long long seed,
                                                                  const unsigned long long subsequence,
                                                                  const unsigned long long offset)
        : base_type(seed, subsequence, offset)
    {}

    __forceinline__ __device__ __host__ uint4 next4_leap(unsigned int leap)
    {
        uint4 ret = m_state.result;
        if(m_state.substate > 0)
        {
            const uint4 next_counter = this->bump_counter(m_state.counter);
            const uint4 next         = this->ten_rounds(next_counter, m_state.key);
            ret                      = this->interleave(ret, next);
        }

        this->discard_state(leap);
        m_state.result = this->ten_rounds(m_state.counter, m_state.key);
        return ret;
    }
};

template<class T, class Distribution>
__device__ __forceinline__ void
    generate_philox(philox4x32_10_device_engine engine, T* data, const size_t n, Distribution distribution)
{
    constexpr unsigned int input_width  = Distribution::input_width;
    constexpr unsigned int output_width = Distribution::output_width;

    static_assert(4 % input_width == 0 && input_width <= 4, "Incorrect input_width");
    constexpr unsigned int output_per_thread = 4 / input_width;
    constexpr unsigned int full_output_width = output_per_thread * output_width;

    using vec_type = aligned_vec_type<T, output_per_thread * output_width>;

    const unsigned int thread_id = blockIdx.x * blockDim.x + threadIdx.x;
    const unsigned int stride    = gridDim.x * blockDim.x;

    unsigned int input[input_width];
    alignas(vec_type) T output[output_per_thread][output_width];

    const uintptr_t uintptr = reinterpret_cast<uintptr_t>(data);
    const size_t    misalignment
        = (full_output_width - uintptr / sizeof(T) % full_output_width) % full_output_width;
    const unsigned int head_size = min<size_t>(n, misalignment);
    const unsigned int tail_size = (n - head_size) % full_output_width;
    const size_t       vec_n     = (n - head_size) / full_output_width;

    const unsigned int engine_offset = 4 * thread_id + (thread_id == 0 ? 0 : head_size);
    engine.discard(engine_offset);

    // If data is not aligned by sizeof(vec_type)
    if(thread_id == 0 && head_size > 0)
    {
        for(unsigned int s = 0; s < output_per_thread; ++s)
        {
            if(s * output_width >= head_size)
            {
                break;
            }

            for(unsigned int i = 0; i < input_width; ++i)
            {
                input[i] = engine();
            }
            distribution(input, output[s]);

            for(unsigned int o = 0; o < output_width; ++o)
            {
                if(s * output_width + o < head_size)
                {
                    data[s * output_width + o] = output[s][o];
                }
            }
        }
    }

    // Save multiple values as one vec_type
    vec_type* vec_data = reinterpret_cast<vec_type*>(data + misalignment);
    size_t    index    = thread_id;
    while(index < vec_n)
    {
        const uint4        v     = engine.next4_leap(stride);
        const unsigned int vs[4] = {v.x, v.y, v.z, v.w};
        for(unsigned int s = 0; s < output_per_thread; s++)
        {
            for(unsigned int i = 0; i < input_width; i++)
            {
                input[i] = vs[s * input_width + i];
            }
            distribution(input, output[s]);
        }

        vec_data[index] = *reinterpret_cast<vec_type*>(output);
        // Next position
        index += stride;
    }

    // Check if we need to save tail.
    // Those numbers should be generated by the thread that would
    // save next vec_type.
    if(index == vec_n && tail_size > 0)
    {
        for(unsigned int s = 0; s < output_per_thread; ++s)
        {
            if(s * output_width >= tail_size)
            {
                break;
            }

            for(unsigned int i = 0; i < input_width; ++i)
            {
                input[i] = engine();
            }
            distribution(input, output[s]);

            for(unsigned int o = 0; o < output_width; ++o)
            {
                if(s * output_width + o < tail_size)
                {
                    data[n - tail_size + s * output_width + o] = output[s][o];
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// MTGP32 (library/src/rng/mtgp32.hpp): one engine a block of 256 threads, which draw its numbers together.

struct mtgp32_device_engine : ::rocrand_device::mtgp32_engine
{
    __host__ __device__ mtgp32_device_engine() {};

    __forceinline__ __device__ unsigned int next()
    {
        return ::rocrand_device::mtgp32_engine::next();
    }
};

/// `rocrand_device::rocrand_mtgp32_init_state` (host-only in rocRAND, where `memset` fills the words with the byte),
/// as a device function; the words the state holds past the parameters' size, which rocRAND leaves as `malloc` gave
/// them and the generation never reads before writing, are zeroed.
__device__ __forceinline__ void
    mtgp32_init_state(unsigned int array[], const mtgp32_fast_params* para, unsigned int seed)
{
    int          i;
    int          size = para->mexp / 32 + 1;
    unsigned int hidden_seed;
    unsigned int tmp;
    hidden_seed = para->tbl[4] ^ (para->tbl[8] << 16);
    tmp         = hidden_seed;
    tmp += tmp >> 16;
    tmp += tmp >> 8;
    for(i = 0; i < MTGP_STATE; i++)
    {
        array[i] = i < size ? (tmp & 0xff) * 0x01010101u : 0;
    }
    array[0] = seed;
    array[1] = hidden_seed;
    for(i = 1; i < size; i++)
        array[i] ^= (1812433253) * (array[i - 1] ^ (array[i - 1] >> 30)) + i;
}

template<class T, unsigned int output_width>
__forceinline__ __device__ void save_head_tail(T (&output)[output_width],
                                               size_t index,
                                               T*     data,
                                               size_t n,
                                               size_t head_size,
                                               size_t tail_size,
                                               size_t vec_n_up)
{
    if(index == vec_n_up)
    {
        for(unsigned int o = 0; o < output_width; o++)
        {
            if(o < head_size)
            {
                data[o] = output[o];
            }
        }
    }

    if(index == vec_n_up + 1)
    {
        for(unsigned int o = 0; o < output_width; o++)
        {
            if(o < tail_size)
            {
                data[n - tail_size + o] = output[o];
            }
        }
    }
}

template<class T, class Distribution>
__device__ __forceinline__ void
    generate_mtgp(mtgp32_device_engine* engines, T* data, const size_t n, Distribution distribution)
{
    constexpr unsigned int BlockSize    = block_size;
    constexpr unsigned int input_width  = Distribution::input_width;
    constexpr unsigned int output_width = Distribution::output_width;

    using vec_type = aligned_vec_type<T, output_width>;

    const unsigned int engine_id = blockIdx.x;
    const unsigned int stride    = gridDim.x * BlockSize;
    size_t             index     = blockIdx.x * BlockSize + threadIdx.x;

    __shared__ mtgp32_device_engine engine;
    engine.copy(&engines[engine_id]);

    unsigned int input[input_width];
    alignas(vec_type) T output[output_width];

    const uintptr_t    uintptr      = reinterpret_cast<uintptr_t>(data);
    const size_t       misalignment = (output_width - uintptr / sizeof(T) % output_width) % output_width;
    const unsigned int head_size    = min<size_t>(n, misalignment);
    const unsigned int tail_size    = (n - head_size) % output_width;
    const size_t       vec_n        = (n - head_size) / output_width;

    const size_t remainder_value = vec_n % BlockSize;
    const size_t vec_n_down      = vec_n - remainder_value;
    const size_t vec_n_up        = remainder_value == 0 ? vec_n_down : (vec_n_down + BlockSize);

    vec_type* vec_data = reinterpret_cast<vec_type*>(data + misalignment);
    while(index < vec_n_down)
    {
        for(unsigned int i = 0; i < input_width; i++)
        {
            input[i] = engine.next();
        }
        distribution(input, output);
        vec_data[index] = *reinterpret_cast<vec_type*>(output);
        // Next position
        index += stride;
    }
    if(index < vec_n_up)
    {
        for(unsigned int i = 0; i < input_width; i++)
        {
            input[i] = engine.next();
        }
        distribution(input, output);
        if(index < vec_n)
        {
            vec_data[index] = *reinterpret_cast<vec_type*>(output);
        }
        // Next position
        index += stride;
    }

    // Check if we need to save head and tail.
    if(output_width > 1 && (head_size > 0 || tail_size > 0))
    {
        for(unsigned int i = 0; i < input_width; i++)
        {
            input[i] = engine.next();
        }
        distribution(input, output);
        save_head_tail(output, index, data, n, head_size, tail_size, vec_n_up);
    }

    // Save engine with its state
    engines[engine_id].copy(&engine);
}

// ---------------------------------------------------------------------------------------------------------------
// MT19937 (library/src/rng/mt19937.hpp): 8192 engines (rocRAND's 256 blocks of 256 threads, eight threads an
// engine), each the first one jumped ahead by its index times 2^1000 numbers, which a jump-ahead kernel of 128
// threads a block computes from the jump table.

/// Computes i % n, i must be in range [0, 2 * n)
__forceinline__ __device__ unsigned int wrap_n(unsigned int i)
{
    return i - (i < mt19937_constants::n ? 0 : mt19937_constants::n);
}

/// rocRAND's grid for MT19937.
constexpr unsigned int mt19937_blocks = 256;
constexpr unsigned int mt19937_stride = block_size * mt19937_blocks;
constexpr unsigned int mt19937_jump_threads = 128;

__device__ __forceinline__ void
    jump_ahead_mt19937(unsigned int* __restrict__ engines, unsigned long long seed, const unsigned int* __restrict__ jump)
{
    constexpr unsigned int GeneratorCount = mt19937_stride / mt19937_octo_engine::threads_per_generator;
    static_assert(GeneratorCount <= mt19937_jumps_radix * mt19937_jumps_radix && mt19937_jumps_radixes == 2,
                  "Not enough rocrand_h_mt19937_jump values to initialize all generators");

    constexpr unsigned int block_size       = mt19937_jump_threads;
    constexpr unsigned int items_per_thread = (mt19937_constants::n + block_size - 1) / block_size;
    constexpr unsigned int tail_n           = mt19937_constants::n - (items_per_thread - 1) * block_size;

    __shared__ unsigned int temp[mt19937_constants::n];
    unsigned int            state[items_per_thread];

    // Initialize state 0 (engine_id = 0) used as a base for all engines.
    // It uses a recurrence relation so one thread calculates all n values.
    if(threadIdx.x == 0)
    {
        const unsigned int seedu = (seed >> 32) ^ seed;
        temp[0]                  = seedu;
        for(unsigned int i = 1; i < mt19937_constants::n; i++)
        {
            temp[i] = 1812433253 * (temp[i - 1] ^ (temp[i - 1] >> 30)) + i;
        }
    }
    __syncthreads();

    for(unsigned int i = 0; i < items_per_thread; i++)
    {
        const unsigned int j = threadIdx.x;
        if(i < items_per_thread - 1 || j < tail_n) // Check only for the last iteration
        {
            state[i] = temp[i * block_size + j];
        }
    }
    __syncthreads();

    const unsigned int engine_id = blockIdx.x;

    // Jump ahead by engine_id * 2 ^ 1000 using precomputed polynomials for jumps of
    // i * 2 ^ 1000 and mt19937_jumps_radix * i * 2 ^ 1000 values
    // where i is in range [1; mt19937_jumps_radix).
    unsigned int e = engine_id;
    for(unsigned int r = 0; r < mt19937_jumps_radixes; r++)
    {
        const unsigned int radix = e % mt19937_jumps_radix;
        e /= mt19937_jumps_radix;
        if(radix == 0)
        {
            continue;
        }

        // Compute jumping ahead with standard Horner method

        unsigned int ptr = 0;
        for(unsigned int i = threadIdx.x; i < mt19937_constants::n; i += block_size)
        {
            temp[i] = 0;
        }
        __syncthreads();

        const unsigned int* pf = jump + (r * (mt19937_jumps_radix - 1) + radix - 1) * mt19937_p_size;
        for(int pfi = mt19937_constants::mexp - 1; pfi >= 0; pfi--)
        {
            // Generate next state
            if(threadIdx.x == 0)
            {
                unsigned int t0 = temp[ptr];
                unsigned int t1 = temp[wrap_n(ptr + 1)];
                unsigned int tm = temp[wrap_n(ptr + mt19937_constants::m)];
                unsigned int y  = (t0 & mt19937_constants::upper_mask) | (t1 & mt19937_constants::lower_mask);
                temp[ptr]       = tm ^ (y >> 1) ^ (((y & 1) ? -1 : 0) & mt19937_constants::matrix_a);
            }
            __syncthreads();
            ptr = wrap_n(ptr + 1);

            if((pf[pfi / 32] >> (pfi % 32)) & 1)
            {
                // Add state to temp
                for(unsigned int i = 0; i < items_per_thread; i++)
                {
                    const unsigned int j = threadIdx.x;
                    if(i < items_per_thread - 1 || j < tail_n)
                    {
                        temp[wrap_n(ptr + i * block_size + j)] ^= state[i];
                    }
                }
                __syncthreads();
            }
        }

        // Jump of the next power of 2 will be applied to the current state
        const unsigned int j = threadIdx.x;
        for(unsigned int i = 0; i < items_per_thread; i++)
        {
            if(i < items_per_thread - 1 || j < tail_n)
            {
                state[i] = temp[wrap_n(ptr + i * block_size + j)];
            }
        }
        __syncthreads();
    }

    // Save state
    for(unsigned int i = 0; i < items_per_thread; i++)
    {
        const unsigned int j = threadIdx.x;
        if(i < items_per_thread - 1 || j < tail_n)
        {
            engines[engine_id * mt19937_constants::n + i * block_size + j] = state[i];
        }
    }
}

__device__ __forceinline__ void init_engines_mt19937(unsigned int* __restrict__ octo_engines,
                                                     const unsigned int* __restrict__ engines)
{
    constexpr unsigned int threads_per_generator = mt19937_octo_engine::threads_per_generator;
    const unsigned int     thread_id             = blockIdx.x * block_size + threadIdx.x;

    // every eight octo engines gather from the same engine
    mt19937_octo_engine_accessor<mt19937_stride> accessor(octo_engines);
    mt19937_octo_engine                          engine;
    engine.gather(&engines[thread_id / threads_per_generator * mt19937_constants::n], threadIdx);
    accessor.save(thread_id, engine);
}

/// The split of an output of `n` values at `data` into vectors of `output_width`, as MT19937's generator makes it.
template<class T, unsigned int output_width>
struct mt19937_split
{
    using vec_type = aligned_vec_type<T, output_width>;

    vec_type*    vec_data;
    size_t       vec_size;
    unsigned int head_size;
    unsigned int tail_size;

    __device__ __forceinline__ mt19937_split(T* data, size_t size)
    {
        const uintptr_t uintptr      = reinterpret_cast<uintptr_t>(data);
        const size_t    misalignment = (output_width - uintptr / sizeof(T) % output_width) % output_width;
        head_size                    = min<size_t>(size, misalignment);
        tail_size                    = (size - head_size) % output_width;
        vec_size                     = (size - head_size) / output_width;
        vec_data                     = reinterpret_cast<vec_type*>(data + misalignment);
    }
};

template<class T, class Distribution>
__device__ __forceinline__ void generate_short_mt19937(unsigned int* __restrict__ engines,
                                                       const unsigned int start_input,
                                                       T* __restrict__ data,
                                                       const size_t size,
                                                       Distribution distribution)
{
    constexpr unsigned int stride       = mt19937_stride;
    constexpr unsigned int input_width  = Distribution::input_width;
    constexpr unsigned int output_width = Distribution::output_width;

    using split = mt19937_split<T, output_width>;
    using VecT  = typename split::vec_type;
    const split        s(data, size);
    VecT* __restrict__ vec_data  = s.vec_data;
    const size_t       vec_size  = s.vec_size;
    const unsigned int head_size = s.head_size;
    const unsigned int tail_size = s.tail_size;

    const unsigned int thread_id = blockIdx.x * block_size + threadIdx.x;

    unsigned int input[input_width];
    alignas(VecT) T output[output_width];

    // Generate one extra VecT if data is not aligned by sizeof(VecT) or
    // size % output_width != 0
    const unsigned int extra           = (head_size > 0 || tail_size > 0) ? 1 : 0;
    bool               is_extra_thread = false;

    // Engines have enough values, generated by the previous generate_long_kernel call,
    // but not yet used.
    // Since values are loaded from global memory (so dynamic indexing is not a problem),
    // it is beneficial to calculate what iterations will actually write data.
    const unsigned int j_start = start_input / stride;
    const unsigned int j_end   = (start_input + vec_size + extra + stride - 1) / stride;
    for(unsigned int j = j_start; j < j_end; j++)
    {
        if(j * stride + thread_id >= start_input && j * stride + thread_id - start_input < vec_size + extra)
        {
            mt19937_octo_engine_accessor<stride> accessor(engines);
            for(unsigned int i = 0; i < input_width; i++)
            {
                input[i] = mt19937_octo_engine::temper(accessor.load_value(thread_id, j * input_width + i));
            }

            distribution(input, output);

            const size_t thread_index = j * stride + thread_id - start_input;

            // Mark an extra thread that will write head and tail
            is_extra_thread = thread_index == vec_size + extra - 1;

            if(thread_index < vec_size)
            {
                vec_data[thread_index] = *reinterpret_cast<VecT*>(output);
            }
        }
    }

    if constexpr(output_width > 1)
    {
        // Save head and tail, output was generated earlier
        if(is_extra_thread)
        {
            for(unsigned int o = 0; o < output_width; o++)
            {
                if(o < head_size)
                {
                    data[o] = output[o];
                }
                if(o > output_width - tail_size - 1)
                {
                    data[size + (output_width - tail_size - 1) - o] = output[o];
                }
            }
        }
    }
}

template<class T, class Distribution>
__device__ __forceinline__ void generate_long_mt19937(unsigned int* __restrict__ engines,
                                                      const unsigned int start_input,
                                                      T* __restrict__ data,
                                                      const size_t size,
                                                      Distribution distribution)
{
    constexpr unsigned int input_width      = Distribution::input_width;
    constexpr unsigned int output_width     = Distribution::output_width;
    constexpr unsigned int inputs_per_state
        = (mt19937_constants::n / mt19937_octo_engine::threads_per_generator) / input_width;
    constexpr unsigned int stride      = mt19937_stride;
    constexpr unsigned int full_stride = stride * inputs_per_state;

    using split = mt19937_split<T, output_width>;
    using VecT  = typename split::vec_type;
    const split        s(data, size);
    VecT* __restrict__ vec_data  = s.vec_data;
    const size_t       vec_size  = s.vec_size;
    const unsigned int head_size = s.head_size;
    const unsigned int tail_size = s.tail_size;

    const unsigned int thread_id = blockIdx.x * block_size + threadIdx.x;
    unsigned int       input[input_width];
    alignas(VecT) T    output[output_width];

    // Workaround: since load() and store() use the same indices, the compiler decides to keep
    // computed addresses alive wasting 78 * 2 VGPRs. block_dim.x equals to block_size but it is
    // a runtime value so save() will compute new addresses.
    mt19937_octo_engine_accessor<stride> accessor(engines);
    mt19937_octo_engine                  engine = accessor.load(blockIdx.x * blockDim.x + threadIdx.x);

    size_t base_index = 0;

    // Start sequence: at least some engines have values, generated by the previous call for
    // the end sequence, but not yet used.
    if(start_input > 0)
    {
        for(unsigned int j = 0; j < inputs_per_state; j++)
        {
            // Skip used values
            if(j * stride + thread_id >= start_input)
            {
                for(unsigned int i = 0; i < input_width; i++)
                {
                    input[i] = mt19937_octo_engine::temper(engine.get(j * input_width + i));
                }

                distribution(input, output);

                const size_t thread_index = j * stride + thread_id - start_input;
                vec_data[thread_index]    = *reinterpret_cast<VecT*>(output);
            }
        }
        base_index = full_stride - start_input;
    }

    // Middle sequence: all engines write n * stride values together and use them all
    // in a fast unrolled loop.
    for(; base_index + full_stride <= vec_size; base_index += full_stride)
    {
        engine.gen_next_n();
        for(unsigned int j = 0; j < inputs_per_state; j++)
        {
            for(unsigned int i = 0; i < input_width; i++)
            {
                input[i] = mt19937_octo_engine::temper(engine.get(j * input_width + i));
            }

            distribution(input, output);

            const size_t thread_index = base_index + j * stride + thread_id;
            vec_data[thread_index]    = *reinterpret_cast<VecT*>(output);
        }
    }

    // Generate one extra VecT if data is not aligned by sizeof(VecT) or
    // size % output_width != 0
    const unsigned int extra = (head_size > 0 || tail_size > 0) ? 1 : 0;

    // End sequence: generate n values but use only a required part of them
    if(base_index < vec_size + extra)
    {
        bool is_extra_thread = false;
        engine.gen_next_n();
        for(unsigned int j = 0; j < inputs_per_state; j++)
        {
            for(unsigned int i = 0; i < input_width; i++)
            {
                input[i] = mt19937_octo_engine::temper(engine.get(j * input_width + i));
            }

            distribution(input, output);

            const size_t thread_index = base_index + j * stride + thread_id;

            // Mark an extra thread that will write head and tail
            is_extra_thread = thread_index == vec_size + extra - 1;

            if(thread_index < vec_size)
            {
                vec_data[thread_index] = *reinterpret_cast<VecT*>(output);
            }
            else
            {
                break;
            }
        }

        if constexpr(output_width > 1)
        {
            // Save head and tail, output was generated earlier
            if(is_extra_thread)
            {
                for(unsigned int o = 0; o < output_width; o++)
                {
                    if(o < head_size)
                    {
                        data[o] = output[o];
                    }
                    if(o > output_width - tail_size - 1)
                    {
                        data[size + (output_width - tail_size - 1) - o] = output[o];
                    }
                }
            }
        }
    }

    // save state
    accessor.save(thread_id, engine);
}

// ---------------------------------------------------------------------------------------------------------------
// Sobol (library/src/rng/sobol.hpp): a block row per dimension, each value from one point.

template<bool Scrambled, class Engine, class Constant>
__forceinline__ __device__ Engine
    create_engine(const Constant* vectors, [[maybe_unused]] Constant scramble_constant, const unsigned int offset)
{
    if constexpr(Scrambled)
    {
        return Engine(vectors, scramble_constant, offset);
    }
    else
    {
        return Engine(vectors, offset);
    }
}

template<bool Scrambled, class Engine, class Constant, class T, class Distribution>
__device__ __forceinline__ void generate_sobol(T*                 data,
                                               const size_t       n,
                                               const Constant*    direction_vectors,
                                               const Constant*    scramble_constants,
                                               const unsigned int offset,
                                               Distribution       distribution)
{
    constexpr unsigned int output_per_thread = sizeof(T) >= sizeof(int) ? 1 : sizeof(int) / sizeof(T);
    using vec_type                           = aligned_vec_type<T, output_per_thread>;

    const unsigned int dimension = blockIdx.y;
    const unsigned int engine_id = blockIdx.x * blockDim.x + threadIdx.x;
    const unsigned int stride    = gridDim.x * blockDim.x;
    size_t             index     = engine_id;

    // Each thread of the current block uses the same direction vectors
    // (the dimension is determined by blockIdx.y)
    constexpr unsigned int vector_size = sizeof(Constant) == 4 ? 32 : 64;
    const Constant*        vectors_ptr = direction_vectors + dimension * vector_size;

    const Constant scramble_constant = Scrambled ? scramble_constants[dimension] : 0;

    data += dimension * n;

    // All distributions generate one output from one input
    // Generation of, for example, 2 shorts from 1 uint or
    // 2 floats from 2 uints using Box-Muller transformation
    // is impossible because the resulting sequence is not
    // quasi-random anymore.
    if constexpr(output_per_thread == 1)
    {
        const unsigned int engine_offset = engine_id * output_per_thread;
        Engine engine = create_engine<Scrambled, Engine>(vectors_ptr, scramble_constant, offset + engine_offset);

        while(index < n)
        {
            data[index] = distribution(engine.current());
            engine.discard_stride(stride);
            index += stride;
        }
    }
    else
    {
        const uintptr_t    uintptr      = reinterpret_cast<uintptr_t>(data);
        const size_t       misalignment = (output_per_thread - uintptr / sizeof(T)) % output_per_thread;
        const unsigned int head_size    = min<size_t>(n, misalignment);
        const unsigned int tail_size    = (n - head_size) % output_per_thread;
        const size_t       vec_n        = (n - head_size) / output_per_thread;

        const unsigned int engine_offset
            = engine_id * output_per_thread + (engine_id == 0 ? 0 : head_size); // The first engine writes head_size values
        Engine engine = create_engine<Scrambled, Engine>(vectors_ptr, scramble_constant, offset + engine_offset);

        if(engine_id == 0)
        {
            // If data is not aligned by sizeof(vec_type)
            for(unsigned int o = 0; o < head_size; o++)
            {
                data[o] = distribution(engine.current());
                engine.discard();
            }
        }

        vec_type* vec_data = reinterpret_cast<vec_type*>(data + misalignment);
        while(index < vec_n)
        {
            Engine engine_copy = engine;

            alignas(vec_type) T output[output_per_thread];
            for(unsigned int i = 0; i < output_per_thread; i++)
            {
                output[i] = distribution(engine.current());
                engine.discard();
            }

            vec_data[index] = *reinterpret_cast<vec_type*>(output);
            // Restore from a copy and use fast discard_stride with power of 2 stride
            engine = engine_copy;
            engine.discard_stride(stride * output_per_thread);
            index += stride;
        }

        if(index == vec_n)
        {
            // Fill tail values (up to output_per_thread-1)
            for(unsigned int o = 0; o < tail_size; o++)
            {
                data[n - tail_size + o] = distribution(engine.current());
                engine.discard();
            }
        }
    }
}

} // namespace zlocm

using zlocm::block_size;

// ---------------------------------------------------------------------------------------------------------------
// Kernels. `a` and `b` are the mean and standard deviation of the normal kinds (exact in the output's type), or the
// lambda of the approximated Poisson kind; `dis` is the Poisson table (an alias table, or Sobol's CDF).

#define ZLOCM_HALF(x) __double2half(x)

// The functors of a generator: NAME(kind, T, functor).
#define ZLOCM_UNIVERSAL_KINDS(K, S, W64)                                                         \
    K(u8, unsigned char, (uniform_distribution<unsigned char, S>()))                             \
    K(u16, unsigned short, (uniform_distribution<unsigned short, S>()))                          \
    K(u32, unsigned int, (uniform_distribution<unsigned int, S>()))                              \
    K(f16, __half, (uniform_distribution<__half, S>()))                                          \
    K(f32, float, (uniform_distribution<float, S>()))                                            \
    K(f64, double, (uniform_distribution<double, S>()))                                          \
    K(normal_f16, __half, (normal_distribution<__half, S, 4>(ZLOCM_HALF(a), ZLOCM_HALF(b))))     \
    K(normal_f32, float, (normal_distribution<float, S, 4>((float)a, (float)b)))                 \
    K(normal_f64, double, (normal_distribution<double, S, W64>(a, b)))                           \
    K(lognormal_f16, __half, (log_normal_distribution<__half, S, 4>(ZLOCM_HALF(a), ZLOCM_HALF(b)))) \
    K(lognormal_f32, float, (log_normal_distribution<float, S, 4>((float)a, (float)b)))          \
    K(lognormal_f64, double, (log_normal_distribution<double, S, W64>(a, b)))                    \
    K(poisson, unsigned int, (poisson_distribution<DISCRETE_METHOD_ALIAS>(dis)))                 \
    K(poisson_huge, unsigned int, (poisson_distribution_huge(a)))

#define ZLOCM_MRG_KINDS(K, ST)                                                                             \
    K(u8, unsigned char, (mrg_engine_uniform_distribution<unsigned char, ST>()))                           \
    K(u16, unsigned short, (mrg_engine_uniform_distribution<unsigned short, ST>()))                        \
    K(u32, unsigned int, (mrg_engine_uniform_distribution<unsigned int, ST>()))                            \
    K(f16, __half, (mrg_engine_uniform_distribution<__half, ST>()))                                        \
    K(f32, float, (mrg_engine_uniform_distribution<float, ST>()))                                          \
    K(f64, double, (mrg_engine_uniform_distribution<double, ST>()))                                        \
    K(normal_f16, __half, (mrg_engine_normal_distribution<__half, ST>(ZLOCM_HALF(a), ZLOCM_HALF(b))))      \
    K(normal_f32, float, (mrg_engine_normal_distribution<float, ST>((float)a, (float)b)))                  \
    K(normal_f64, double, (mrg_engine_normal_distribution<double, ST>(a, b)))                              \
    K(lognormal_f16, __half, (mrg_engine_log_normal_distribution<__half, ST>(ZLOCM_HALF(a), ZLOCM_HALF(b)))) \
    K(lognormal_f32, float, (mrg_engine_log_normal_distribution<float, ST>((float)a, (float)b)))           \
    K(lognormal_f64, double, (mrg_engine_log_normal_distribution<double, ST>(a, b)))                       \
    K(poisson,                                                                                             \
      unsigned int,                                                                                        \
      (mrg_engine_poisson_distribution<ST, poisson_distribution<DISCRETE_METHOD_ALIAS>>(                   \
          poisson_distribution<DISCRETE_METHOD_ALIAS>(dis))))                                              \
    K(poisson_huge,                                                                                        \
      unsigned int,                                                                                        \
      (mrg_engine_poisson_distribution<ST, poisson_distribution_huge>(poisson_distribution_huge(a))))

// The Sobol functors (one value from one point).
#define ZLOCM_SOBOL_KINDS(K)                                                                                \
    K(u8, unsigned char, (sobol_uniform_distribution<unsigned char>()))                                     \
    K(u16, unsigned short, (sobol_uniform_distribution<unsigned short>()))                                  \
    K(u32, unsigned int, (sobol_uniform_distribution<unsigned int>()))                                      \
    K(f16, __half, (sobol_uniform_distribution<__half>()))                                                  \
    K(f32, float, (sobol_uniform_distribution<float>()))                                                    \
    K(f64, double, (sobol_uniform_distribution<double>()))                                                  \
    K(normal_f16, __half, (sobol_normal_distribution<__half>(ZLOCM_HALF(a), ZLOCM_HALF(b))))                \
    K(normal_f32, float, (sobol_normal_distribution<float>((float)a, (float)b)))                            \
    K(normal_f64, double, (sobol_normal_distribution<double>(a, b)))                                        \
    K(lognormal_f16, __half, (sobol_log_normal_distribution<__half>(ZLOCM_HALF(a), ZLOCM_HALF(b))))         \
    K(lognormal_f32, float, (sobol_log_normal_distribution<float>((float)a, (float)b)))                     \
    K(lognormal_f64, double, (sobol_log_normal_distribution<double>(a, b)))                                 \
    K(poisson, unsigned int, (poisson_distribution<DISCRETE_METHOD_CDF>(dis)))                              \
    K(poisson_huge, unsigned int, (poisson_distribution_huge(a)))

// The parameters every generation kernel ends with.
#define ZLOCM_TAIL_PARAMS void *data, size_t n, double a, double b, rocrand_discrete_distribution_st dis
#define ZLOCM_UNUSED_TAIL \
    (void)a;              \
    (void)b;              \
    (void)dis

// Threefry and PHILOX4_32_10: the engine is made from the seed and the position of its next number.
#define ZLOCM_THREEFRY_KERNEL(NAME, ENGINE)                                                          \
    template<class T, class D>                                                                       \
    __device__ __forceinline__ void NAME##_run(unsigned long long seed,                              \
                                               unsigned long long offset,                            \
                                               void*              data,                              \
                                               size_t             n,                                 \
                                               D                  d)                                 \
    {                                                                                                \
        zlocm::generate_threefry(zlocm::threefry_device_engine<rocrand_device::ENGINE>(seed, 0, offset), \
                                 static_cast<T*>(data),                                              \
                                 n,                                                                  \
                                 d);                                                                 \
    }
#define ZLOCM_TF(NAME, KIND, T, F)                                                                     \
    extern "C" __global__ __launch_bounds__(block_size) void rand_##NAME##_##KIND(                    \
        unsigned long long seed,                                                                     \
        unsigned long long offset,                                                                   \
        ZLOCM_TAIL_PARAMS)                                                                           \
    {                                                                                                \
        ZLOCM_UNUSED_TAIL;                                                                           \
        NAME##_run<T>(seed, offset, data, n, F);                                                     \
    }

ZLOCM_THREEFRY_KERNEL(threefry2x32_20, threefry2x32_20_engine)
ZLOCM_THREEFRY_KERNEL(threefry2x64_20, threefry2x64_20_engine)
ZLOCM_THREEFRY_KERNEL(threefry4x32_20, threefry4x32_20_engine)
ZLOCM_THREEFRY_KERNEL(threefry4x64_20, threefry4x64_20_engine)

template<class T, class D>
__device__ __forceinline__ void
    philox4x32_10_run(unsigned long long seed, unsigned long long offset, void* data, size_t n, D d)
{
    zlocm::generate_philox(zlocm::philox4x32_10_device_engine(seed, 0, offset), static_cast<T*>(data), n, d);
}

#define ZLOCM_TF_2X32(KIND, T, F) ZLOCM_TF(threefry2x32_20, KIND, T, F)
#define ZLOCM_TF_2X64(KIND, T, F) ZLOCM_TF(threefry2x64_20, KIND, T, F)
#define ZLOCM_TF_4X32(KIND, T, F) ZLOCM_TF(threefry4x32_20, KIND, T, F)
#define ZLOCM_TF_4X64(KIND, T, F) ZLOCM_TF(threefry4x64_20, KIND, T, F)
#define ZLOCM_PHILOX(KIND, T, F) ZLOCM_TF(philox4x32_10, KIND, T, F)

// rocRAND gives Threefry2x32's double normals a maximum input width of 2.
ZLOCM_UNIVERSAL_KINDS(ZLOCM_TF_2X32, unsigned int, 2)
ZLOCM_UNIVERSAL_KINDS(ZLOCM_TF_4X32, unsigned int, 4)
ZLOCM_UNIVERSAL_KINDS(ZLOCM_TF_2X64, unsigned long long, 4)
ZLOCM_UNIVERSAL_KINDS(ZLOCM_TF_4X64, unsigned long long, 4)
ZLOCM_TF_2X64(u64, unsigned long long, (uniform_distribution<unsigned long long, unsigned long long>()))
ZLOCM_TF_4X64(u64, unsigned long long, (uniform_distribution<unsigned long long, unsigned long long>()))
ZLOCM_UNIVERSAL_KINDS(ZLOCM_PHILOX, unsigned int, 4)

// XORWOW, MRG32K3A, MRG31K3P and LFSR113: engines in device memory and the index of the next.
#define ZLOCM_STATEFUL(NAME, ENGINE, LFSR, KIND, T, F)                                                 \
    extern "C" __global__ __launch_bounds__(block_size) void rand_##NAME##_##KIND(                    \
        ENGINE* engines,                                                                             \
        unsigned int start_engine_id,                                                                \
        ZLOCM_TAIL_PARAMS)                                                                           \
    {                                                                                                \
        ZLOCM_UNUSED_TAIL;                                                                           \
        zlocm::generate_stateful<LFSR>(engines, start_engine_id, static_cast<T*>(data), n, F);       \
    }

#define ZLOCM_XORWOW(KIND, T, F) ZLOCM_STATEFUL(xorwow, rocrand_device::xorwow_engine, false, KIND, T, F)
#define ZLOCM_MRG32K3A(KIND, T, F) ZLOCM_STATEFUL(mrg32k3a, rocrand_device::mrg32k3a_engine, false, KIND, T, F)
#define ZLOCM_MRG31K3P(KIND, T, F) ZLOCM_STATEFUL(mrg31k3p, rocrand_device::mrg31k3p_engine, false, KIND, T, F)
#define ZLOCM_LFSR113(KIND, T, F) ZLOCM_STATEFUL(lfsr113, rocrand_device::lfsr113_engine, true, KIND, T, F)

ZLOCM_UNIVERSAL_KINDS(ZLOCM_XORWOW, unsigned int, 4)
ZLOCM_MRG_KINDS(ZLOCM_MRG32K3A, rocrand_state_mrg32k3a)
ZLOCM_MRG_KINDS(ZLOCM_MRG31K3P, rocrand_state_mrg31k3p)
ZLOCM_UNIVERSAL_KINDS(ZLOCM_LFSR113, unsigned int, 4)

// The engines of XORWOW and the MRG types, from the seed, as rocRAND makes them.
#define ZLOCM_INIT(NAME, ENGINE)                                                                                \
    extern "C" __global__ __launch_bounds__(block_size) void rand_##NAME##_init(ENGINE*            engines,       \
                                                                                unsigned int       start_engine_id, \
                                                                                unsigned int       engines_size,  \
                                                                                unsigned long long seed,          \
                                                                                unsigned long long offset)        \
    {                                                                                                           \
        zlocm::init_engines_mrg(engines, start_engine_id, engines_size, seed, offset);                          \
    }
ZLOCM_INIT(xorwow, rocrand_device::xorwow_engine)
ZLOCM_INIT(mrg32k3a, rocrand_device::mrg32k3a_engine)
ZLOCM_INIT(mrg31k3p, rocrand_device::mrg31k3p_engine)

extern "C" __global__ __launch_bounds__(block_size) void rand_lfsr113_init(rocrand_device::lfsr113_engine* engines,
                                                                           unsigned int start_engine_id,
                                                                           unsigned int engines_size,
                                                                           uint4        seeds,
                                                                           unsigned int offset)
{
    const unsigned int engine_id = blockIdx.x * blockDim.x + threadIdx.x;
    if(engine_id < engines_size)
    {
        engines[engine_id] = rocrand_device::lfsr113_engine(seeds,
                                                            engine_id,
                                                            offset + (engine_id < start_engine_id ? 1 : 0));
    }
}

// MTGP32: 512 engines, one a block.
#define ZLOCM_MTGP32(KIND, T, F)                                                                                 \
    extern "C" __global__ __launch_bounds__(block_size) void rand_mtgp32_##KIND(zlocm::mtgp32_device_engine* engines, \
                                                                                ZLOCM_TAIL_PARAMS)               \
    {                                                                                                            \
        ZLOCM_UNUSED_TAIL;                                                                                       \
        zlocm::generate_mtgp(engines, static_cast<T*>(data), n, F);                                              \
    }
ZLOCM_UNIVERSAL_KINDS(ZLOCM_MTGP32, unsigned int, 4)

/// The body of `rocrand_make_state_mtgp32` (rocrand_mtgp32.h) for engine `i` below `n`, a thread each.
extern "C" __global__ __launch_bounds__(block_size) void
    rand_mtgp32_init(rocrand_state_mtgp32* state, int n, unsigned long long seed)
{
    const int i = blockIdx.x * blockDim.x + threadIdx.x;
    if(i >= n)
    {
        return;
    }
    const mtgp32_fast_params* params  = mtgp32dc_params_fast_11213;
    rocrand_state_mtgp32*     h_state = state;
    seed                              = seed ^ (seed >> 32);
    zlocm::mtgp32_init_state(&(h_state[i].m_state.status[0]), &params[i], (unsigned int)seed + i + 1);
    h_state[i].m_state.offset = 0;
    h_state[i].m_state.id     = i;
    h_state[i].pos_tbl        = params[i].pos;
    h_state[i].sh1_tbl        = params[i].sh1;
    h_state[i].sh2_tbl        = params[i].sh2;
    h_state[i].mask           = params[0].mask;
    for(int j = 0; j < MTGP_TS; j++)
    {
        h_state[i].param_tbl[j]         = params[i].tbl[j];
        h_state[i].temper_tbl[j]        = params[i].tmp_tbl[j];
        h_state[i].single_temper_tbl[j] = params[i].flt_tmp_tbl[j];
    }
}

// MT19937: the jump ahead (blocks of 128 threads, one an engine), the octo engines made from the engines, and the
// short and long generation kernels.
extern "C" __global__ __launch_bounds__(zlocm::mt19937_jump_threads) void
    rand_mt19937_jump(unsigned int* engines, unsigned long long seed, const unsigned int* jump)
{
    zlocm::jump_ahead_mt19937(engines, seed, jump);
}

extern "C" __global__ __launch_bounds__(block_size) void rand_mt19937_init(unsigned int*       octo_engines,
                                                                           const unsigned int* engines)
{
    zlocm::init_engines_mt19937(octo_engines, engines);
}

#define ZLOCM_MT19937(KIND, T, F)                                                                          \
    extern "C" __global__ __launch_bounds__(block_size) void rand_mt19937_short_##KIND(                     \
        unsigned int* engines,                                                                             \
        unsigned int start_input,                                                                          \
        ZLOCM_TAIL_PARAMS)                                                                                 \
    {                                                                                                      \
        ZLOCM_UNUSED_TAIL;                                                                                 \
        zlocm::generate_short_mt19937(engines, start_input, static_cast<T*>(data), n, F);                  \
    }                                                                                                      \
    extern "C" __global__ __launch_bounds__(block_size) void rand_mt19937_long_##KIND(                      \
        unsigned int* engines,                                                                             \
        unsigned int start_input,                                                                          \
        ZLOCM_TAIL_PARAMS)                                                                                 \
    {                                                                                                      \
        ZLOCM_UNUSED_TAIL;                                                                                 \
        zlocm::generate_long_mt19937(engines, start_input, static_cast<T*>(data), n, F);                   \
    }
ZLOCM_UNIVERSAL_KINDS(ZLOCM_MT19937, unsigned int, 4)

// Sobol: blocks of 256 threads, a row of the grid per dimension; `n` values a dimension.
#define ZLOCM_SOBOL(NAME, SCRAMBLED, ENGINE, C, KIND, T, F)                                                \
    extern "C" __global__ __launch_bounds__(block_size) void rand_##NAME##_##KIND(                          \
        const C* vectors,                                                                                  \
        const C* constants,                                                                                \
        unsigned int offset,                                                                               \
        ZLOCM_TAIL_PARAMS)                                                                                 \
    {                                                                                                      \
        ZLOCM_UNUSED_TAIL;                                                                                 \
        zlocm::generate_sobol<SCRAMBLED, ENGINE>(static_cast<T*>(data), n, vectors, constants, offset, F); \
    }
#define ZLOCM_SOBOL32(KIND, T, F) \
    ZLOCM_SOBOL(sobol32, false, rocrand_device::sobol32_engine<false>, unsigned int, KIND, T, F)
#define ZLOCM_SCRAMBLED_SOBOL32(KIND, T, F) \
    ZLOCM_SOBOL(scrambled_sobol32, true, rocrand_device::scrambled_sobol32_engine<false>, unsigned int, KIND, T, F)
#define ZLOCM_SOBOL64(KIND, T, F) \
    ZLOCM_SOBOL(sobol64, false, rocrand_device::sobol64_engine<false>, unsigned long long, KIND, T, F)
#define ZLOCM_SCRAMBLED_SOBOL64(KIND, T, F) \
    ZLOCM_SOBOL(scrambled_sobol64, true, rocrand_device::scrambled_sobol64_engine<false>, unsigned long long, KIND, T, F)
ZLOCM_SOBOL_KINDS(ZLOCM_SOBOL32)
ZLOCM_SOBOL_KINDS(ZLOCM_SCRAMBLED_SOBOL32)
ZLOCM_SOBOL_KINDS(ZLOCM_SOBOL64)
ZLOCM_SOBOL_KINDS(ZLOCM_SCRAMBLED_SOBOL64)
ZLOCM_SOBOL64(u64, unsigned long long, (sobol_uniform_distribution<unsigned long long>()))
ZLOCM_SCRAMBLED_SOBOL64(u64, unsigned long long, (sobol_uniform_distribution<unsigned long long>()))

// The sizes zlocm-rand allocates for an engine's state.
static_assert(sizeof(rocrand_device::xorwow_engine) == 24, "XORWOW state");
static_assert(sizeof(rocrand_device::mrg32k3a_engine) == 24, "MRG32K3A state");
static_assert(sizeof(rocrand_device::mrg31k3p_engine) == 24, "MRG31K3P state");
static_assert(sizeof(rocrand_device::lfsr113_engine) == 32, "LFSR113 state");
static_assert(sizeof(zlocm::mtgp32_device_engine) == 4312, "MTGP32 state");
