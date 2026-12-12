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

// zlocm: the distribution functors of rocRAND 7.2.4's library/src/rng/distribution/{uniform,normal,log_normal,
// discrete,poisson}.hpp, copied in that order. Left out: the MRG32K3A compatibility types, the per-generator maximum
// input widths (zlocm's kernels name the width), the host-side table factory and the Poisson manager (zlocm-rand
// builds the tables in Rust). Changed: the constructors are `__host__ __device__`, as zlocm's kernels build the
// functors on the device.

#ifndef ZLOCM_RAND_DISTRIBUTIONS_HPP_
#define ZLOCM_RAND_DISTRIBUTIONS_HPP_

#include "rocrand/rocrand_discrete.h"
#include "rocrand/rocrand_normal.h"
#include "rocrand/rocrand_uniform.h"

#include <hip/hip_runtime.h>

#include <math.h>

namespace rocrand_impl::host
{

inline constexpr unsigned int normal_distribution_max_input_width_default     = 4;
inline constexpr unsigned int log_normal_distribution_max_input_width_default = 4;

template<class Output, class Input = unsigned int>
struct uniform_distribution;

template<>
struct uniform_distribution<unsigned int, unsigned int>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 1;

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[1], unsigned int (&output)[1]) const
    {
        unsigned int v = input[0];
        output[0]      = v;
    }
};

template<>
struct uniform_distribution<unsigned char, unsigned int>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 4;

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[1], unsigned char (&output)[4]) const
    {
        unsigned int v                           = input[0];
        *reinterpret_cast<unsigned int*>(output) = v;
    }
};

template<>
struct uniform_distribution<unsigned short, unsigned int>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 2;

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[1], unsigned short (&output)[2]) const
    {
        unsigned int v                           = input[0];
        *reinterpret_cast<unsigned int*>(output) = v;
    }
};

template<>
struct uniform_distribution<float, unsigned int>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 1;

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[1], float (&output)[1]) const
    {
        output[0] = rocrand_device::detail::uniform_distribution(input[0]);
    }
};

template<>
struct uniform_distribution<double, unsigned int>
{
    static constexpr unsigned int input_width  = 2;
    static constexpr unsigned int output_width = 1;

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[2], double (&output)[1]) const
    {
        output[0] = rocrand_device::detail::uniform_distribution_double(input[0], input[1]);
    }
};

template<>
struct uniform_distribution<__half, unsigned int>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 2;

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[1], __half (&output)[2]) const
    {
        unsigned int v = input[0];
        output[0]      = rocrand_device::detail::uniform_distribution_half(static_cast<short>(v));
        output[1] = rocrand_device::detail::uniform_distribution_half(static_cast<short>(v >> 16));
    }
};

// 64 bit Universal

template<>
struct uniform_distribution<unsigned long long, unsigned long long>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 1;

    __forceinline__ __host__ __device__
    void operator()(const unsigned long long (&input)[1], unsigned long long (&output)[1]) const
    {
        unsigned long long v = input[0];
        output[0]            = v;
    }
};

template<>
struct uniform_distribution<unsigned char, unsigned long long>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 8;

    __forceinline__ __host__ __device__
    void operator()(const unsigned long long (&input)[1], unsigned char (&output)[8]) const
    {
        unsigned long long v                           = input[0];
        *reinterpret_cast<unsigned long long*>(output) = v;
    }
};

template<>
struct uniform_distribution<unsigned short, unsigned long long>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 4;

    __forceinline__ __host__ __device__
    void operator()(const unsigned long long (&input)[1], unsigned short (&output)[4]) const
    {
        unsigned long long v                           = input[0];
        *reinterpret_cast<unsigned long long*>(output) = v;
    }
};

template<>
struct uniform_distribution<unsigned int, unsigned long long>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 2;

    __forceinline__ __host__ __device__
    void operator()(const unsigned long long (&input)[1], unsigned int (&output)[2]) const
    {
        unsigned long long v                           = input[0];
        *reinterpret_cast<unsigned long long*>(output) = v;
    }
};

