// Format conversion kernels (conversion.rs): dense and sparse formats, ELL, permutations, and a scan.
#include "common.cuh"

// Inclusive prefix sum of a[0..n) in place, by one block of 1024 threads walking the array in chunks.
extern "C" __global__ void inclusive_scan_i32(int64_t n, int32_t* a) {
    __shared__ int32_t s[1024];
    __shared__ int32_t carry;
    if (threadIdx.x == 0) carry = 0;
    __syncthreads();
    for (int64_t start = 0; start < n; start += 1024) {
        int64_t i = start + threadIdx.x;
        int32_t v = i < n ? a[i] : 0;
        s[threadIdx.x] = v;
        __syncthreads();
        for (int off = 1; off < 1024; off <<= 1) {
            int32_t t = threadIdx.x >= off ? s[threadIdx.x - off] : 0;
            __syncthreads();
            s[threadIdx.x] += t;
            __syncthreads();
        }
        if (i < n) a[i] = s[threadIdx.x] + carry;
        __syncthreads();
        if (threadIdx.x == 1023) carry += s[1023];
        __syncthreads();
    }
}

// ptr[0] = base, ptr[i + 1] = counts[i]: offsets once scanned.
extern "C" __global__ void counts_to_ptr(int64_t m, const int32_t* counts, int32_t* ptr, int32_t base) {
    GRID_LOOP(i, m) {
        if (i == 0) ptr[0] = base;
        ptr[i + 1] = counts[i];
    }
}

// Sets a[0..n) to v.
extern "C" __global__ void fill_i32(int64_t n, int32_t* a, int32_t v) {
    GRID_LOOP(i, n) a[i] = v;
}

// Dense (column-major, ld) to CSR or CSC: one thread per row (by_row) or column writing its nonzeros.
#define D2X_P(T)                                                                                          \
    int64_t m, int64_t n, const T* A, int64_t ld, bool by_row, const int32_t* ptr, T* val, int32_t* ind, \
        int32_t* other, int32_t base
template <class T> __device__ void dense2csx(D2X_P(T)) {
    int64_t lines = by_row ? m : n, len = by_row ? n : m;
    GRID_LOOP(l, lines) {
        int64_t pos = ptr[l] - base;
        for (int64_t k = 0; k < len; ++k) {
            T v = by_row ? A[l + k * ld] : A[k + l * ld];
            if (v != zero<T>()) {
                val[pos] = v;
                ind[pos] = (int32_t)k + base;
                if (other) other[pos] = (int32_t)l + base;
                ++pos;
            }
        }
    }
}
INST_T(dense2csx, D2X_P, (m, n, A, ld, by_row, ptr, val, ind, other, base))

// Zeroes an m x n column-major matrix with leading dimension ld.
#define ZERO_P(T) int64_t m, int64_t n, T* A, int64_t ld
template <class T> __device__ void zero_dense(ZERO_P(T)) {
    GRID_LOOP(k, m * n) A[(k % m) + (k / m) * ld] = zero<T>();
}
INST_T(zero_dense, ZERO_P, (m, n, A, ld))

// CSR (by_row) or CSC to dense: one thread per row or column.
#define X2D_P(T) \
    int64_t lines, const T* val, const int32_t* ptr, const int32_t* ind, int32_t base, bool by_row, T* A, int64_t ld
template <class T> __device__ void csx2dense(X2D_P(T)) {
    GRID_LOOP(l, lines) {
        for (int32_t k = ptr[l] - base; k < ptr[l + 1] - base; ++k) {
            int64_t o = ind[k] - base;
            if (by_row) A[l + o * ld] = val[k];
            else A[o + l * ld] = val[k];
        }
    }
}
INST_T(csx2dense, X2D_P, (lines, val, ptr, ind, base, by_row, A, ld))

