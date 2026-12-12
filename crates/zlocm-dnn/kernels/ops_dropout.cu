// MIOpen's dropout: XORWOW generator states (one per thread, MIOpen's `xorwowStates` layout), a mask of one byte per
// element in the reserve space (1: kept), kept elements scaled by 1 / (1 - dropout).
#include "common.cuh"

struct Xorwow {
    uint32_t x, y, z, w, v, d;
};

__device__ __forceinline__ uint32_t xorwow_next(Xorwow& s) {
    uint32_t t = s.x ^ (s.x >> 2);
    s.x = s.y;
    s.y = s.z;
    s.z = s.w;
    s.w = s.v;
    s.v = (s.v ^ (s.v << 4)) ^ (t ^ (t << 1));
    s.d += 362437;
    return s.v + s.d;
}

__device__ __forceinline__ float xorwow_uniform(Xorwow& s) {
    return (float)(xorwow_next(s) >> 8) * (1.0f / 16777216.0f);
}

__device__ __forceinline__ uint64_t splitmix(uint64_t& z) {
    uint64_t r = (z += 0x9E3779B97F4A7C15ull);
    r = (r ^ (r >> 30)) * 0xBF58476D1CE4E5B9ull;
    r = (r ^ (r >> 27)) * 0x94D049BB133111EBull;
    return r ^ (r >> 31);
}

extern "C" __global__ void dropout_init(Xorwow* states, unsigned long long seed, int64_t n) {
    GRID_LOOP(i, n) {
        uint64_t z = seed ^ ((uint64_t)i * 0xD1B54A32D192ED03ull);
        uint64_t a = splitmix(z), b = splitmix(z), c = splitmix(z);
        Xorwow s;
        s.x = (uint32_t)a | 1u;
        s.y = (uint32_t)(a >> 32);
        s.z = (uint32_t)b;
        s.w = (uint32_t)(b >> 32);
        s.v = (uint32_t)c;
        s.d = 6615241u + (uint32_t)(c >> 32);
        states[i] = s;
    }
}

// Thread t uses state t for elements t, t + threads, ...; `mode` 0 draws the mask (writing it when `mask` is set),
// 1 reads it. The states are written back when `evolve`.
template <class T>
__device__ void dropout_impl(Tensor x, const T* xp, Tensor y, T* yp, uint8_t* mask, Xorwow* states, int64_t threads,
                             float dropout, float scale, int use_mask, int evolve) {
    int64_t t = (int64_t)blockIdx.x * blockDim.x + threadIdx.x;
    if (t >= threads) return;
    Xorwow s = states ? states[t] : Xorwow{};
    int64_t n = y.numel();
    for (int64_t i = t; i < n; i += threads) {
        bool keep;
        if (use_mask) {
            keep = mask[i] != 0;
        } else {
            keep = xorwow_uniform(s) > dropout;
            if (mask) mask[i] = keep;
        }
        yp[y.offset(i)] = keep ? from_acc<T>(to_acc(xp[x.offset(i)]) * (typename Acc<T>::type)scale) : from_f<T>(0.f);
    }
    if (evolve && states && !use_mask) states[t] = s;
}
INSTANTIATE(dropout,
            (Tensor x, const T* xp, Tensor y, T* yp, uint8_t* mask, Xorwow* states, int64_t threads, float dropout,
             float scale, int use_mask, int evolve),
            (x, xp, y, yp, mask, states, threads, dropout, scale, use_mask, evolve))
