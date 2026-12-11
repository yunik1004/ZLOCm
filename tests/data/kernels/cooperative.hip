// Kernels for zlocm's cooperative launch tests: compiled for each supported architecture by tests/data/build.sh.
#include <hip/hip_runtime.h>
#include <hip/hip_cooperative_groups.h>

namespace cg = cooperative_groups;

// Each workgroup adds its number plus one to the counter; after the grid-wide barrier every work-item reads the
// total, n (n + 1) / 2 for n workgroups. Without the barrier some read a partial sum.
extern "C" __global__ void grid_total(int* counter, int* out) {
    cg::grid_group grid = cg::this_grid();
    if (threadIdx.x == 0) atomicAdd(counter, blockIdx.x + 1);
    grid.sync();
    out[blockIdx.x * blockDim.x + threadIdx.x] = atomicAdd(counter, 0);
}
