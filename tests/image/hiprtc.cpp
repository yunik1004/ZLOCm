// hipRTC (zlocm's libhiprtc.so.7 over the image's comgr): a kernel template compiled from source with an included
// header for the current device's architecture (no architecture option), its name expressions lowered, the code
// object loaded with hipModuleLoadData and run against the CPU; a compile error's log; two programs compiled with
// -fgpu-rdc to bitcode and linked by hiprtcLink*, run; the cases AMD's hipRTC refuses; and libamdhip64's
// precompiled HIP headers (__hipGetPCH), which a compile with clang's -include-pch takes. Built with the image's clang
// by the image tests hiprtc_gfx950 and hiprtc_gfx1250.
#include <hip/hip_runtime.h>
#include <hip/hiprtc.h>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>

#define CHECK(x)                                                                                    \
  do {                                                                                              \
    hipError_t e = (x);                                                                             \
    if (e != hipSuccess) {                                                                          \
      std::fprintf(stderr, "%s:%d: %s: %s\n", __FILE__, __LINE__, #x, hipGetErrorName(e));          \
      std::exit(1);                                                                                 \
    }                                                                                               \
  } while (0)
#define RTC(x, want)                                                                                \
  do {                                                                                              \
    hiprtcResult r = (x);                                                                           \
    if (r != (want)) {                                                                              \
      std::fprintf(stderr, "%s:%d: %s: %s, not %s\n", __FILE__, __LINE__, #x,                     \
                   hiprtcGetErrorString(r), hiprtcGetErrorString(want));                            \
      std::exit(1);                                                                                 \
    }                                                                                               \
  } while (0)
#define EXPECT(c)                                                                                   \
  do {                                                                                              \
    if (!(c)) {                                                                                     \
      std::fprintf(stderr, "%s:%d: %s\n", __FILE__, __LINE__, #c);                                  \
      std::exit(1);                                                                                 \
    }                                                                                               \
  } while (0)

static std::string log_of(hiprtcProgram p) {
  size_t n;
  RTC(hiprtcGetProgramLogSize(p, &n), HIPRTC_SUCCESS);
  std::string s(n, '\0');
  if (n) RTC(hiprtcGetProgramLog(p, &s[0]), HIPRTC_SUCCESS);
  return s;
}

static const char* kSource = R"(
#include "params.h"
template <typename T>
__global__ void scale(T* a, int n) {
  int i = blockIdx.x * blockDim.x + threadIdx.x;
  if (i < n) a[i] = a[i] * T(FACTOR) + T(1);
}
extern "C" __global__ void square(int* a, int n) {
  int i = blockIdx.x * blockDim.x + threadIdx.x;
  if (i < n) a[i] = a[i] * a[i];
}
)";

// Runs `f` on n elements of `h` (copied in and out).
template <typename T>
static void run(hipFunction_t f, std::vector<T>& h) {
  T* d;
  int n = int(h.size());
  CHECK(hipMalloc(&d, n * sizeof(T)));
  CHECK(hipMemcpy(d, h.data(), n * sizeof(T), hipMemcpyHostToDevice));
  void* args[] = {&d, &n};
  CHECK(hipModuleLaunchKernel(f, (n + 127) / 128, 1, 1, 128, 1, 1, 0, nullptr, args, nullptr));
  CHECK(hipMemcpy(h.data(), d, n * sizeof(T), hipMemcpyDeviceToHost));
  CHECK(hipFree(d));
}

static std::vector<char> code_of(hiprtcProgram p) {
  size_t n;
  RTC(hiprtcGetCodeSize(p, &n), HIPRTC_SUCCESS);
  std::vector<char> code(n);
  RTC(hiprtcGetCode(p, code.data()), HIPRTC_SUCCESS);
  // An AMD GPU code object: ELF, EM_AMDGPU.
  EXPECT(n > 64 && std::memcmp(code.data(), "\x7f" "ELF", 4) == 0 && (unsigned char)code[18] == 224);
  return code;
}

static void compile_and_run() {
  const char* header = "#define FACTOR 3\n";
  const char* header_name = "params.h";
  hiprtcProgram p;
  RTC(hiprtcCreateProgram(&p, kSource, "scale.hip", 1, &header, &header_name), HIPRTC_SUCCESS);
  RTC(hiprtcAddNameExpression(p, "scale<float>"), HIPRTC_SUCCESS);
  RTC(hiprtcAddNameExpression(p, "&scale<double>"), HIPRTC_SUCCESS);
  const char* lowered;
  RTC(hiprtcGetLoweredName(p, "scale<float>", &lowered), HIPRTC_ERROR_NAME_EXPRESSION_NOT_VALID);
  const char* opts[] = {"-O2"};
  RTC(hiprtcCompileProgram(p, 1, opts), HIPRTC_SUCCESS);
  size_t bc;
  RTC(hiprtcGetBitcodeSize(p, &bc), HIPRTC_ERROR_INVALID_PROGRAM);
  std::vector<char> code = code_of(p);
  hipModule_t m;
  CHECK(hipModuleLoadData(&m, code.data()));

  RTC(hiprtcGetLoweredName(p, "scale<float>", &lowered), HIPRTC_SUCCESS);
  EXPECT(std::string(lowered) == "_Z5scaleIfEvPT_i");
  hipFunction_t f;
  CHECK(hipModuleGetFunction(&f, m, lowered));
  std::vector<float> a(1000);
  for (size_t i = 0; i < a.size(); i++) a[i] = 0.5f * float(i);
  std::vector<float> ref = a;
  for (auto& x : ref) x = x * 3.0f + 1.0f;
  run(f, a);
  EXPECT(a == ref);

  RTC(hiprtcGetLoweredName(p, "&scale<double>", &lowered), HIPRTC_SUCCESS);
  EXPECT(std::string(lowered) == "_Z5scaleIdEvPT_i");
  CHECK(hipModuleGetFunction(&f, m, lowered));
  std::vector<double> b(777);
  for (size_t i = 0; i < b.size(); i++) b[i] = 0.25 * double(i);
  std::vector<double> refd = b;
  for (auto& x : refd) x = x * 3.0 + 1.0;
  run(f, b);
  EXPECT(b == refd);

  CHECK(hipModuleGetFunction(&f, m, "square"));
  std::vector<int> c(300);
  for (size_t i = 0; i < c.size(); i++) c[i] = int(i) - 150;
  std::vector<int> refi = c;
  for (auto& x : refi) x = x * x;
  run(f, c);
  EXPECT(c == refi);
  CHECK(hipModuleUnload(m));
  RTC(hiprtcDestroyProgram(&p), HIPRTC_SUCCESS);
}

static void compile_error() {
  hiprtcProgram p;
  RTC(hiprtcCreateProgram(&p, "__global__ void k() { undeclared(); }", nullptr, 0, nullptr, nullptr),
      HIPRTC_SUCCESS);
  const char* opts[] = {"--gpu-architecture=gfx950"};
  RTC(hiprtcCompileProgram(p, 1, opts), HIPRTC_ERROR_COMPILATION);
  std::string log = log_of(p);
  EXPECT(log.find("undeclared") != std::string::npos && log.find("error") != std::string::npos);
  RTC(hiprtcDestroyProgram(&p), HIPRTC_SUCCESS);
}

static std::vector<char> bitcode(const char* src, const char* name) {
  hiprtcProgram p;
  RTC(hiprtcCreateProgram(&p, src, name, 0, nullptr, nullptr), HIPRTC_SUCCESS);
  const char* opts[] = {"-fgpu-rdc"};
  RTC(hiprtcCompileProgram(p, 1, opts), HIPRTC_SUCCESS);
  size_t n;
  RTC(hiprtcGetBitcodeSize(p, &n), HIPRTC_SUCCESS);
  std::vector<char> bc(n);
  RTC(hiprtcGetBitcode(p, bc.data()), HIPRTC_SUCCESS);
  EXPECT(n > 4 && std::memcmp(bc.data(), "BC\xc0\xde", 4) == 0);
  RTC(hiprtcDestroyProgram(&p), HIPRTC_SUCCESS);
  return bc;
}

static void rdc_link() {
  std::vector<char> kernel = bitcode(R"(
__device__ float affine(float x);
extern "C" __global__ void apply(float* a, int n) {
  int i = blockIdx.x * blockDim.x + threadIdx.x;
  if (i < n) a[i] = affine(a[i]);
})", "kernel.hip");
  std::vector<char> device = bitcode("__device__ float affine(float x) { return 2.0f * x - 5.0f; }\n", "device.hip");
  hiprtcLinkState link;
  RTC(hiprtcLinkCreate(0, nullptr, nullptr, &link), HIPRTC_SUCCESS);
  char byte = 0;
  RTC(hiprtcLinkAddData(link, HIPRTC_JIT_INPUT_PTX, &byte, 1, "x", 0, nullptr, nullptr), HIPRTC_ERROR_INVALID_INPUT);
  RTC(hiprtcLinkAddData(link, HIPRTC_JIT_INPUT_LLVM_BITCODE, kernel.data(), kernel.size(), "kernel.bc", 0, nullptr,
                        nullptr),
      HIPRTC_SUCCESS);
  FILE* f = std::fopen("/tmp/hiprtc_device.bc", "wb");
  std::fwrite(device.data(), 1, device.size(), f);
  std::fclose(f);
  RTC(hiprtcLinkAddFile(link, HIPRTC_JIT_INPUT_LLVM_BITCODE, "/tmp/hiprtc_device.bc", 0, nullptr, nullptr),
      HIPRTC_SUCCESS);
  void* code;
  size_t size;
  RTC(hiprtcLinkComplete(link, &code, &size), HIPRTC_SUCCESS);
  hipModule_t m;
  CHECK(hipModuleLoadData(&m, code));
  RTC(hiprtcLinkDestroy(link), HIPRTC_SUCCESS);
  RTC(hiprtcLinkDestroy(link), HIPRTC_ERROR_INVALID_INPUT);
  hipFunction_t fn;
  CHECK(hipModuleGetFunction(&fn, m, "apply"));
  std::vector<float> a(500);
  for (size_t i = 0; i < a.size(); i++) a[i] = float(i);
  std::vector<float> ref = a;
  for (auto& x : ref) x = 2.0f * x - 5.0f;
  run(fn, a);
  EXPECT(a == ref);
  CHECK(hipModuleUnload(m));
}

extern "C" void __hipGetPCH(const char** pch, unsigned int* size);

// __hipGetPCH: clang's precompiled headers ("CPCH"), the same each call, which clang compiles a kernel with.
static void precompiled_headers() {
  const char* pch;
  unsigned size;
  __hipGetPCH(&pch, &size);
  EXPECT(pch != nullptr && size > 1000000 && std::memcmp(pch, "CPCH", 4) == 0);
  const char* again;
  unsigned again_size;
  __hipGetPCH(&again, &again_size);
  EXPECT(again == pch && again_size == size);
  FILE* f = std::fopen("/tmp/hip_wave64.pch", "wb");
  std::fwrite(pch, 1, size, f);
  std::fclose(f);
  f = std::fopen("/tmp/pch_user.hip", "w");
  std::fputs("extern \"C\" __global__ void k(float* a) { a[threadIdx.x] = __half2float(__float2half(1.5f)); }\n", f);
  std::fclose(f);
  EXPECT(std::system("/opt/rocm/llvm/bin/clang -cc1 -O3 -triple amdgcn-amd-amdhsa -aux-triple x86_64-unknown-linux-gnu "
                     "-fcuda-is-device -std=c++17 -fgnuc-version=4.2.1 -include-pch /tmp/hip_wave64.pch "
                     "-x hip -emit-llvm-bc -o /tmp/pch_user.bc /tmp/pch_user.hip") == 0);
}

int main() {
  int major, minor;
  RTC(hiprtcVersion(&major, &minor), HIPRTC_SUCCESS);
  EXPECT(major == 9 && minor == 0);
  EXPECT(std::string(hiprtcGetErrorString(HIPRTC_ERROR_COMPILATION)) == "HIPRTC_ERROR_COMPILATION");
  compile_and_run();
  compile_error();
  rdc_link();
  precompiled_headers();
  std::printf("hiprtc: compile, name expressions, errors, bitcode links and precompiled headers ok\n");
  return 0;
}