template<>
struct uniform_distribution<float, unsigned long long>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 1;

    __forceinline__ __host__ __device__
    void operator()(const unsigned long long (&input)[1], float (&output)[1]) const
    {
        output[0] = rocrand_device::detail::uniform_distribution(input[0]);
    }
};

template<>
struct uniform_distribution<double, unsigned long long>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 1;

    __forceinline__ __host__ __device__
    void operator()(const unsigned long long (&input)[1], double (&output)[1]) const
    {
        output[0] = rocrand_device::detail::uniform_distribution_double(input[0]);
    }
};

template<>
struct uniform_distribution<__half, unsigned long long>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 4;

    __forceinline__ __host__ __device__
    void operator()(const unsigned long long (&input)[1], __half (&output)[4]) const
    {
        unsigned long long v = input[0];
        output[0] = rocrand_device::detail::uniform_distribution_half(static_cast<short>(v));
        output[1] = rocrand_device::detail::uniform_distribution_half(static_cast<short>(v >> 16));
        output[2] = rocrand_device::detail::uniform_distribution_half(static_cast<short>(v >> 32));
        output[3] = rocrand_device::detail::uniform_distribution_half(static_cast<short>(v >> 48));
    }
};

// Mrg32k3a and Mrg31k3p

template<class T, typename state_type>
struct mrg_engine_uniform_distribution;

template<typename state_type>
struct mrg_engine_uniform_distribution<unsigned int, state_type>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 1;

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[1], unsigned int (&output)[1]) const
    {
        unsigned int v
            = rocrand_device::detail::mrg_uniform_distribution_uint<state_type>(input[0]);
        output[0] = v;
    }
};

template<typename state_type>
struct mrg_engine_uniform_distribution<unsigned char, state_type>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 4;

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[1], unsigned char (&output)[4]) const
    {
        unsigned int v
            = rocrand_device::detail::mrg_uniform_distribution_uint<state_type>(input[0]);
        *reinterpret_cast<unsigned int*>(output) = v;
    }
};

template<typename state_type>
struct mrg_engine_uniform_distribution<unsigned short, state_type>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 2;

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[1], unsigned short (&output)[2]) const
    {
        unsigned int v
            = rocrand_device::detail::mrg_uniform_distribution_uint<state_type>(input[0]);
        *reinterpret_cast<unsigned int*>(output) = v;
    }
};

template<typename state_type>
struct mrg_engine_uniform_distribution<float, state_type>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 1;

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[1], float (&output)[1]) const
    {
        output[0] = rocrand_device::detail::mrg_uniform_distribution<state_type>(input[0]);
    }
};

template<typename state_type>
struct mrg_engine_uniform_distribution<double, state_type>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 1;

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[1], double (&output)[1]) const
    {
        output[0] = rocrand_device::detail::mrg_uniform_distribution_double<state_type>(input[0]);
    }
};

template<typename state_type>
struct mrg_engine_uniform_distribution<__half, state_type>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 2;

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[1], __half (&output)[2]) const
    {
        unsigned int v
            = rocrand_device::detail::mrg_uniform_distribution_uint<state_type>(input[0]);
        output[0] = rocrand_device::detail::uniform_distribution_half(static_cast<short>(v));
        output[1] = rocrand_device::detail::uniform_distribution_half(static_cast<short>(v >> 16));
    }
};

// Sobol

template<class T>
struct sobol_uniform_distribution;

template<>
struct sobol_uniform_distribution<unsigned long long int>
{
    __forceinline__ __host__ __device__
    unsigned long long int
        operator()(const unsigned long long int v) const
    {
        return v;
    }
};

template<>
struct sobol_uniform_distribution<unsigned int>
{
    template<class DirectionVectorType>
    __forceinline__ __host__ __device__
    unsigned int
        operator()(const DirectionVectorType v) const
    {
        constexpr int bit_shift = ((sizeof(DirectionVectorType) - sizeof(unsigned int)) * 8);
        return v >> bit_shift;
    }
};

