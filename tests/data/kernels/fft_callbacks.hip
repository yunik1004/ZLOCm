// Load and store callbacks of rocFFT and hipFFT, for zlocm-fft's tests (tests/integration/fft_callbacks.rs): each
// pointer variable d_<load|store>_<type> holds one. The caller info points at a float factor f (double for the
// double types). A load returns the element at the offset times f plus (offset mod 3) on its real part; a store
// writes the element times f plus (offset mod 2) on its real part.
#include <hip/hip_runtime.h>
#include <hip/hip_complex.h>

struct c16 {
  _Float16 x, y;
};

__device__ float load_r32(void* in, size_t off, void* info, void*) {
  return ((float*)in)[off] * *(float*)info + (float)(off % 3);
}
__device__ double load_r64(void* in, size_t off, void* info, void*) {
  return ((double*)in)[off] * *(double*)info + (double)(off % 3);
}
__device__ _Float16 load_r16(void* in, size_t off, void* info, void*) {
  return (_Float16)((float)((_Float16*)in)[off] * *(float*)info + (float)(off % 3));
}
__device__ hipFloatComplex load_c32(void* in, size_t off, void* info, void*) {
  hipFloatComplex v = ((hipFloatComplex*)in)[off];
  float f = *(float*)info;
  return make_hipFloatComplex(v.x * f + (float)(off % 3), v.y * f);
}
__device__ hipDoubleComplex load_c64(void* in, size_t off, void* info, void*) {
  hipDoubleComplex v = ((hipDoubleComplex*)in)[off];
  double f = *(double*)info;
  return make_hipDoubleComplex(v.x * f + (double)(off % 3), v.y * f);
}
__device__ c16 load_c16(void* in, size_t off, void* info, void*) {
  c16 v = ((c16*)in)[off];
  float f = *(float*)info;
  return c16{(_Float16)((float)v.x * f + (float)(off % 3)), (_Float16)((float)v.y * f)};
}

__device__ void store_r32(void* out, size_t off, float e, void* info, void*) {
  ((float*)out)[off] = e * *(float*)info + (float)(off % 2);
}
__device__ void store_r64(void* out, size_t off, double e, void* info, void*) {
  ((double*)out)[off] = e * *(double*)info + (double)(off % 2);
}
__device__ void store_r16(void* out, size_t off, _Float16 e, void* info, void*) {
  ((_Float16*)out)[off] = (_Float16)((float)e * *(float*)info + (float)(off % 2));
}
__device__ void store_c32(void* out, size_t off, hipFloatComplex e, void* info, void*) {
  float f = *(float*)info;
  ((hipFloatComplex*)out)[off] = make_hipFloatComplex(e.x * f + (float)(off % 2), e.y * f);
}
__device__ void store_c64(void* out, size_t off, hipDoubleComplex e, void* info, void*) {
  double f = *(double*)info;
  ((hipDoubleComplex*)out)[off] = make_hipDoubleComplex(e.x * f + (double)(off % 2), e.y * f);
}
__device__ void store_c16(void* out, size_t off, c16 e, void* info, void*) {
  float f = *(float*)info;
  ((c16*)out)[off] = c16{(_Float16)((float)e.x * f + (float)(off % 2)), (_Float16)((float)e.y * f)};
}

#define POINTERS(t)                                                   \
  __device__ decltype(&load_##t) d_load_##t = load_##t;               \
  __device__ decltype(&store_##t) d_store_##t = store_##t;

POINTERS(r16)
POINTERS(r32)
POINTERS(r64)
POINTERS(c16)
POINTERS(c32)
POINTERS(c64)
