#include <assert.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <hip/hip_runtime_api.h>

#define STATUS(call, want) do { \
    hipError_t actual = (call); \
    if (actual != (want)) { \
        fprintf(stderr, "%s returned %d, expected %d\n", #call, actual, (want)); \
        abort(); \
    } \
} while (0)
#define OK(call) STATUS(call, hipSuccess)

_Static_assert(hipLaunchAttributeExtDynDataPrefetch == 1024, "launch attribute ABI");
_Static_assert(hipDeviceAttributeMaxDynDataPrefetchRegions == 10022, "device attribute ABI");
_Static_assert(sizeof(hipExtDynDataPrefetchRegion) == 32, "region ABI");
_Static_assert(sizeof(hipExtDynDataPrefetchConfig) == 72, "config ABI");
_Static_assert(offsetof(hipExtDynDataPrefetchConfig, regions) == 8, "config header ABI");

enum { ROWS = 64, STRIDE = 128 };

struct Args {
    uint32_t *a, *b, *output;
    uint32_t stride;
};

static void allocate(struct Args *args, const uint32_t *a, const uint32_t *b, hipStream_t stream) {
    const size_t bytes = ROWS * STRIDE * sizeof(uint32_t);
    OK(hipMalloc((void **)&args->a, bytes));
    OK(hipMalloc((void **)&args->b, bytes));
    OK(hipMalloc((void **)&args->output, (ROWS + 1) * sizeof(*args->output)));
    OK(hipMemcpyAsync(args->a, a, bytes, hipMemcpyHostToDevice, stream));
    OK(hipMemcpyAsync(args->b, b, bytes, hipMemcpyHostToDevice, stream));
}

static void verify(hipStream_t stream, uint32_t *output) {
    uint32_t words[ROWS + 1];
    OK(hipStreamSynchronize(stream));
    OK(hipMemcpy(words, output, sizeof(words), hipMemcpyDeviceToHost));
    for (uint32_t i = 0; i < ROWS; ++i) assert(words[i] == 3 * i + 7);
    assert(words[ROWS] == (3u << 16));
}

