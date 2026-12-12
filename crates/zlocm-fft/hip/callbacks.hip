// The kernels that run rocFFT's and hipFFT's load and store callbacks, device functions of the program's own code
// object: zlocm-hip translates each with that code object (its calls through the callback pointer go to the
// program's function). One thread per element in a grid-stride loop; the element's offset in the user's buffer is
// its index in the transform's lengths (fastest first, the batch last) times the side's strides, plus its offset.
// A load callback's value goes to the packed buffer at the element's index; a store callback gets the packed
// buffer's element times the scale. Built by build.sh into callbacks.co (gfx950 and gfx1250).
#include <hip/hip_runtime.h>
#include <hip/hip_complex.h>
#include <stdint.h>

struct Args {
  uint64_t callback;  // the device function
  uint64_t data;      // its caller info
  uint64_t shared;    // its shared memory (none: null)
  uint64_t buffer;    // the user's buffer
  uint64_t packed;    // the packed buffer
  uint64_t count;     // elements
  uint64_t length[4];
  int64_t stride[4];
  uint64_t offset;
  double scale;
};

struct c16 {
  _Float16 x, y;
};

__device__ inline float scaled(float v, double s) { return (float)(v * s); }
__device__ inline double scaled(double v, double s) { return v * s; }
__device__ inline _Float16 scaled(_Float16 v, double s) { return (_Float16)((double)v * s); }
__device__ inline hipFloatComplex scaled(hipFloatComplex v, double s) {
  return make_hipFloatComplex((float)(v.x * s), (float)(v.y * s));
}
__device__ inline hipDoubleComplex scaled(hipDoubleComplex v, double s) {
  return make_hipDoubleComplex(v.x * s, v.y * s);
}
__device__ inline c16 scaled(c16 v, double s) { return c16{(_Float16)((double)v.x * s), (_Float16)((double)v.y * s)}; }

__device__ inline uint64_t offset_of(const Args& a, uint64_t i) {
  uint64_t off = a.offset;
  for (int k = 0; k < 4; k++) {
    off += (i % a.length[k]) * a.stride[k];
    i /= a.length[k];
  }
  return off;
}

template <class T>
__device__ void load(const Args& a) {
  typedef T (*Load)(void*, size_t, void*, void*);
  Load cb = (Load)a.callback;
  uint64_t step = (uint64_t)gridDim.x * blockDim.x;
  for (uint64_t i = (uint64_t)blockIdx.x * blockDim.x + threadIdx.x; i < a.count; i += step)
    ((T*)a.packed)[i] = cb((void*)a.buffer, offset_of(a, i), (void*)a.data, (void*)a.shared);
}

template <class T>
__device__ void store(const Args& a) {
  typedef void (*Store)(void*, size_t, T, void*, void*);
  Store cb = (Store)a.callback;
  uint64_t step = (uint64_t)gridDim.x * blockDim.x;
  for (uint64_t i = (uint64_t)blockIdx.x * blockDim.x + threadIdx.x; i < a.count; i += step)
    cb((void*)a.buffer, offset_of(a, i), scaled(((T*)a.packed)[i], a.scale), (void*)a.data, (void*)a.shared);
}

#define BOTH(name, T)                                                   \
  extern "C" __global__ void zlocm_load_##name(Args a) { load<T>(a); } \
  extern "C" __global__ void zlocm_store_##name(Args a) { store<T>(a); }

BOTH(r16, _Float16)
BOTH(r32, float)
BOTH(r64, double)
BOTH(c16, c16)
BOTH(c32, hipFloatComplex)
BOTH(c64, hipDoubleComplex)
