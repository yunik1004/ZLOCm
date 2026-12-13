// The device clocks: clock64() (s_memtime, which AMD's runtime reports at clockInstructionRate) against
// wall_clock64() (s_memrealtime, at hipDeviceAttributeWallClockRate). tests/integration/hip_hostcall.rs checks them.
#include <hip/hip_runtime.h>

extern "C" __global__ void clocks(unsigned long long* out, int spins) {
  unsigned long long c0 = clock64(), w0 = wall_clock64();
  unsigned long long x = 1;
  for (int i = 0; i < spins; ++i) x = x * 6364136223846793005ULL + 1442695040888963407ULL;
  unsigned long long c1 = clock64(), w1 = wall_clock64();
  if (threadIdx.x == 0) {
    out[0] = c1 - c0;
    out[1] = w1 - w0;
    out[2] = x;
  }
}
