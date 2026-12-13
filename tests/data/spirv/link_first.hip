// A kernel calling a function another SPIR-V module defines (link_second.hip): linked by hipLink.
#define __global__ __attribute__((global))
#define __device__ __attribute__((device))
extern "C" __device__ int linked_twice(int x);
extern "C" __global__ void linked_first(int* out) {
  int i = __builtin_amdgcn_workitem_id_x();
  out[i] = linked_twice(i);
}
