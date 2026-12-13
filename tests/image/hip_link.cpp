// hipLink*, as AMD's runtime of ROCm 7.2.4 has it: device code compiled to AMD's SPIR-V, bundled (hipcc's default
// output) or not, is linked by hipLinkComplete into a code object that hipModuleLoadData loads and runs; LLVM
// bitcode, CUDA's input types and CUDA's options are refused as AMD's refuses them. Built with the image's hipcc by
// the hip_link image tests (tests/integration/image.rs), which pass the bundled SPIR-V, the plain SPIR-V and a
// bitcode file.
#include <hip/hip_runtime.h>
#include <cstdio>
#include <cstdlib>
#include <fstream>
#include <iterator>
#include <vector>

#define CHECK(x)                                                                                    \
  do {                                                                                              \
    hipError_t e = (x);                                                                             \
    if (e != hipSuccess) {                                                                          \
      std::fprintf(stderr, "%s:%d: %s: %s\n", __FILE__, __LINE__, #x, hipGetErrorName(e));          \
      std::exit(1);                                                                                 \
    }                                                                                               \
  } while (0)
#define EXPECT(x, want)                                                                             \
  do {                                                                                              \
    hipError_t e = (x);                                                                             \
    if (e != (want)) {                                                                              \
      std::fprintf(stderr, "%s:%d: %s: %s, not %s\n", __FILE__, __LINE__, #x, hipGetErrorName(e),   \
                   hipGetErrorName(want));                                                          \
      std::exit(1);                                                                                 \
    }                                                                                               \
  } while (0)

static std::vector<char> slurp(const char* path) {
  std::ifstream f(path, std::ios::binary);
  return {std::istreambuf_iterator<char>(f), {}};
}

// Loads the linked code and runs `scale` (a[i] = 3 a[i] + 1) against the CPU.
static void run(void* code) {
  hipModule_t module;
  CHECK(hipModuleLoadData(&module, code));
  hipFunction_t f;
  CHECK(hipModuleGetFunction(&f, module, "scale"));
  const int n = 1000;
  float* d;
  CHECK(hipMalloc(&d, n * sizeof(float)));
  std::vector<float> h(n);
  for (int i = 0; i < n; i++) h[i] = float(i);
  CHECK(hipMemcpy(d, h.data(), n * sizeof(float), hipMemcpyHostToDevice));
  int count = n;
  void* args[] = {&d, &count};
  CHECK(hipModuleLaunchKernel(f, (n + 255) / 256, 1, 1, 256, 1, 1, 0, nullptr, args, nullptr));
  CHECK(hipMemcpy(h.data(), d, n * sizeof(float), hipMemcpyDeviceToHost));
  for (int i = 0; i < n; i++)
    if (h[i] != 3.0f * i + 1.0f) {
      std::fprintf(stderr, "element %d: %f\n", i, h[i]);
      std::exit(1);
    }
  CHECK(hipFree(d));
  CHECK(hipModuleUnload(module));
}

int main(int argc, char** argv) {
  if (argc != 4) return 2;
  std::vector<char> bundled = slurp(argv[1]);
  std::vector<char> bitcode = slurp(argv[3]);

  // What AMD's runtime refuses.
  hipLinkState_t link;
  hipJitOption cuda_only = hipJitOptionMaxRegisters;
  void* value = reinterpret_cast<void*>(32);
  EXPECT(hipLinkCreate(1, &cuda_only, &value, &link), hipErrorInvalidValue);
  CHECK(hipLinkCreate(0, nullptr, nullptr, &link));
  for (hipJitInputType t : {hipJitInputLLVMBitcode, hipJitInputLLVMBundledBitcode, hipJitInputPtx, hipJitInputCubin})
    EXPECT(hipLinkAddData(link, t, bitcode.data(), bitcode.size(), "x.bc", 0, nullptr, nullptr),
           hipErrorInvalidValue);
  EXPECT(hipLinkAddData(link, hipJitInputSpirv, nullptr, 0, "x", 0, nullptr, nullptr), hipErrorInvalidImage);
  CHECK(hipLinkDestroy(link));
  EXPECT(hipLinkDestroy(link), hipErrorInvalidValue);

  // Bundled SPIR-V with IR-to-ISA options, as data.
  const char* isa_options[] = {"-mllvm", "-amdgpu-early-inline-all=true"};
  hipJitOption options[] = {hipJitOptionIRtoISAOptExt, hipJitOptionIRtoISAOptCountExt};
  void* values[] = {isa_options, reinterpret_cast<void*>(2)};
  CHECK(hipLinkCreate(2, options, values, &link));
  CHECK(hipLinkAddData(link, hipJitInputSpirv, bundled.data(), bundled.size(), "scale.spv", 0, nullptr, nullptr));
  void* code;
  size_t size;
  CHECK(hipLinkComplete(link, &code, &size));
  run(code);
  CHECK(hipLinkDestroy(link));

  // Plain SPIR-V, from a file.
  CHECK(hipLinkCreate(0, nullptr, nullptr, &link));
  CHECK(hipLinkAddFile(link, hipJitInputSpirv, argv[2], 0, nullptr, nullptr));
  size_t plain_size;
  CHECK(hipLinkComplete(link, &code, &plain_size));
  run(code);
  CHECK(hipLinkDestroy(link));
  std::printf("hipLink: linked %zu and %zu bytes, kernels ok\n", size, plain_size);
  return 0;
}
