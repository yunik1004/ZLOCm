// A kernel of zlocm-kernels' own test (tests/integration/kernels_cu.rs).
extern "C" __global__ void add(float *x, float a, unsigned long long n) {
    unsigned long long i = blockIdx.x * (unsigned long long)blockDim.x + threadIdx.x;
    if (i < n) x[i] += a;
}
