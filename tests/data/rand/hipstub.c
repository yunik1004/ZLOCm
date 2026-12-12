/* Minimal HIP runtime stub, LD_PRELOADed under the real librocrand (ROCm 7.2.4)
 * so its host generators can run on a machine without an AMD GPU. Defines
 * exactly the HIP symbols librocrand imports; answers as one gfx950 device.
 * Set HIPSTUB_TRACE=1 to log every call to stderr. Built by gen.sh. */
#include <hip/hip_runtime_api.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int trace_on(void) { static int t = -1; if (t < 0) t = getenv("HIPSTUB_TRACE") != NULL; return t; }
#define TRACE(name) do { if (trace_on()) fprintf(stderr, "hipstub: %s\n", name); } while (0)

static void* fatbin_handle[1];

void** __hipRegisterFatBinary(const void* data) { (void)data; TRACE("__hipRegisterFatBinary"); return fatbin_handle; }
void __hipUnregisterFatBinary(void** modules) { (void)modules; TRACE("__hipUnregisterFatBinary"); }
void __hipRegisterFunction(void** modules, const void* hostFunction, char* deviceFunction,
                           const char* deviceName, unsigned int threadLimit, uint3* tid, uint3* bid,
                           dim3* blockDim, dim3* gridDim, int* wSize) {
  (void)modules; (void)hostFunction; (void)deviceFunction; (void)deviceName; (void)threadLimit;
  (void)tid; (void)bid; (void)blockDim; (void)gridDim; (void)wSize;
  TRACE("__hipRegisterFunction");
}
hipError_t __hipPushCallConfiguration(dim3 g, dim3 b, size_t s, hipStream_t st) {
  (void)g; (void)b; (void)s; (void)st; TRACE("__hipPushCallConfiguration"); return hipSuccess;
}
hipError_t __hipPopCallConfiguration(dim3* g, dim3* b, size_t* s, hipStream_t* st) {
  TRACE("__hipPopCallConfiguration");
  if (g) { g->x = g->y = g->z = 1; } if (b) { b->x = b->y = b->z = 1; }
  if (s) *s = 0; if (st) *st = 0;
  return hipSuccess;
}
hipError_t hipLaunchKernel(const void* f, dim3 g, dim3 b, void** args, size_t s, hipStream_t st) {
  (void)f; (void)g; (void)b; (void)args; (void)s; (void)st;
  fprintf(stderr, "hipstub: hipLaunchKernel called (no GPU)\n");
  return hipErrorNoDevice;
}
hipError_t hipDeviceSynchronize(void) { TRACE("hipDeviceSynchronize"); return hipSuccess; }
hipError_t hipGetLastError(void) { TRACE("hipGetLastError"); return hipSuccess; }
const char* hipGetErrorName(hipError_t e) { TRACE("hipGetErrorName"); return e == hipSuccess ? "hipSuccess" : "hipErrorStub"; }
hipError_t hipGetDevice(int* d) { TRACE("hipGetDevice"); if (d) *d = 0; return hipSuccess; }
int hipGetStreamDeviceId(hipStream_t s) { (void)s; TRACE("hipGetStreamDeviceId"); return 0; }
hipError_t hipStreamGetFlags(hipStream_t s, unsigned int* f) { (void)s; TRACE("hipStreamGetFlags"); if (f) *f = 0; return hipSuccess; }
hipError_t hipGetDevicePropertiesR0600(hipDeviceProp_tR0600* p, int d) {
  TRACE("hipGetDevicePropertiesR0600");
  if (!p || d != 0) return hipErrorInvalidDevice;
  memset(p, 0, sizeof(*p));
  strcpy(p->name, "AMD Instinct MI355X");
  strcpy(p->gcnArchName, "gfx950");
  p->totalGlobalMem = (size_t)288 << 30;
  p->sharedMemPerBlock = 64 * 1024;
  p->regsPerBlock = 65536;
  p->warpSize = 64;
  p->maxThreadsPerBlock = 1024;
  p->maxThreadsDim[0] = p->maxThreadsDim[1] = p->maxThreadsDim[2] = 1024;
  p->maxGridSize[0] = p->maxGridSize[1] = p->maxGridSize[2] = 0x7fffffff;
  p->clockRate = 2400000;
  p->major = 9; p->minor = 5;
  p->multiProcessorCount = 256;
  p->maxThreadsPerMultiProcessor = 2048;
  p->l2CacheSize = 4 << 20;
  p->memoryBusWidth = 8192;
  p->pciBusID = 1;
  p->managedMemory = 1;
  p->concurrentKernels = 1;
  return hipSuccess;
}
hipError_t hipMalloc(void** p, size_t n) { TRACE("hipMalloc"); *p = malloc(n ? n : 1); return *p ? hipSuccess : hipErrorOutOfMemory; }
hipError_t hipHostMalloc(void** p, size_t n, unsigned int f) { (void)f; TRACE("hipHostMalloc"); *p = malloc(n ? n : 1); return *p ? hipSuccess : hipErrorOutOfMemory; }
hipError_t hipFree(void* p) { TRACE("hipFree"); free(p); return hipSuccess; }
hipError_t hipHostFree(void* p) { TRACE("hipHostFree"); free(p); return hipSuccess; }
hipError_t hipMemcpy(void* d, const void* s, size_t n, hipMemcpyKind k) { (void)k; TRACE("hipMemcpy"); memmove(d, s, n); return hipSuccess; }
hipError_t hipMemcpyAsync(void* d, const void* s, size_t n, hipMemcpyKind k, hipStream_t st) {
  (void)k; (void)st; TRACE("hipMemcpyAsync"); memmove(d, s, n); return hipSuccess;
}
hipError_t hipLaunchHostFunc(hipStream_t st, hipHostFn_t fn, void* u) { (void)st; TRACE("hipLaunchHostFunc"); fn(u); return hipSuccess; }