template<>
struct sobol_uniform_distribution<unsigned char>
{
    template<class DirectionVectorType>
    __forceinline__ __host__ __device__
    unsigned char
        operator()(const DirectionVectorType v) const
    {
        constexpr int bit_shift = ((sizeof(DirectionVectorType) - sizeof(unsigned char)) * 8);
        return static_cast<unsigned char>(v >> bit_shift);
    }
};

template<>
struct sobol_uniform_distribution<unsigned short>
{
    template<class DirectionVectorType>
    __forceinline__ __host__ __device__
    unsigned short
        operator()(const DirectionVectorType v) const
    {
        constexpr int bit_shift = ((sizeof(DirectionVectorType) - sizeof(unsigned short)) * 8);
        return static_cast<unsigned short>(v >> bit_shift);
    }
};

template<>
struct sobol_uniform_distribution<float>
{
    template<class DirectionVectorType>
    __forceinline__ __host__ __device__
    float
        operator()(const DirectionVectorType v) const
    {
        return rocrand_device::detail::uniform_distribution(v);
    }
};

template<>
struct sobol_uniform_distribution<double>
{
    template<class DirectionVectorType>
    __forceinline__ __host__ __device__
    double
        operator()(const DirectionVectorType v) const
    {
        return rocrand_device::detail::uniform_distribution_double(v);
    }
};

template<>
struct sobol_uniform_distribution<__half>
{
    template<class DirectionVectorType>
    __forceinline__ __host__ __device__
    __half
        operator()(const DirectionVectorType v) const
    {
        constexpr int bit_shift = ((sizeof(DirectionVectorType) - sizeof(unsigned short)) * 8);
        return rocrand_device::detail::uniform_distribution_half(
            static_cast<unsigned short>(v >> bit_shift));
    }
};

// Universal

template<class Output,
         class Input                = unsigned int,
         unsigned int MaxInputWidth = normal_distribution_max_input_width_default>
struct normal_distribution;

template<>
struct normal_distribution<float, unsigned int, 4>
{
    static constexpr unsigned int input_width  = 2;
    static constexpr unsigned int output_width = 2;

    const float mean;
    const float stddev;

    __host__ __device__ normal_distribution(float mean, float stddev) : mean(mean), stddev(stddev) {}

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[2], float (&output)[2]) const
    {
        float2 v  = rocrand_device::detail::normal_distribution2(input[0], input[1]);
        output[0] = mean + v.x * stddev;
        output[1] = mean + v.y * stddev;
    }
};

template<>
struct normal_distribution<double, unsigned int, 2>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 1;

    const double mean;
    const double stddev;

    __host__ __device__ normal_distribution(double mean, double stddev) : mean(mean), stddev(stddev) {}

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[1], double (&output)[1]) const
    {
        double v  = rocrand_device::detail::normal_distribution_double(input[0]);
        output[0] = mean + v * stddev;
    }
};

template<>
struct normal_distribution<double, unsigned int, 4>
{
    static constexpr unsigned int input_width  = 4;
    static constexpr unsigned int output_width = 2;

    const double mean;
    const double stddev;

    __host__ __device__ normal_distribution(double mean, double stddev) : mean(mean), stddev(stddev) {}

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[4], double (&output)[2]) const
    {
        double2 v = rocrand_device::detail::normal_distribution_double2(
            make_uint4(input[0], input[1], input[2], input[3]));
        output[0] = mean + v.x * stddev;
        output[1] = mean + v.y * stddev;
    }
};

