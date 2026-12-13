// The function link_first.hip calls, and a kernel of its own: linked by hipLink.
#define __global__ __attribute__((global))
#define __device__ __attribute__((device))
extern "C" __device__ int linked_twice(int x) { return 2 * x + 1; }
extern "C" __global__ void linked_second(int* out) {
  int i = __builtin_amdgcn_workitem_id_x();
  out[i] = 100 + i;
}
