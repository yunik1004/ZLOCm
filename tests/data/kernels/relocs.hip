// hipcc: -fvisibility=default
// Relocations to symbols (R_AMDGPU_ABS64): a table of pointers to a preemptible global, read by a kernel.
#include <hip/hip_runtime.h>
__attribute__((visibility("default"))) __device__ int values[4] = {1, 2, 3, 4};
__attribute__((visibility("default"))) __device__ int* table[2] = {&values[1], &values[3]};
extern "C" __global__ void read_table(int* out) {
    out[0] = *table[0];
    out[1] = *table[1];
}