template<>
struct normal_distribution<__half, unsigned int, 4>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 2;

    const __half2 mean;
    const __half2 stddev;

    __host__ __device__ normal_distribution(__half mean, __half stddev) : mean(mean, mean), stddev(stddev, stddev) {}

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[1], __half (&output)[2]) const
    {
        __half2 v = rocrand_device::detail::normal_distribution_half2(input[0]);
#if defined(ROCRAND_HALF_MATH_SUPPORTED)
        *reinterpret_cast<__half2*>(output) = __hfma2(v, stddev, mean);
#else
        output[0] = __float2half(__low2float(mean) + (__low2float(stddev) * __low2float(v)));
        output[1] = __float2half(__low2float(mean) + (__low2float(stddev) * __high2float(v)));
#endif
    }
};

// 64 bit Universal

template<>
struct normal_distribution<float, unsigned long long, 4>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 2;

    const float mean;
    const float stddev;

    __host__ __device__ normal_distribution(float mean, float stddev) : mean(mean), stddev(stddev) {}

    __forceinline__ __host__ __device__
    void operator()(const unsigned long long (&input)[1], float (&output)[2]) const
    {
        float2 v  = rocrand_device::detail::normal_distribution2(input[0]);
        output[0] = mean + v.x * stddev;
        output[1] = mean + v.y * stddev;
    }
};

template<>
struct normal_distribution<double, unsigned long long, 4>
{
    static constexpr unsigned int input_width  = 2;
    static constexpr unsigned int output_width = 2;

    const double mean;
    const double stddev;

    __host__ __device__ normal_distribution(double mean, double stddev) : mean(mean), stddev(stddev) {}

    __forceinline__ __host__ __device__
    void operator()(const unsigned long long (&input)[2], double (&output)[2]) const
    {
        double2 v = rocrand_device::detail::normal_distribution_double2(
            make_ulonglong2(input[0], input[1]));
        output[0] = mean + v.x * stddev;
        output[1] = mean + v.y * stddev;
    }
};

template<>
struct normal_distribution<__half, unsigned long long, 4>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 2;

    const __half2 mean;
    const __half2 stddev;

    __host__ __device__ normal_distribution(__half mean, __half stddev) : mean(mean, mean), stddev(stddev, stddev) {}

    __forceinline__ __host__ __device__
    void operator()(const unsigned long long (&input)[1], __half (&output)[2]) const
    {
        __half2 v = rocrand_device::detail::normal_distribution_half2(input[0]);
#if defined(ROCRAND_HALF_MATH_SUPPORTED)
        *reinterpret_cast<__half2*>(output) = __hfma2(v, stddev, mean);
#else
        output[0] = __float2half(__low2float(mean) + (__low2float(stddev) * __low2float(v)));
        output[1] = __float2half(__low2float(mean) + (__low2float(stddev) * __high2float(v)));
#endif
    }
};

// Mrg32k3a

template<class T, typename engine>
struct mrg_engine_normal_distribution;

template<typename state_type>
struct mrg_engine_normal_distribution<float, state_type>
{
    static constexpr unsigned int input_width  = 2;
    static constexpr unsigned int output_width = 2;

    const float mean;
    const float stddev;

    __host__ __device__ mrg_engine_normal_distribution(float mean, float stddev) : mean(mean), stddev(stddev) {}

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[2], float (&output)[2]) const
    {
        float2 v = rocrand_device::detail::mrg_normal_distribution2<state_type>(input[0], input[1]);
        output[0] = mean + v.x * stddev;
        output[1] = mean + v.y * stddev;
    }
};

template<typename state_type>
struct mrg_engine_normal_distribution<double, state_type>
{
    static constexpr unsigned int input_width  = 2;
    static constexpr unsigned int output_width = 2;

    const double mean;
    const double stddev;

    __host__ __device__ mrg_engine_normal_distribution(double mean, double stddev) : mean(mean), stddev(stddev) {}

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[2], double (&output)[2]) const
    {
        double2 v = rocrand_device::detail::mrg_normal_distribution_double2<state_type>(input[0],
                                                                                        input[1]);
        output[0] = mean + v.x * stddev;
        output[1] = mean + v.y * stddev;
    }
};

