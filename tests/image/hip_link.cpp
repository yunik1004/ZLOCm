// hipLink*: device code compiled to LLVM bitcode in two pieces (a kernel calling a function of the other piece) is
// linked by hipLinkComplete into a code object that hipModuleLoadData loads and runs. Built with the image's hipcc
// by tools/test.sh, which passes the two bitcode files.
#include <hip/hip_runtime.h>
#include <cstdio>
#include <cstdlib>
#include <fstream>
#include <iterator>
#include <vector>

#define CHECK(x)                                                                \
  do {                                                                          \
    hipError_t e = (x);                                                         \
    if (e != hipSuccess) {                                                      \
      std::fprintf(stderr, "%s:%d: %s: %s\n", __FILE__, __LINE__, #x, hipGetErrorName(e)); \
      std::exit(1);                                                             \
    }                                                                           \
  } while (0)

static std::vector<char> slurp(const char* path) {
  std::ifstream f(path, std::ios::binary);
  return {std::istreambuf_iterator<char>(f), {}};
}

int main(int argc, char** argv) {
  if (argc != 3) return 2;
  std::vector<char> kernel = slurp(argv[1]);
  hipLinkState_t link;
  CHECK(hipLinkCreate(0, nullptr, nullptr, &link));
  CHECK(hipLinkAddData(link, hipJitInputLLVMBitcode, kernel.data(), kernel.size(), "kernel.bc", 0, nullptr, nullptr));
  CHECK(hipLinkAddFile(link, hipJitInputLLVMBitcode, argv[2], 0, nullptr, nullptr));
  void* code;
  size_t size;
  CHECK(hipLinkComplete(link, &code, &size));
  hipModule_t module;
  CHECK(hipModuleLoadData(&module, code));
  CHECK(hipLinkDestroy(link));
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
      return 1;
    }
  std::printf("hipLink: linked %zu bytes, kernel ok\n", size);
  return 0;
}