int main(int argc, char **argv) {
    assert(argc == 2);
    OK(hipSetDevice(0));
    int max;
    OK(hipDeviceGetAttribute(&max, hipDeviceAttributeMaxDynDataPrefetchRegions, 0));
    assert(max == HIP_EXT_DYN_DATA_PREFETCH_MAX_REGIONS);

    hipModule_t module;
    hipFunction_t function;
    hipStream_t stream;
    OK(hipModuleLoad(&module, argv[1]));
    OK(hipModuleGetFunction(&function, module, "check_prefetch"));
    OK(hipStreamCreate(&stream));
    uint32_t local_a[ROWS * STRIDE] = {0}, local_b[ROWS * STRIDE] = {0};
    struct Args args = {.stride = STRIDE};
    for (unsigned int i = 0; i < ROWS; ++i) {
        local_a[i * STRIDE] = i;
        local_b[i * STRIDE] = 2 * i + 7;
    }
    allocate(&args, local_a, local_b, stream);

    void *params[] = {&args.a, &args.b, &args.output, &args.stride};
    size_t bytes = sizeof(args);
    void *packed[] = {HIP_LAUNCH_PARAM_BUFFER_POINTER, &args, HIP_LAUNCH_PARAM_BUFFER_SIZE, &bytes, HIP_LAUNCH_PARAM_END};
    hipExtDynDataPrefetchConfig prefetch = {
        .numRegions = 2,
        .temporal = hipExtDynDataPrefetchTemporalRegular,
        .regions = {{args.a, STRIDE * sizeof(uint32_t), 256, ROWS}, {args.b, STRIDE * sizeof(uint32_t), 512, ROWS}},
    };
    hipLaunchAttribute attr = {.id = hipLaunchAttributeExtDynDataPrefetch, .val.dynDataPrefetch = &prefetch};
    HIP_LAUNCH_CONFIG driver = { .gridDimX = 1, .gridDimY = 1, .gridDimZ = 1, .blockDimX = ROWS,
        .blockDimY = 1, .blockDimZ = 1, .hStream = stream, .attrs = &attr, .numAttrs = 1 };
    hipLaunchConfig_t direct = {.gridDim = {1, 1, 1}, .blockDim = {ROWS, 1, 1}, .stream = stream,
        .attrs = &attr, .numAttrs = 1};

    OK(hipDrvLaunchKernelEx(&driver, function, NULL, packed));
    verify(stream, args.output);
    STATUS(hipDrvLaunchKernelEx(&driver, function, params, packed), hipErrorInvalidValue);
    OK(hipMemsetAsync(args.output, 0, (ROWS + 1) * sizeof(*args.output), stream));
    prefetch.temporal = hipExtDynDataPrefetchTemporalHigh;
    prefetch.numRegions = 1;
    prefetch.regions[1].address = NULL;
    OK(hipLaunchKernelExC(&direct, function, params));
    verify(stream, args.output);

    attr.val.dynDataPrefetch = NULL;
    STATUS(hipLaunchKernelExC(&direct, function, params), hipErrorInvalidValue);
    attr.val.dynDataPrefetch = &prefetch;
    prefetch.temporal = (hipExtDynDataPrefetchTemporal)2;
    STATUS(hipDrvLaunchKernelEx(&driver, function, params, NULL), hipErrorInvalidValue);
    prefetch.temporal = hipExtDynDataPrefetchTemporalRegular;
    const hipExtDynDataPrefetchRegion invalid[] = {
        {NULL, 512, 256, ROWS}, {args.a + 1, 512, 256, ROWS},
        {args.a, 512, 128, ROWS}, {args.a, 256, 512, ROWS},
        {args.a, 512, 256, 0}, {args.a, 512, 256, 65537},
        {args.a, 512 * 1024 + 256, 512 * 1024 + 256, 1},
        {args.a, (size_t)1 << 32, 256, 1},
    };
    hipExtDynDataPrefetchRegion valid = prefetch.regions[0];
    for (size_t i = 0; i < sizeof(invalid) / sizeof(*invalid); ++i) {
        prefetch.regions[0] = invalid[i];
        STATUS(hipDrvLaunchKernelEx(&driver, function, params, NULL), hipErrorInvalidValue);
    }
    prefetch.regions[0] = valid;
    for (unsigned int count = 0; count <= 3; count += 3) {
        prefetch.numRegions = count;
        STATUS(hipLaunchKernelExC(&direct, function, params), hipErrorInvalidValue);
    }
    prefetch.numRegions = 1;

    hipGraph_t graph = NULL;
    OK(hipStreamBeginCapture(stream, hipStreamCaptureModeThreadLocal));
    STATUS(hipDrvLaunchKernelEx(&driver, function, params, NULL), hipErrorStreamCaptureUnsupported);
    STATUS(hipStreamEndCapture(stream, &graph), hipErrorStreamCaptureInvalidated);
    assert(graph == NULL);

    OK(hipMemsetAsync(args.output, 0, (ROWS + 1) * sizeof(*args.output), stream));
    OK(hipStreamBeginCapture(stream, hipStreamCaptureModeThreadLocal));
    OK(hipLaunchKernelExC(&direct, function, params));
    OK(hipStreamEndCapture(stream, &graph));
    size_t nodes = 0;
    OK(hipGraphGetNodes(graph, NULL, &nodes));
    assert(nodes == 1);
    hipGraphExec_t exec;
    OK(hipGraphInstantiateWithFlags(&exec, graph, 0));
    OK(hipGraphLaunch(exec, stream));
    verify(stream, args.output);
    OK(hipGraphExecDestroy(exec));
    OK(hipGraphDestroy(graph));
    OK(hipStreamDestroy(stream));

    uint32_t mask[8] = {0xf};
    OK(hipExtStreamCreateWithCUMask(&stream, 8, mask));
    driver.hStream = stream;
    OK(hipMemsetAsync(args.output, 0, (ROWS + 1) * sizeof(*args.output), stream));
    OK(hipDrvLaunchKernelEx(&driver, function, params, NULL));
    verify(stream, args.output);

    OK(hipDeviceReset());
    OK(hipStreamCreate(&stream));
    allocate(&args, local_a, local_b, stream);
    driver.hStream = stream;
    prefetch.regions[0].address = args.a;
    OK(hipDrvLaunchKernelEx(&driver, function, NULL, packed));
    verify(stream, args.output);
    OK(hipStreamDestroy(stream));
    OK(hipFree(args.a));
    OK(hipFree(args.b));
    OK(hipFree(args.output));
    OK(hipModuleUnload(module));
    puts("gfx1250 prefetch: regions, policies, packed arguments, capture, CU mask and device reset verified");
}