template<typename state_type>
struct mrg_engine_normal_distribution<__half, state_type>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 2;

    const __half2 mean;
    const __half2 stddev;

    __host__ __device__ mrg_engine_normal_distribution(__half mean, __half stddev) // cppcheck-suppress uninitMemberVar
        : mean(mean, mean), stddev(stddev, stddev)
    {}

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[1], __half (&output)[2]) const
    {
        __half2 v = rocrand_device::detail::mrg_normal_distribution_half2<state_type>(input[0]);
#if defined(ROCRAND_HALF_MATH_SUPPORTED)
        *reinterpret_cast<__half2*>(output) = __hfma2(v, stddev, mean);
#else
        output[0] = __float2half(__low2float(mean) + (__low2float(stddev) * __low2float(v)));
        output[1] = __float2half(__low2float(mean) + (__low2float(stddev) * __high2float(v)));
#endif
    }
};

// Sobol

template<class T>
struct sobol_normal_distribution;

template<>
struct sobol_normal_distribution<float>
{
    const float mean;
    const float stddev;

    __host__ __device__ sobol_normal_distribution(float mean, float stddev) : mean(mean), stddev(stddev) {}

    template<class DirectionVectorType>
    __forceinline__ __host__ __device__
    float
        operator()(const DirectionVectorType x) const
    {
        float v = rocrand_device::detail::normal_distribution(x);
        return mean + v * stddev;
    }
};

template<>
struct sobol_normal_distribution<double>
{
    const double mean;
    const double stddev;

    __host__ __device__ sobol_normal_distribution(double mean, double stddev) : mean(mean), stddev(stddev) {}

    template<class DirectionVectorType>
    __forceinline__ __host__ __device__
    double
        operator()(const DirectionVectorType x) const
    {
        double v = rocrand_device::detail::normal_distribution_double(x);
        return mean + v * stddev;
    }
};

template<>
struct sobol_normal_distribution<__half>
{
    const __half mean;
    const __half stddev;

    __host__ __device__ sobol_normal_distribution(__half mean, __half stddev) : mean(mean), stddev(stddev) {}

    template<class DirectionVectorType>
    __forceinline__ __host__ __device__
    __half
        operator()(const DirectionVectorType x) const
    {
        float v = rocrand_device::detail::normal_distribution(x);
#if defined(ROCRAND_HALF_MATH_SUPPORTED)
        return __hfma(__float2half(v), stddev, mean);
#else
        return __float2half(__half2float(mean) + v * __half2float(stddev));
#endif
    }
};

// Universal

template<class Output,
         class Input                = unsigned int,
         unsigned int MaxInputWidth = log_normal_distribution_max_input_width_default>
struct log_normal_distribution;

template<>
struct log_normal_distribution<float, unsigned int, 4>
{
    static constexpr unsigned int input_width  = 2;
    static constexpr unsigned int output_width = 2;

    const float mean;
    const float stddev;

    __host__ __device__ log_normal_distribution(float mean, float stddev) : mean(mean), stddev(stddev) {}

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[2], float (&output)[2]) const
    {
        float2 v  = rocrand_device::detail::normal_distribution2(input[0], input[1]);
        output[0] = expf(mean + v.x * stddev);
        output[1] = expf(mean + v.y * stddev);
    }
};

template<>
struct log_normal_distribution<double, unsigned int, 2>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 1;

    const double mean;
    const double stddev;

    __host__ __device__ log_normal_distribution(double mean, double stddev) : mean(mean), stddev(stddev) {}

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[1], double (&output)[1]) const
    {
        double v  = rocrand_device::detail::normal_distribution_double(input[0]);
        output[0] = exp(mean + v * stddev);
    }
};

template<>
struct log_normal_distribution<double, unsigned int, 4>
{
    static constexpr unsigned int input_width  = 4;
    static constexpr unsigned int output_width = 2;

    const double mean;
    const double stddev;