#define COO2D_P(T) int64_t nnz, const T* val, const int32_t* row, const int32_t* col, int32_t base, T* A, int64_t ld
template <class T> __device__ void coo2dense(COO2D_P(T)) {
    GRID_LOOP(k, nnz) A[(int64_t)(row[k] - base) + (int64_t)(col[k] - base) * ld] = val[k];
}
INST_T(coo2dense, COO2D_P, (nnz, val, row, col, base, A, ld))

// The longest row of a CSR matrix, into *width (zeroed before).
extern "C" __global__ void csr_max_row(int64_t m, const int32_t* ptr, int32_t* width) {
    GRID_LOOP(i, m) atomicMax(width, ptr[i + 1] - ptr[i]);
}

// CSR to ELL (column-major slots: entry p of row i at p * m + i), padded with column -1 and zero.
#define C2E_P(T)                                                                                     \
    int64_t m, const T* val, const int32_t* ptr, const int32_t* ind, int32_t csr_base, int64_t width, \
        T* ell_val, int32_t* ell_ind, int32_t ell_base
template <class T> __device__ void csr2ell(C2E_P(T)) {
    GRID_LOOP(i, m) {
        int64_t p = 0;
        for (int32_t k = ptr[i] - csr_base; k < ptr[i + 1] - csr_base && p < width; ++k, ++p) {
            ell_ind[p * m + i] = ind[k] - csr_base + ell_base;
            ell_val[p * m + i] = val[k];
        }
        for (; p < width; ++p) {
            ell_ind[p * m + i] = -1;
            ell_val[p * m + i] = zero<T>();
        }
    }
}
INST_T(csr2ell, C2E_P, (m, val, ptr, ind, csr_base, width, ell_val, ell_ind, ell_base))

// The entries of each ELL row before its first invalid column, into ptr[i + 1]; ptr[0] = csr_base.
extern "C" __global__ void ell_row_counts(int64_t m, int64_t n, int64_t width, const int32_t* ell_ind, int32_t ell_base,
                                          int32_t* ptr, int32_t csr_base) {
    GRID_LOOP(i, m) {
        if (i == 0) ptr[0] = csr_base;
        int32_t c = 0;
        for (int64_t p = 0; p < width; ++p) {
            int64_t col = ell_ind[p * m + i] - ell_base;
            if (col < 0 || col >= n) break;
            ++c;
        }
        ptr[i + 1] = c;
    }
}

#define E2C_P(T)                                                                                            \
    int64_t m, int64_t n, int64_t width, const T* ell_val, const int32_t* ell_ind, int32_t ell_base,        \
        const int32_t* ptr, T* val, int32_t* ind, int32_t csr_base
template <class T> __device__ void ell2csr(E2C_P(T)) {
    GRID_LOOP(i, m) {
        int64_t k = ptr[i] - csr_base;
        for (int64_t p = 0; p < width; ++p) {
            int64_t col = ell_ind[p * m + i] - ell_base;
            if (col < 0 || col >= n) break;
            ind[k] = (int32_t)col + csr_base;
            val[k] = ell_val[p * m + i];
            ++k;
        }
    }
}
INST_T(ell2csr, E2C_P, (m, n, width, ell_val, ell_ind, ell_base, ptr, val, ind, csr_base))

// q[p[i] - base] = i + base.
extern "C" __global__ void inverse_permutation(int64_t n, const int32_t* p, int32_t* q, int32_t base) {
    GRID_LOOP(i, n) q[p[i] - base] = (int32_t)i + base;
}

#define ID_P(I) int64_t n, I* p
template <class I> __device__ void identity(ID_P(I)) {
    GRID_LOOP(i, n) p[i] = (I)i;
}
INST_I(identity, ID_P, (n, p))

// out block k = in block map[k], each block of `block` values copied as it is.
#define PERM_P(T) int64_t nnzb, int64_t block, const int32_t* map, const T* in, T* out
template <class T> __device__ void permute_blocks(PERM_P(T)) {
    GRID_LOOP(i, nnzb * block) out[i] = in[(int64_t)map[i / block] * block + i % block];
}
INST_T(permute_blocks, PERM_P, (nnzb, block, map, in, out))
