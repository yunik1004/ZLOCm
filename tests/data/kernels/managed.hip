// __managed__ variables: device code reaches each through a pointer variable of its name, which the runtime points
// at managed memory (tests/integration/hip_managed.rs registers them as hipcc's host code does).
#include <hip/hip_runtime.h>

__managed__ int counter = 5;
__managed__ float table[4] = {1.0f, 2.0f, 3.0f, 4.0f};

extern "C" __global__ void bump(int v) {
    if (threadIdx.x == 0) counter += v;
    table[threadIdx.x % 4] *= 2.0f;
}