    __host__ __device__ log_normal_distribution(double mean, double stddev) : mean(mean), stddev(stddev) {}

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[4], double (&output)[2]) const
    {
        double2 v = rocrand_device::detail::normal_distribution_double2(
            make_uint4(input[0], input[1], input[2], input[3]));
        output[0] = exp(mean + v.x * stddev);
        output[1] = exp(mean + v.y * stddev);
    }
};

template<>
struct log_normal_distribution<__half, unsigned int, 4>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 2;

    const __half2 mean;
    const __half2 stddev;

    __host__ __device__ log_normal_distribution(__half mean, __half stddev) : mean(mean, mean), stddev(stddev, stddev)
    {}

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[1], __half (&output)[2]) const
    {
        __half2 v = rocrand_device::detail::normal_distribution_half2(input[0]);
#if defined(ROCRAND_HALF_MATH_SUPPORTED)
        *reinterpret_cast<__half2*>(output) = h2exp(__hfma2(v, stddev, mean));
#else
        output[0] = __float2half(expf(__low2float(mean) + (__low2float(stddev) * __low2float(v))));
        output[1] = __float2half(expf(__low2float(mean) + (__low2float(stddev) * __high2float(v))));
#endif
    }
};

// 64 bit Universal

template<>
struct log_normal_distribution<float, unsigned long long, 4>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 2;

    const float mean;
    const float stddev;

    __host__ __device__ log_normal_distribution(float mean, float stddev) : mean(mean), stddev(stddev) {}

    __forceinline__ __host__ __device__
    void operator()(const unsigned long long (&input)[1], float (&output)[2]) const
    {
        float2 v  = rocrand_device::detail::normal_distribution2(input[0]);
        output[0] = expf(mean + v.x * stddev);
        output[1] = expf(mean + v.y * stddev);
    }
};

template<>
struct log_normal_distribution<double, unsigned long long, 4>
{
    static constexpr unsigned int input_width  = 2;
    static constexpr unsigned int output_width = 2;

    const double mean;
    const double stddev;

    __host__ __device__ log_normal_distribution(double mean, double stddev) : mean(mean), stddev(stddev) {}

    __forceinline__ __host__ __device__
    void operator()(const unsigned long long (&input)[2], double (&output)[2]) const
    {
        double2 v = rocrand_device::detail::normal_distribution_double2(
            make_ulonglong2(input[0], input[1]));
        output[0] = exp(mean + v.x * stddev);
        output[1] = exp(mean + v.y * stddev);
    }
};

template<>
struct log_normal_distribution<__half, unsigned long long, 4>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 2;

    const __half2 mean;
    const __half2 stddev;

    __host__ __device__ log_normal_distribution(__half mean, __half stddev) : mean(mean, mean), stddev(stddev, stddev)
    {}

    __forceinline__ __host__ __device__
    void operator()(const unsigned long long (&input)[1], __half (&output)[2]) const
    {
        __half2 v = rocrand_device::detail::normal_distribution_half2(input[0]);
#if defined(ROCRAND_HALF_MATH_SUPPORTED)
        *reinterpret_cast<__half2*>(output) = h2exp(__hfma2(v, stddev, mean));
#else
        output[0] = __float2half(expf(__low2float(mean) + (__low2float(stddev) * __low2float(v))));
        output[1] = __float2half(expf(__low2float(mean) + (__low2float(stddev) * __high2float(v))));
#endif
    }
};

// Mrg32k3a and Mrg31k3p

template<class T, typename state_type>
struct mrg_engine_log_normal_distribution;

template<typename state_type>
struct mrg_engine_log_normal_distribution<float, state_type>
{
    static constexpr unsigned int input_width  = 2;
    static constexpr unsigned int output_width = 2;

    const float mean;
    const float stddev;

    __host__ __device__ mrg_engine_log_normal_distribution(float mean, float stddev) : mean(mean), stddev(stddev) {}

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[2], float (&output)[2]) const
    {
        float2 v = rocrand_device::detail::mrg_normal_distribution2<state_type>(input[0], input[1]);
        output[0] = expf(mean + v.x * stddev);
        output[1] = expf(mean + v.y * stddev);
    }
};

template<typename state_type>
struct mrg_engine_log_normal_distribution<double, state_type>
{
    static constexpr unsigned int input_width  = 2;
    static constexpr unsigned int output_width = 2;

    const double mean;
    const double stddev;

    __host__ __device__ mrg_engine_log_normal_distribution(double mean, double stddev) : mean(mean), stddev(stddev) {}

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[2], double (&output)[2]) const
    {
        double2 v = rocrand_device::detail::mrg_normal_distribution_double2<state_type>(input[0],
                                                                                        input[1]);
        output[0] = exp(mean + v.x * stddev);
        output[1] = exp(mean + v.y * stddev);
    }
};

template<typename state_type>
struct mrg_engine_log_normal_distribution<__half, state_type>
{
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 2;

    const __half2 mean;
    const __half2 stddev;

    __host__ __device__ mrg_engine_log_normal_distribution(__half mean,
                                       __half stddev) // cppcheck-suppress uninitMemberVar
        : mean(mean, mean), stddev(stddev, stddev)
    {}

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[1], __half (&output)[2]) const
    {
        __half2 v = rocrand_device::detail::mrg_normal_distribution_half2<state_type>(input[0]);
#if defined(ROCRAND_HALF_MATH_SUPPORTED)
        *reinterpret_cast<__half2*>(output) = h2exp(__hfma2(v, stddev, mean));
#else
        output[0] = __float2half(expf(__low2float(mean) + (__low2float(stddev) * __low2float(v))));
        output[1] = __float2half(expf(__low2float(mean) + (__low2float(stddev) * __high2float(v))));
#endif
    }
};

// Sobol

template<class T>
struct sobol_log_normal_distribution;

template<>
struct sobol_log_normal_distribution<float>
{
    const float mean;
    const float stddev;

    __host__ __device__ sobol_log_normal_distribution(float mean, float stddev) : mean(mean), stddev(stddev) {}

    template<class DirectionVectorType>
    __forceinline__ __host__ __device__
    float
        operator()(const DirectionVectorType x) const
    {
        float v = rocrand_device::detail::normal_distribution(x);
        return expf(mean + (stddev * v));
    }
};

template<>
struct sobol_log_normal_distribution<double>
{
    const double mean;
    const double stddev;

    __host__ __device__ sobol_log_normal_distribution(double mean, double stddev) : mean(mean), stddev(stddev) {}

    template<class DirectionVectorType>
    __forceinline__ __host__ __device__
    double
        operator()(const DirectionVectorType x) const
    {
        double v = rocrand_device::detail::normal_distribution_double(x);
        return exp(mean + (stddev * v));
    }
};

template<>
struct sobol_log_normal_distribution<__half>
{
    const __half mean;
    const __half stddev;

    __host__ __device__ sobol_log_normal_distribution(__half mean, __half stddev) : mean(mean), stddev(stddev) {}

    template<class DirectionVectorType>
    __forceinline__ __host__ __device__
    __half
        operator()(const DirectionVectorType x) const
    {
        float v = rocrand_device::detail::normal_distribution(x);
#if defined(ROCRAND_HALF_MATH_SUPPORTED)
        return hexp(__hfma(__float2half(v), stddev, mean));
#else
        return __float2half(expf(__half2float(mean) + (__half2float(stddev) * v)));
#endif
    }
};

enum discrete_method
{
    DISCRETE_METHOD_ALIAS     = 1,
    DISCRETE_METHOD_CDF       = 2,
    DISCRETE_METHOD_UNIVERSAL = DISCRETE_METHOD_ALIAS | DISCRETE_METHOD_CDF
};

/// \brief Encapsulates a `rocrand_discrete_distribution_st` and makes it possible
/// to sample the discrete distribution in the host generators.
template<discrete_method Method>
class discrete_distribution_base
{
public:
    static constexpr inline unsigned int input_width  = 1;
    static constexpr inline unsigned int output_width = 1;

    // rocrand_discrete_distribution_st is a struct
    __host__ __device__ explicit discrete_distribution_base(const rocrand_discrete_distribution_st& distribution)
        : m_distribution(distribution)
    {}

    template<class T>
    __forceinline__ __host__ __device__ unsigned int operator()(T x) const
    {
        if constexpr((Method & DISCRETE_METHOD_ALIAS) != 0)
        {
            return rocrand_device::detail::discrete_alias(x, m_distribution);
        }
        else
        {
            return rocrand_device::detail::discrete_cdf(x, m_distribution);
        }
    }

    template<class T>
    __forceinline__ __host__ __device__
    void operator()(const T (&input)[1], unsigned int output[1]) const
    {
        output[0] = (*this)(input[0]);
    }

private:
    rocrand_discrete_distribution_st m_distribution;
};

// Precise calculation of Poisson distribution using table methods:
//  * the alias method (for PRNGs only as it does not preserve quasi-randomness);
//  * the binary search in the CDF (cumulative distribution function) table (suitable for both
//    QRNGs and PRNGs but not preferred for PRNGs because the alias method is faster);

template<discrete_method Method = DISCRETE_METHOD_ALIAS>
class poisson_distribution : private discrete_distribution_base<Method>
{
public:
    static constexpr inline unsigned int input_width  = 1;
    static constexpr inline unsigned int output_width = 1;

    using base_t = discrete_distribution_base<Method>;

    __host__ __device__ poisson_distribution(const rocrand_discrete_distribution_st& distribution)
        : base_t(distribution)
    {}

    template<class T>
    __forceinline__ __host__ __device__
    unsigned int
        operator()(T x) const
    {
        return base_t::operator()(x);
    }

    template<class T>
    __forceinline__ __host__ __device__
    void operator()(const T (&input)[1], unsigned int (&output)[1]) const
    {
        output[0] = (*this)(input[0]);
    }
};

// Approximation of Poisson distribution with normal distribution when lambda is large

class poisson_distribution_huge
{
public:
    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 1;

    __host__ __device__ poisson_distribution_huge(const double lambda) : m_lambda(lambda), m_sqrt_lambda(sqrt(lambda))
    {}

    template<class T>
    __forceinline__ __host__ __device__
    unsigned int
        operator()(T x) const
    {
        const double normal_d = rocrand_device::detail::normal_distribution_double(x);
        return static_cast<unsigned int>(round(m_sqrt_lambda * normal_d + m_lambda));
    }

    template<class T>
    __forceinline__ __host__ __device__
    void operator()(const T (&input)[1], unsigned int (&output)[1]) const
    {
        output[0] = (*this)(input[0]);
    }

private:
    double m_lambda;
    double m_sqrt_lambda;
};

// Mrg32k3a and Mrg31k3p

template<typename StateType,
         typename DistributionType = poisson_distribution<DISCRETE_METHOD_ALIAS>>
struct mrg_engine_poisson_distribution
{
    using distribution_type = DistributionType;

    static constexpr unsigned int input_width  = 1;
    static constexpr unsigned int output_width = 1;

    distribution_type dis;

    __host__ __device__ explicit mrg_engine_poisson_distribution(distribution_type dis) : dis(dis) {}

    __forceinline__ __host__ __device__
    void operator()(const unsigned int (&input)[1], unsigned int (&output)[1]) const
    {
        // Alias method requires x in [0, 1), uint must be in [0, UINT_MAX],
        // but MRG-based engine's "raw" output is in [1, MRG_M1],
        // so probabilities are slightly different than expected,
        // some values can not be generated at all.
        // Hence the "raw" value is remapped to [0, UINT_MAX]:
        unsigned int input2[1];
        input2[0] = rocrand_device::detail::mrg_uniform_distribution_uint<StateType>(input[0]);
        dis(input2, output);
    }
};

} // namespace rocrand_impl::host

#endif // ZLOCM_RAND_DISTRIBUTIONS_HPP_
