// rocBLAS 7.2.4's trsm and trtri kernels (library/src/blas3/rocblas_trsm_kernels.hpp, rocblas_trtri.hpp,
// trtri_trsm.hpp), ported to CUDA for src/trsm.rs, which runs rocBLAS's host algorithms over them: the small
// substitution kernels, the block substitution kernels, the diagonal-block inversions of trtri and of trsm's invA,
// trtri's fill of the other triangle, and the copies and zeroing trsm does. Their arithmetic is rocBLAS's
// expression for expression, in rocBLAS's complex type (rocblas-complex-types.h: plain products, Smith's quotients,
// real-complex operators of their own). What differs is CUDA's: shared memory is dynamic where rocBLAS's exceeds
// CUDA's static 48 KiB, the warp-synchronous steps of rocBLAS's 64-wide wavefronts synchronize the warp, and the
// barriers rocBLAS reaches from divergent code are reached by every thread (each thread's arithmetic unchanged).
// Each kernel is `extern "C"` with the suffix of its type: s, d, c, z.
#include <math.h>
#include <stdint.h>

#include <type_traits>

namespace zt {

// rocBLAS's rocblas_complex_num and its arithmetic, as rocblas-complex-types.h defines it.
template <typename T> struct cx {
    T x, y;
    cx() = default;
    __device__ constexpr cx(T r, T i) : x(r), y(i) {}
    template <typename U, std::enable_if_t<std::is_arithmetic<U>::value, int> = 0>
    __device__ cx(U r) : x(T(r)), y(0) {}

    __device__ static T fabs_(T v) { return v < 0 ? -v : v; }

    template <typename U, std::enable_if_t<std::is_arithmetic<U>::value, int> = 0> __device__ cx& operator+=(U r) {
        return (x += T(r)), *this;
    }
    template <typename U, std::enable_if_t<std::is_arithmetic<U>::value, int> = 0> __device__ cx& operator-=(U r) {
        return (x -= T(r)), *this;
    }
    template <typename U, std::enable_if_t<std::is_arithmetic<U>::value, int> = 0> __device__ cx& operator*=(U r) {
        return (x *= r), (y *= T(r)), *this;
    }
    template <typename U, std::enable_if_t<std::is_arithmetic<U>::value, int> = 0> __device__ cx& operator/=(U r) {
        return (x /= T(r)), (y /= T(r)), *this;
    }
    template <typename U, std::enable_if_t<std::is_arithmetic<U>::value, int> = 0>
    __device__ bool operator==(U r) const {
        return x == T(r) && y == 0;
    }
    template <typename U, std::enable_if_t<std::is_arithmetic<U>::value, int> = 0>
    __device__ bool operator!=(U r) const {
        return !(*this == r);
    }
    __device__ cx operator-() const { return {-x, -y}; }
    __device__ cx& operator*=(const cx& r) { return *this = {x * r.x - y * r.y, y * r.x + x * r.y}; }
    __device__ cx& operator+=(const cx& r) { return *this = {x + r.x, y + r.y}; }
    __device__ cx& operator-=(const cx& r) { return *this = {x - r.x, y - r.y}; }
    __device__ cx& operator/=(const cx& r) {
        // Robert L. Smith's Algorithm 116.
        if (fabs_(r.x) > fabs_(r.y)) {
            T ratio = r.y / r.x;
            T scale = 1 / (r.x + r.y * ratio);
            *this = {(x + y * ratio) * scale, (y - x * ratio) * scale};
        } else {
            T ratio = r.x / r.y;
            T scale = 1 / (r.x * ratio + r.y);
            *this = {(y + x * ratio) * scale, (y * ratio - x) * scale};
        }
        return *this;
    }
    __device__ cx operator+(const cx& r) const {
        cx l = *this;
        return l += r;
    }
    __device__ cx operator-(const cx& r) const {
        cx l = *this;
        return l -= r;
    }
    __device__ cx operator*(const cx& r) const {
        cx l = *this;
        return l *= r;
    }
    __device__ cx operator/(const cx& r) const {
        cx l = *this;
        return l /= r;
    }
    __device__ bool operator==(const cx& r) const { return x == r.x && y == r.y; }

    template <typename U, std::enable_if_t<std::is_arithmetic<U>::value, int> = 0>
    friend __device__ cx operator+(U l, const cx& r) {
        return {T(l) + r.x, r.y};
    }
    template <typename U, std::enable_if_t<std::is_arithmetic<U>::value, int> = 0>
    friend __device__ cx operator-(U l, const cx& r) {
        return {T(l) - r.x, -r.y};
    }
    template <typename U, std::enable_if_t<std::is_arithmetic<U>::value, int> = 0>
    friend __device__ cx operator*(U l, const cx& r) {
        return {T(l) * r.x, T(l) * r.y};
    }
    template <typename U, std::enable_if_t<std::is_arithmetic<U>::value, int> = 0>
    friend __device__ cx operator/(U l, const cx& r) {
        if (fabs_(r.x) > fabs_(r.y)) {
            T ratio = r.y / r.x;
            T scale = T(l) / (r.x + r.y * ratio);
            return {scale, -scale * ratio};
        }
        T ratio = r.x / r.y;
        T scale = T(l) / (r.x * ratio + r.y);
        return {ratio * scale, -scale};
    }
};

__device__ inline float conj(float v) { return v; }
__device__ inline double conj(double v) { return v; }
template <typename T> __device__ inline cx<T> conj(const cx<T>& v) { return {v.x, -v.y}; }

// An operand, as src/generic.rs's Op: batch b's element `off` + i is at `p` + b * `stride`, or of `p`'s pointer b
// (`array`, rocBLAS's arrays of pointers); `ld` is its leading dimension.
struct Op {
    const char* p;
    int64_t off, ld, stride;
    int32_t array, type;
};

// rocBLAS's load_ptr_batch: batch b's first element, `extra` elements on.
template <typename T> __device__ inline T* at(const Op& o, uint32_t b, int64_t extra = 0) {
    if (o.array) return reinterpret_cast<T* const*>(o.p)[b] + o.off + extra;
    return reinterpret_cast<T*>(const_cast<char*>(o.p)) + o.off + extra + int64_t(b) * o.stride;
}

extern __shared__ __align__(16) unsigned char smem[];

// ---- rocblas_copy_matrix_trsm, rocblas_set_matrix_trsm (DIM_X 128, DIM_Y 8) ----

template <typename T> __device__ void copy_matrix(int64_t rows, int64_t cols, Op a, Op b, int batch_count) {
    size_t tx = blockIdx.x * 128 + threadIdx.x;
    for (uint32_t batch = blockIdx.z; batch < uint32_t(batch_count); batch += gridDim.z) {
        const T* xa = at<T>(a, batch);
        T* xb = at<T>(b, batch);
        for (size_t ty = blockIdx.y * 8 + threadIdx.y; ty < cols && tx < rows; ty += 8 * gridDim.y)
            xb[tx + size_t(b.ld) * ty] = xa[tx + size_t(a.ld) * ty];
    }
}

template <typename T> __device__ void set_zero(int64_t rows, int64_t cols, Op a, int batch_count) {
    size_t tx = blockIdx.x * 128 + threadIdx.x;
    for (uint32_t batch = blockIdx.z; batch < uint32_t(batch_count); batch += gridDim.z) {
        T* xa = at<T>(a, batch);
        for (size_t ty = blockIdx.y * 8 + threadIdx.y; ty < cols && tx < rows; ty += 8 * gridDim.y)
            xa[tx + a.ld * ty] = T(0.0);
    }
}

// ---- trtri (rocblas_trtri.hpp) ----

// rocblas_custom_trtri_device: the inverse of the 2n x 2n diagonal block at A (n <= IB), into invA. The column
// solves of its two halves run in warp 0 (2n <= 32 threads), which rocBLAS leaves to the wavefront's lockstep: the
// warp synchronizes between a step's write and its reads.
template <int IB, typename T>
__device__ void custom_trtri_device(bool lower, bool unit, int n, const T* A, int64_t lda, T* invA, int64_t ldinvA) {
    if (n <= 0) return;
    int tx = threadIdx.x;

    T* diag1 = reinterpret_cast<T*>(smem);
    T* diag2 = diag1 + IB * IB;
    T* sA = diag2 + IB * IB;
    T* temp = sA + IB * IB;

    T* diagP = tx < n ? diag1 : (tx < 2 * n ? diag2 : sA);
    int index = tx < n ? tx : (tx < 2 * n ? tx - n : tx - 2 * n);
    int r = tx % n;
    int c = tx / n;

    if (tx < 2 * n) {
        int64_t Aoffset = tx < n ? 0 : n * int64_t(lda) + n;
        if (lower) {
            for (int i = 0; i < n; i++) diagP[index + i * n] = i <= index ? A[Aoffset + index + i * int64_t(lda)] : T(0.0f);
        } else {
            for (int i = n - 1; i >= 0; i--)
                diagP[(n - 1 - index) + (n - 1 - i) * n] = i >= index ? A[Aoffset + index + i * int64_t(lda)] : T(0.0f);
        }
    } else if (tx < n * 3) {
        if (lower) {
            for (int i = 0; i < n; i++) diagP[index + i * n] = A[n + index + i * int64_t(lda)];
        } else {
            for (int i = n - 1; i >= 0; i--) diagP[index + i * n] = A[n * int64_t(lda) + index + i * int64_t(lda)];
        }
    }
    __syncthreads();

    if (tx < 2 * n) {
        if (unit) {
            diagP[index + index * n] = 1.0;
        } else {
            if (diagP[index + index * n] == 0.0)
                diagP[index + index * n] = 1.0;
            else
                diagP[index + index * n] = 1.0 / diagP[index + index * n];
        }
    }
    __syncthreads();

    if (tx < 2 * n) {
        unsigned mask = 2 * n >= 32 ? 0xffffffffu : (1u << (2 * n)) - 1u;
        for (int col = 0; col < n; col++) {
            T reg = 0;
            if (index > col) reg += diagP[index + col * n] * diagP[col + col * n];
            for (int step = col + 1; step < n; step++) {
                if (index == step) diagP[index + col * n] = (0 - reg) * diagP[index + index * n];
                __syncwarp(mask);
                if (index > step) reg += diagP[index + step * n] * diagP[step + col * n];
                __syncwarp(mask);
            }
        }
    }
    __syncthreads();

    if (lower) {
        if (tx < n * n) {
            T sum(0);
            for (int k = c; k < IB; k++) sum += sA[r + k * IB] * diag1[k + c * IB];
            temp[r + c * IB] = sum;
        }
    } else {
        if (tx < n * n) {
            T sum(0);
            for (int k = 0; k < c + 1; k++) sum += sA[r + k * IB] * diag2[(IB - 1 - k) + (IB - 1 - c) * IB];
            temp[r + c * IB] = sum;
        }
    }
    __syncthreads();

    if (lower) {
        if (tx < n * n) {
            T sum(0);
            for (int k = 0; k < r + 1; k++) sum += -1.0f * diag2[r + k * n] * temp[k + c * n];
            invA[n + r + c * int64_t(ldinvA)] = sum;
        }
    } else {
        if (tx < n * n) {
            T sum(0);
            for (int k = r; k < IB; k++) sum += -1.0f * diag1[(n - 1 - r) + (n - 1 - k) * n] * temp[k + c * n];
            invA[n * int64_t(ldinvA) + r + c * int64_t(ldinvA)] = sum;
        }
    }

    if (tx < 2 * n) {
        int64_t AInvoffset = tx < n ? 0 : n * int64_t(ldinvA) + n;
        if (lower) {
            for (int i = 0; i <= index; i++) invA[AInvoffset + index + i * int64_t(ldinvA)] = diagP[index + i * n];
        } else {
            for (int i = n - 1; i >= index; i--)
                invA[AInvoffset + index + i * int64_t(ldinvA)] = diagP[(n - 1 - index) + (n - 1 - i) * n];
        }
    }
}

// rocblas_trtri_device: the inverse of the n x n triangle at A (n <= NB), into invA; NB threads.
template <int NB, typename T>
__device__ void trtri_device(bool lower, bool unit, int n, const T* A, int64_t lda, T* invA, int64_t ldinvA) {
    if (n <= 0) return;
    int tx = threadIdx.x;
    T* sA = reinterpret_cast<T*>(smem);

    if (tx < n) {
        if (lower) {
            for (int i = 0; i <= tx; i++) sA[tx + i * n] = A[tx + i * int64_t(lda)];
        } else {
            for (int i = n - 1; i >= tx; i--) sA[(n - 1 - tx) + (n - 1 - i) * n] = A[tx + i * int64_t(lda)];
        }
    }
    __syncthreads();

    if (tx < n) {
        if (unit)
            sA[tx + tx * n] = 1.0;
        else {
            if (sA[tx + tx * n] == 0.0)
                sA[tx + tx * n] = 1.0;
            else
                sA[tx + tx * n] = 1.0 / sA[tx + tx * n];
        }
    }
    __syncthreads();

    for (int col = 0; col < n; col++) {
        T reg = 0;
        if (tx > col) reg += sA[tx + col * n] * sA[col + col * n];
        __syncthreads();
        for (int step = col + 1; step < n; step++) {
            if (tx == step) sA[tx + col * n] = (0 - reg) * sA[tx + tx * n];
            __syncthreads();
            if (tx > step) reg += sA[tx + step * n] * sA[step + col * n];
            __syncthreads();
        }
        __syncthreads();
    }

    if (tx < n) {
        if (lower) {
            for (int i = 0; i <= tx; i++) invA[tx + i * int64_t(ldinvA)] = sA[tx + i * n];
        } else {
            for (int i = n - 1; i >= tx; i--) invA[tx + i * int64_t(ldinvA)] = sA[(n - 1 - tx) + (n - 1 - i) * n];
        }
    }
}

// rocblas_tritri_fill_upper, rocblas_tritri_fill_lower: element idx of the strict triangle of sub-matrix `offset`.
template <typename T>
__device__ void fill_upper(int64_t offset, size_t idx, int n, int64_t lda, int64_t sub_stride_A, T value, T* A) {
    size_t row = n - 2 - floor(sqrt(double(4 * size_t(n) * (n - 1) - 7 - 8 * idx)) / 2.0 - 0.5);
    size_t col = idx + row + 1 - size_t(n) * (n - 1) / 2 + (n - row) * (n - row - 1) / 2;
    int64_t final_offset = offset * sub_stride_A + (row * lda) + col;
    A[final_offset] = value;
}
template <typename T>
__device__ void fill_lower(int64_t offset, size_t idx, int64_t lda, int64_t sub_stride_A, T value, T* A) {
    size_t row = size_t((-1 + sqrt(double(8 * idx + 1))) / 2);
    size_t col = idx - row * (row + 1) / 2;
    int64_t final_offset = offset * sub_stride_A + ((row + 1) * lda) + col;
    A[final_offset] = value;
}

// rocblas_trtri_fill (DIM_X 128): zeroes the strict `upper` (else lower) triangle of each sub-matrix.
template <typename T>
__device__ void trtri_fill(bool upper, int n, int64_t num_zero_elem, int64_t lda, int64_t sub_stride_A, Op A,
                           int sub_batch_count, int batch_count) {
    size_t num_elements_total_to_zero = num_zero_elem * sub_batch_count;
    for (uint32_t batch = blockIdx.z; batch < uint32_t(batch_count); batch += gridDim.z) {
        size_t tx = size_t(blockIdx.x) * 128 + threadIdx.x;
        T* aptr = at<T>(A, batch);
        while (tx < num_elements_total_to_zero) {
            size_t offset = tx / num_zero_elem;
            size_t idx = tx % num_zero_elem;
            if (upper)
                fill_lower(offset, idx, lda, sub_stride_A, T(0), aptr);
            else
                fill_upper(offset, idx, n, lda, sub_stride_A, T(0), aptr);
            tx += size_t(blockDim.x) * gridDim.x;
        }
    }
}

// rocblas_trtri_small_kernel (NB threads) and rocblas_trtri_remainder_kernel (rocblas_trtri_device<2 NB>).
template <int NB, typename T>
__device__ void trtri_small(bool lower, bool unit, int n, Op A, int64_t sub_stride_A, Op invA, int64_t sub_stride_invA,
                            int batch_count) {
    for (uint32_t batch = blockIdx.z; batch < uint32_t(batch_count); batch += gridDim.z) {
        const T* a = at<T>(A, batch) + blockIdx.x * sub_stride_A;
        T* inv = at<T>(invA, batch) + blockIdx.x * sub_stride_invA;
        trtri_device<NB>(lower, unit, n, a, A.ld, inv, invA.ld);
    }
}

// rocblas_trtri_diagonal_kernel (IB IB threads): the 2 IB x 2 IB diagonal blocks.
template <int IB, typename T>
__device__ void trtri_diagonal(bool lower, bool unit, int n, Op A, int64_t sub_stride_A, Op invA,
                               int64_t sub_stride_invA, int batch_count) {
    for (uint32_t batch = blockIdx.z; batch < uint32_t(batch_count); batch += gridDim.z) {
        int tiles = n / IB / 2;
        const T* a = at<T>(A, batch) + (IB * 2 * int64_t(A.ld) + IB * 2) * (blockIdx.x % tiles) +
                     sub_stride_A * (blockIdx.x / tiles);
        T* inv = at<T>(invA, batch) + (IB * 2 * int64_t(invA.ld) + IB * 2) * (blockIdx.x % tiles) +
                 sub_stride_invA * (blockIdx.x / tiles);
        int rem = n - (blockIdx.x % tiles) * IB;
        custom_trtri_device<IB>(lower, unit, rem < IB ? rem : IB, a, A.ld, inv, invA.ld);
    }
}

// rocblas_trtri_trsm_kernel (NB 128, IB 16, IBD 8; IB IB threads): trsm's invA, the IB-pairs of the diagonal blocks.
template <typename T> __device__ void trtri_trsm(bool lower, bool unit, Op A, Op invA, int batch_count) {
    constexpr int NB = 128, IB = 16, IBD = 8;
    int64_t offA = (2 * blockIdx.x) * (IB * int64_t(A.ld) + IB);
    int64_t offinvA = ((2 * blockIdx.x) / IBD) * (NB * int64_t(NB)) + ((2 * blockIdx.x) % IBD) * (IB * int64_t(NB) + IB);
    for (uint32_t batch = blockIdx.z; batch < uint32_t(batch_count); batch += gridDim.z) {
        const T* a_i = at<T>(A, batch, offA);
        T* invA_i = at<T>(invA, batch, offinvA);
        custom_trtri_device<IB>(lower, unit, IB, a_i, A.ld, invA_i, NB);
    }
}

// ---- trsm's small kernels (rocblas_trsm_kernels.hpp) ----

// rocblas_trsm_small_right_device: X op(A) = alpha B, NB threads a block of NB rows of B, A in shared memory.
template <typename T, int NB>
__device__ void trsm_small_right(bool lower, int transA, bool unit, int m, int n, T alpha, Op Aa, Op Ba,
                                 int batch_count) {
    for (uint32_t batchid = blockIdx.z; batchid < uint32_t(batch_count); batchid += gridDim.z) {
        const T* A = at<T>(Aa, batchid);
        T* B = at<T>(Ba, batchid);
        const int64_t lda = Aa.ld, ldb = Ba.ld;

        bool LOWER = lower;
        bool CONJ = transA == 2;
        const int tx = threadIdx.x;
        const int bx = blockIdx.x;
        (void)LOWER;

        int maxColA = NB - 1 > n - 1 ? n - 1 : NB - 1;
        const int maxColB = (bx < int(gridDim.x) - 1) ? NB : m - bx * NB;

        B += size_t(bx) * NB;

        T* sA = reinterpret_cast<T*>(smem);
        T* sB = sA + NB * NB;
        T resB[4];

        if (tx <= maxColA) {
            for (int i = 0; i <= maxColA; i++)
                sA[i * NB + tx] = (CONJ) ? conj(A[i * size_t(lda) + tx]) : A[i * size_t(lda) + tx];
            if (unit) sA[tx * NB + tx] = T(1.0);
        }
        if (tx < maxColB) {
            for (int i = 0; i < n; i++) sB[i * NB + tx] = alpha * B[i * size_t(ldb) + tx];
        }
        __syncthreads();

        if (transA == 0 && !lower) {
            int i;
            for (i = 0; i + 3 <= maxColA; i += 4) {
                resB[0] = sB[(i + 0) * NB + tx];
                resB[1] = sB[(i + 1) * NB + tx];
                resB[2] = sB[(i + 2) * NB + tx];
                resB[3] = sB[(i + 3) * NB + tx];
                for (int j = 0; j < i; j++) {
                    T sB_reg = sB[j * NB + tx];
                    resB[0] -= sB_reg * sA[(i + 0) * NB + j];
                    resB[1] -= sB_reg * sA[(i + 1) * NB + j];
                    resB[2] -= sB_reg * sA[(i + 2) * NB + j];
                    resB[3] -= sB_reg * sA[(i + 3) * NB + j];
                }
                resB[0] /= sA[(i + 0) * NB + (i + 0)];
                sB[(i + 0) * NB + tx] = resB[0];
                resB[1] -= resB[0] * sA[(i + 1) * NB + (i + 0)];
                resB[1] /= sA[(i + 1) * NB + (i + 1)];
                sB[(i + 1) * NB + tx] = resB[1];
                resB[2] -= resB[0] * sA[(i + 2) * NB + (i + 0)];
                resB[2] -= resB[1] * sA[(i + 2) * NB + (i + 1)];
                resB[2] /= sA[(i + 2) * NB + (i + 2)];
                sB[(i + 2) * NB + tx] = resB[2];
                resB[3] -= resB[0] * sA[(i + 3) * NB + (i + 0)];
                resB[3] -= resB[1] * sA[(i + 3) * NB + (i + 1)];
                resB[3] -= resB[2] * sA[(i + 3) * NB + (i + 2)];
                resB[3] /= sA[(i + 3) * NB + (i + 3)];
                sB[(i + 3) * NB + tx] = resB[3];
            }
            for (; i <= maxColA; i++) {
                resB[0] = sB[i * NB + tx];
                for (int j = 0; j < i; j++) resB[0] -= sB[j * NB + tx] * sA[i * NB + j];
                sB[i * NB + tx] = resB[0] / sA[i * NB + i];
            }
        } else if (transA == 0 && lower) {
            int i;
            for (i = maxColA; i >= 3; i -= 4) {
                resB[0] = sB[(i - 0) * NB + tx];
                resB[1] = sB[(i - 1) * NB + tx];
                resB[2] = sB[(i - 2) * NB + tx];
                resB[3] = sB[(i - 3) * NB + tx];
                for (int j = maxColA; j > i; j--) {
                    T sB_reg = sB[j * NB + tx];
                    resB[0] -= sB_reg * sA[(i - 0) * NB + j];
                    resB[1] -= sB_reg * sA[(i - 1) * NB + j];
                    resB[2] -= sB_reg * sA[(i - 2) * NB + j];
                    resB[3] -= sB_reg * sA[(i - 3) * NB + j];
                }
                resB[0] /= sA[(i - 0) * NB + (i - 0)];
                sB[(i - 0) * NB + tx] = resB[0];
                resB[1] -= resB[0] * sA[(i - 1) * NB + (i - 0)];
                resB[1] /= sA[(i - 1) * NB + (i - 1)];
                sB[(i - 1) * NB + tx] = resB[1];
                resB[2] -= resB[0] * sA[(i - 2) * NB + (i - 0)];
                resB[2] -= resB[1] * sA[(i - 2) * NB + (i - 1)];
                resB[2] /= sA[(i - 2) * NB + (i - 2)];
                sB[(i - 2) * NB + tx] = resB[2];
                resB[3] -= resB[0] * sA[(i - 3) * NB + (i - 0)];
                resB[3] -= resB[1] * sA[(i - 3) * NB + (i - 1)];
                resB[3] -= resB[2] * sA[(i - 3) * NB + (i - 2)];
                resB[3] /= sA[(i - 3) * NB + (i - 3)];
                sB[(i - 3) * NB + tx] = resB[3];
            }
            for (; i >= 0; i--) {
                resB[0] = sB[i * NB + tx];
                for (int j = maxColA; j > i; j--) resB[0] -= sB[j * NB + tx] * sA[i * NB + j];
                sB[i * NB + tx] = resB[0] / sA[i * NB + i];
            }
        } else if (!lower) {
            int i;
            for (i = maxColA; i >= 3; i -= 4) {
                resB[0] = sB[(i - 0) * NB + tx];
                resB[1] = sB[(i - 1) * NB + tx];
                resB[2] = sB[(i - 2) * NB + tx];
                resB[3] = sB[(i - 3) * NB + tx];
                for (int j = maxColA; j > i; j--) {
                    int col_off = j * NB;
                    T sB_reg = sB[col_off + tx];
                    resB[0] -= sB_reg * sA[col_off + (i - 0)];
                    resB[1] -= sB_reg * sA[col_off + (i - 1)];
                    resB[2] -= sB_reg * sA[col_off + (i - 2)];
                    resB[3] -= sB_reg * sA[col_off + (i - 3)];
                }
                resB[0] /= sA[(i - 0) * NB + (i - 0)];
                sB[(i - 0) * NB + tx] = resB[0];
                resB[1] -= resB[0] * sA[(i - 0) * NB + (i - 1)];
                resB[1] /= sA[(i - 1) * NB + (i - 1)];
                sB[(i - 1) * NB + tx] = resB[1];
                resB[2] -= resB[0] * sA[(i - 0) * NB + (i - 2)];
                resB[2] -= resB[1] * sA[(i - 1) * NB + (i - 2)];
                resB[2] /= sA[(i - 2) * NB + (i - 2)];
                sB[(i - 2) * NB + tx] = resB[2];
                resB[3] -= resB[0] * sA[(i - 0) * NB + (i - 3)];
                resB[3] -= resB[1] * sA[(i - 1) * NB + (i - 3)];
                resB[3] -= resB[2] * sA[(i - 2) * NB + (i - 3)];
                resB[3] /= sA[(i - 3) * NB + (i - 3)];
                sB[(i - 3) * NB + tx] = resB[3];
            }
            for (; i >= 0; i--) {
                resB[0] = sB[i * NB + tx];
                for (int j = maxColA; j > i; j--) resB[0] -= sB[j * NB + tx] * sA[j * NB + i];
                sB[i * NB + tx] = resB[0] / sA[i * NB + i];
            }
        } else {
            int i;
            for (i = 0; i + 3 <= maxColA; i += 4) {
                resB[0] = sB[(i + 0) * NB + tx];
                resB[1] = sB[(i + 1) * NB + tx];
                resB[2] = sB[(i + 2) * NB + tx];
                resB[3] = sB[(i + 3) * NB + tx];
                for (int j = 0; j < i; j++) {
                    int col_off = j * NB;
                    T sB_reg = sB[col_off + tx];
                    resB[0] -= sB_reg * sA[col_off + (i + 0)];
                    resB[1] -= sB_reg * sA[col_off + (i + 1)];
                    resB[2] -= sB_reg * sA[col_off + (i + 2)];
                    resB[3] -= sB_reg * sA[col_off + (i + 3)];
                }
                resB[0] /= sA[(i + 0) * NB + (i + 0)];
                sB[(i + 0) * NB + tx] = resB[0];
                resB[1] -= resB[0] * sA[(i + 0) * NB + (i + 1)];
                resB[1] /= sA[(i + 1) * NB + (i + 1)];
                sB[(i + 1) * NB + tx] = resB[1];
                resB[2] -= resB[0] * sA[(i + 0) * NB + (i + 2)];
                resB[2] -= resB[1] * sA[(i + 1) * NB + (i + 2)];
                resB[2] /= sA[(i + 2) * NB + (i + 2)];
                sB[(i + 2) * NB + tx] = resB[2];
                resB[3] -= resB[0] * sA[(i + 0) * NB + (i + 3)];
                resB[3] -= resB[1] * sA[(i + 1) * NB + (i + 3)];
                resB[3] -= resB[2] * sA[(i + 2) * NB + (i + 3)];
                resB[3] /= sA[(i + 3) * NB + (i + 3)];
                sB[(i + 3) * NB + tx] = resB[3];
            }
            for (; i <= maxColA; i++) {
                resB[0] = sB[i * NB + tx];
                for (int j = 0; j < i; j++) resB[0] -= sB[j * NB + tx] * sA[j * NB + i];
                sB[i * NB + tx] = resB[0] / sA[i * NB + i];
            }
        }

        if (tx < maxColB) {
            for (int i = 0; i < n; i++) B[i * size_t(ldb) + tx] = sB[i * NB + tx];
        }
    }
}

// rocblas_trsm_small_64_right_device: as trsm_small_right, A read from global memory (double complex, NB 64).
template <typename T, int NB>
__device__ void trsm_small64_right(bool lower, int transA, bool unit, int m, int n, T alpha, Op Aa, Op Ba,
                                   int batch_count) {
    for (uint32_t batchid = blockIdx.z; batchid < uint32_t(batch_count); batchid += gridDim.z) {
        const T* A = at<T>(Aa, batchid);
        T* B = at<T>(Ba, batchid);
        const int64_t lda = Aa.ld, ldb = Ba.ld;
        bool CONJ = transA == 2;
        const int tx = threadIdx.x;
        const int bx = blockIdx.x;

        int maxColA = NB - 1 > n - 1 ? n - 1 : NB - 1;
        const int maxColB = (bx < int(gridDim.x) - 1) ? NB : m - bx * NB;
        B += bx * size_t(NB);
        T* sB = reinterpret_cast<T*>(smem);

        if (tx < maxColB) {
            for (int i = 0; i < n; i++) sB[i * NB + tx] = alpha * B[i * size_t(ldb) + tx];
        }
        __syncthreads();
        if (transA == 0 && !lower) {
            for (int i = 0; i <= maxColA; i++) {
                T temp_reg_B = sB[i * NB + tx];
                for (int j = 0; j < i; j++) {
                    T valA = A[i * size_t(lda) + j];
                    temp_reg_B -= sB[j * NB + tx] * valA;
                }
                sB[i * NB + tx] = temp_reg_B;
                if (!unit) sB[i * NB + tx] /= A[i * size_t(lda) + i];
            }
        } else if (transA == 0 && lower) {
            for (int i = maxColA; i >= 0; i--) {
                T temp_reg_B = sB[i * NB + tx];
                for (int j = maxColA; j > i; j--) {
                    T valA = A[i * size_t(lda) + j];
                    temp_reg_B -= sB[j * NB + tx] * valA;
                }
                sB[i * NB + tx] = temp_reg_B;
                if (!unit) sB[i * NB + tx] /= A[i * size_t(lda) + i];
            }
        } else if (!lower) {
            for (int i = maxColA; i >= 0; i--) {
                T temp_reg_B = sB[i * NB + tx];
                for (int j = maxColA; j > i; j--) {
                    T valA = CONJ ? conj(A[j * size_t(lda) + i]) : A[j * size_t(lda) + i];
                    temp_reg_B -= sB[j * NB + tx] * valA;
                }
                sB[i * NB + tx] = temp_reg_B;
                if (!unit) sB[i * NB + tx] /= CONJ ? conj(A[i * size_t(lda) + i]) : A[i * size_t(lda) + i];
            }
        } else {
            for (int i = 0; i <= maxColA; i++) {
                T temp_reg_B = sB[i * NB + tx];
                for (int j = 0; j < i; j++) {
                    T valA = CONJ ? conj(A[j * size_t(lda) + i]) : A[j * size_t(lda) + i];
                    temp_reg_B -= sB[j * NB + tx] * valA;
                }
                sB[i * NB + tx] = temp_reg_B;
                if (!unit) sB[i * NB + tx] /= CONJ ? conj(A[i * size_t(lda) + i]) : A[i * size_t(lda) + i];
            }
        }
        if (tx < maxColB) {
            for (int i = 0; i < n; i++) B[i * size_t(ldb) + tx] = sB[i * NB + tx];
        }
    }
}

// rocblas_trsm_small_left_device (SHARED_B false) and rocblas_trsm_small_left_device_sharedB (true): op(A) X =
// alpha B, a thread a column of B, A in shared memory with its diagonal inverted; with SHARED_B, B's block too.
template <int NB, int STEP_SIZE, bool SHARED_B, typename T>
__device__ void trsm_small_left(bool LOWER, int transA, bool unit, int m, int n, T alpha, Op Aa, Op Ba,
                                int batch_count) {
    bool CONJ = transA == 2;
    for (uint32_t batchid = blockIdx.z; batchid < uint32_t(batch_count); batchid += gridDim.z) {
        const T* A = at<T>(Aa, batchid);
        T* B = at<T>(Ba, batchid);
        const int64_t lda = Aa.ld, ldb = Ba.ld;

        const int tx = threadIdx.x;
        const int bx = blockIdx.x;

        int maxColA = NB - 1 > m - 1 ? m - 1 : NB - 1;
        const int maxColB = (bx < int(gridDim.x) - 1) ? NB : n - bx * NB;

        constexpr int num_step_sizes = 3;
        constexpr int step_size_1 = STEP_SIZE;
        constexpr int step_size_2 = STEP_SIZE < NB ? (4) : (NB - 4) > 0 ? (NB - 4) : 1;
        const int step_sizes[] = {step_size_1, step_size_2, 1};

        T* sA = reinterpret_cast<T*>(smem);
        T* sB = sA + NB * NB;
        T resB[step_size_1];

        if (SHARED_B)
            B += (bx * NB) * size_t(ldb);
        else
            B += (tx + bx * NB) * size_t(ldb);

        if (tx <= maxColA) {
            for (int i = 0; i <= maxColA; i++)
                sA[i * NB + tx] = (CONJ) ? conj(A[i * size_t(lda) + tx]) : A[i * size_t(lda) + tx];
            if (unit)
                sA[tx * NB + tx] = T(1.0);
            else
                sA[tx * NB + tx] = T(1.0) / sA[tx * NB + tx];
        }
        if (SHARED_B) {
            if (tx < maxColB)
                for (int i = 0; i <= maxColA; i++) sB[tx + NB * i] = alpha * B[i + tx * size_t(ldb)];
        }
        __syncthreads();

        // The element i of this thread's column: B's (alpha applied when read) or shared B's.
        auto load = [&](int i) -> T { return SHARED_B ? sB[tx + NB * i] : alpha * B[i]; };
        auto solved = [&](int i) -> T { return SHARED_B ? sB[tx + NB * i] : B[i]; };
        auto store = [&](int i, T v) {
            if (SHARED_B)
                sB[tx + NB * i] = v;
            else
                B[i] = v;
        };

        if (tx < maxColB) {
            if (LOWER && transA == 0) {
                int i = 0;
                for (int idx = 0; idx < num_step_sizes; idx++) {
                    const int step_size = step_sizes[idx];
                    for (; i + (step_size - 1) <= maxColA; i += step_size) {
                        for (int j = 0; j < step_size; j++) resB[j] = load(i + j);
                        for (int j1 = 0; j1 < i; j1++) {
                            int col_off = j1 * NB;
                            T sB_reg = solved(j1);
                            for (int j2 = 0; j2 < step_size; j2++) resB[j2] -= sB_reg * sA[col_off + i + j2];
                        }
                        for (int j1 = 0; j1 < step_size; j1++) {
                            for (int j2 = 0; j2 < j1; j2++) resB[j1] -= resB[j2] * sA[(i + j2) * NB + (i + j1)];
                            resB[j1] *= sA[(i + j1) * NB + (i + j1)];
                            store(i + j1, resB[j1]);
                        }
                    }
                    if (i > maxColA) break;
                }
            } else if (!LOWER && transA == 0) {
                int i = maxColA;
                for (int idx = 0; idx < num_step_sizes; idx++) {
                    const int step_size = step_sizes[idx];
                    for (; i >= (step_size - 1); i -= step_size) {
                        for (int j = 0; j < step_size; j++) resB[j] = load(i - j);
                        for (int j1 = maxColA; j1 > i; j1--) {
                            int col_off = j1;
                            T sB_reg = solved(j1);
                            for (int j2 = 0; j2 < step_size; j2++) resB[j2] -= sB_reg * sA[(col_off * NB + (i - j2))];
                        }
                        for (int j1 = 0; j1 < step_size; j1++) {
                            for (int j2 = 0; j2 < j1; j2++) resB[j1] -= resB[j2] * sA[(i - j1) + NB * (i - j2)];
                            resB[j1] *= sA[(i - j1) + NB * (i - j1)];
                            store(i - j1, resB[j1]);
                        }
                    }
                    if (i < 0) break;
                }
            } else if (LOWER) {
                int i = maxColA;
                for (int idx = 0; idx < num_step_sizes; idx++) {
                    const int step_size = step_sizes[idx];
                    for (; i >= (step_size - 1); i -= step_size) {
                        for (int j = 0; j < step_size; j++) resB[j] = load(i - j);
                        for (int j1 = maxColA; j1 > i; j1--) {
                            T sB_reg = solved(j1);
                            for (int j2 = 0; j2 < step_size; j2++) resB[j2] -= sB_reg * sA[(i - j2) * NB + j1];
                        }
                        for (int j1 = 0; j1 < step_size; j1++) {
                            for (int j2 = 0; j2 < j1; j2++) resB[j1] -= resB[j2] * sA[(i - j2) + NB * (i - j1)];
                            resB[j1] *= sA[(i - j1) + NB * (i - j1)];
                            store(i - j1, resB[j1]);
                        }
                    }
                    if (i < 0) break;
                }
            } else {
                int i = 0;
                for (int idx = 0; idx < num_step_sizes; idx++) {
                    const int step_size = step_sizes[idx];
                    for (; i + (step_size - 1) <= maxColA; i += step_size) {
                        for (int j = 0; j < step_size; j++) resB[j] = load(i + j);
                        for (int j1 = 0; j1 < i; j1++) {
                            T sB_reg = solved(j1);
                            for (int j2 = 0; j2 < step_size; j2++) resB[j2] -= sB_reg * sA[(i + j2) * NB + j1];
                        }
                        for (int j1 = 0; j1 < step_size; j1++) {
                            for (int j2 = 0; j2 < j1; j2++) resB[j1] -= resB[j2] * sA[(i + j1) * NB + (i + j2)];
                            resB[j1] *= sA[(i + j1) * NB + (i + j1)];
                            store(i + j1, resB[j1]);
                        }
                    }
                    if (i > maxColA) break;
                }
            }
        }

        if (SHARED_B) {
            __syncthreads();
            if (tx < maxColB) {
                for (int i = 0; i <= maxColA; i++) B[i + tx * size_t(ldb)] = sB[i * NB + tx];
            }
        }
    }
}

// rocblas_trsm_small_64_left_device: as trsm_small_left, A read from global memory (double complex, NB 64).
template <typename T, int NB>
__device__ void trsm_small64_left(bool LOWER, int transA, bool unit, int m, int n, T alpha, Op Aa, Op Ba,
                                  int batch_count) {
    for (uint32_t batchid = blockIdx.z; batchid < uint32_t(batch_count); batchid += gridDim.z) {
        const T* A = at<T>(Aa, batchid);
        T* B = at<T>(Ba, batchid);
        const int64_t lda = Aa.ld, ldb = Ba.ld;
        bool CONJ = transA == 2;
        const int tx = threadIdx.x;
        const int bx = blockIdx.x;

        int maxColA = NB - 1 > m - 1 ? m - 1 : NB - 1;
        const int maxColB = (bx < int(gridDim.x) - 1) ? NB : n - bx * NB;
        B += bx * NB * size_t(ldb);
        T* sB = reinterpret_cast<T*>(smem);
        if (tx <= maxColA) {
            for (int i = 0; i < maxColB; i++) sB[i * NB + tx] = alpha * B[i * size_t(ldb) + tx];
        }
        __syncthreads();

        if (LOWER && transA == 0) {
            for (int i = 0; i <= maxColA; i++) {
                for (int j = 0; j < i; j++) {
                    T valA = A[j * size_t(lda) + i];
                    sB[tx * NB + i] -= sB[tx * NB + j] * valA;
                }
                if (!unit) sB[tx * NB + i] /= A[i * size_t(lda) + i];
            }
        } else if (!LOWER && transA == 0) {
            for (int i = maxColA; i >= 0; i--) {
                T temp_reg_B = sB[tx * NB + i];
                for (int j = maxColA; j > i; j--) {
                    T valA = A[j * size_t(lda) + i];
                    temp_reg_B -= sB[tx * NB + j] * valA;
                }
                sB[tx * NB + i] = temp_reg_B;
                if (!unit) sB[tx * NB + i] /= A[i * size_t(lda) + i];
            }
        } else if (LOWER) {
            for (int i = maxColA; i >= 0; i--) {
                T temp_reg_B = sB[tx * NB + i];
                for (int j = maxColA; j > i; j--) {
                    T valA = (CONJ) ? conj(A[i * size_t(lda) + j]) : A[i * size_t(lda) + j];
                    temp_reg_B -= sB[tx * NB + j] * valA;
                }
                sB[tx * NB + i] = temp_reg_B;
                if (!unit) sB[tx * NB + i] /= (CONJ) ? conj(A[i * size_t(lda) + i]) : A[i * size_t(lda) + i];
            }
        } else {
            for (int i = 0; i <= maxColA; i++) {
                T temp_reg_B = sB[tx * NB + i];
                for (int j = 0; j < i; j++) {
                    T valA = (CONJ) ? conj(A[i * size_t(lda) + j]) : A[i * size_t(lda) + j];
                    temp_reg_B -= sB[tx * NB + j] * valA;
                }
                sB[tx * NB + i] = temp_reg_B;
                if (!unit) sB[tx * NB + i] /= (CONJ) ? conj(A[i * size_t(lda) + i]) : A[i * size_t(lda) + i];
            }
        }
        __syncthreads();
        if (tx < m) {
            for (int i = 0; i < maxColB; i++) B[i * size_t(ldb) + tx] = sB[i * NB + tx];
        }
    }
}

// ---- trsm's block substitution (rocblas_trsm_block_{forward,backward}_substitution) ----

// The solve of an m x m diagonal block against n vectors of B: blockDim.x rows, blockDim.y vectors a block. TRANSA
// and TRANSB are rocBLAS's template arguments (TRANSA the caller's UPPER). Every thread reaches the barriers; those
// outside B (rocBLAS's skipped ones) compute nothing.
template <typename T>
__device__ void block_substitution(bool forward, int transA, bool TRANSA, bool TRANSB, bool UNIT, int64_t m, int64_t n,
                                   T alpha, Op Aa, Op Ba, int batch_count, bool shared_mem_A) {
    const bool CONJ = transA == 2;
    for (uint32_t batchid = blockIdx.z; batchid < uint32_t(batch_count); batchid += gridDim.z) {
        const T* A = at<T>(Aa, batchid);
        T* B = at<T>(Ba, batchid);
        const int64_t lda = Aa.ld, ldb = Ba.ld;

        int64_t lda_norm, lda_trans, ldb_norm, ldb_trans;
        if (forward) {
            lda_norm = TRANSA ? 1 : lda;
            lda_trans = TRANSA ? lda : 1;
            ldb_norm = TRANSB ? 1 : ldb;
            ldb_trans = TRANSB ? ldb : 1;
        } else {
            lda_norm = TRANSA ? lda : 1;
            lda_trans = TRANSA ? 1 : lda;
            ldb_norm = TRANSB ? ldb : 1;
            ldb_trans = TRANSB ? 1 : ldb;
        }

        const int tx = threadIdx.x;
        const int ty = threadIdx.y;
        const int64_t offY = blockIdx.y * int64_t(blockDim.y) + threadIdx.y;

        T* sB = reinterpret_cast<T*>(smem);
        T* sA;
        const T* A_shared_or_global = A;

        if (shared_mem_A) {
            sA = reinterpret_cast<T*>(smem) + blockDim.y;
            for (int rowOff = 0; rowOff < m; rowOff += blockDim.y) {
                int aRow = tx;
                int aCol = ty + (rowOff);
                bool strict = forward ? aRow > aCol : aRow < aCol;
                if (aRow < m && aCol < m && strict)
                    sA[aCol * blockDim.x + aRow] = A[aCol * lda_norm + aRow * lda_trans];
                else if (aRow == aCol && aRow < m && !UNIT)
                    // rocBLAS's diagonal is not conjugated for a conjugate transpose; here it is.
                    sA[aCol * blockDim.x + aRow] = 1.0 / (CONJ ? conj(A[aCol * lda_norm + aRow * lda_trans])
                                                               : A[aCol * lda_norm + aRow * lda_trans]);
            }
            A_shared_or_global = sA;
            lda_norm = blockDim.x;
            lda_trans = 1;
        }
        __syncthreads();

        const bool active = offY < n && tx < m;
        T valB = T(0);
        if (active) valB = alpha * B[offY * size_t(ldb_norm) + tx * size_t(ldb_trans)];
        if (forward) {
            for (int64_t i = 0; i < m - 1; i++) {
                __syncthreads();
                if (active && tx == i) {
                    if (!UNIT) {
                        auto valA = (A_shared_or_global[tx * lda_norm + tx * lda_trans]);
                        if (CONJ && !shared_mem_A) valA = conj(valA);
                        if (!shared_mem_A) valA = 1.0 / valA;
                        valB *= valA;
                    }
                    sB[ty] = valB;
                }
                __syncthreads();
                if (active && tx > i)
                    valB -= (CONJ ? conj(A_shared_or_global[i * lda_norm + tx * lda_trans])
                                  : A_shared_or_global[i * lda_norm + tx * lda_trans]) *
                            sB[ty];
            }
            if (active && !UNIT && tx == m - 1) {
                auto valA = (A_shared_or_global[tx * lda_norm + tx * lda_trans]);
                if (CONJ && !shared_mem_A) valA = conj(valA);
                if (!shared_mem_A) valA = 1.0 / valA;
                valB *= valA;
            }
        } else {
            for (int64_t i = m - 1; i > 0; i--) {
                __syncthreads();
                if (active && tx == i) {
                    if (!UNIT) {
                        auto valA = (A_shared_or_global[tx * lda_norm + tx * lda_trans]);
                        if (CONJ && !shared_mem_A) valA = conj(valA);
                        if (!shared_mem_A) valA = 1.0 / valA;
                        valB *= valA;
                    }
                    sB[ty] = valB;
                }
                __syncthreads();
                if (active && tx < i)
                    valB -= (CONJ ? conj(A_shared_or_global[i * size_t(lda_norm) + tx * size_t(lda_trans)])
                                  : A_shared_or_global[i * size_t(lda_norm) + tx * size_t(lda_trans)]) *
                            sB[ty];
            }
            if (active && !UNIT && tx == 0) {
                auto valA = (A_shared_or_global[tx * lda_norm + tx * lda_trans]);
                if (CONJ && !shared_mem_A) valA = conj(valA);
                if (!shared_mem_A) valA = 1.0 / valA;
                valB *= valA;
            }
        }
        if (active) B[offY * size_t(ldb_norm) + tx * size_t(ldb_trans)] = valB;
        __syncthreads();
    }
}

} // namespace zt

// ---- the kernels, by type ----

// Pointers of every batch's sub-matrices: out[b subs + s] = batch b's element (s sub_stride) of `o` (elements of
// `es` bytes), for GEMMs over sub-matrices of arrays of pointers.
extern "C" __global__ void zl_trsm_pointers(zt::Op o, int64_t es, int64_t sub_stride, int64_t subs, int64_t batch,
                                            char** out) {
    int64_t total = subs * batch;
    for (int64_t i = blockIdx.x * int64_t(blockDim.x) + threadIdx.x; i < total; i += int64_t(blockDim.x) * gridDim.x) {
        int64_t b = i / subs, s = i % subs;
        char* base = o.array ? reinterpret_cast<char* const*>(o.p)[b] + o.off * es
                             : const_cast<char*>(o.p) + (o.off + b * o.stride) * es;
        out[i] = base + s * sub_stride * es;
    }
}

#define ZL_TYPED(S, T)                                                                                              \
    extern "C" __global__ void __launch_bounds__(1024)                                                              \
        zl_trsm_copy_##S(int64_t rows, int64_t cols, zt::Op a, zt::Op b, int batch) {                              \
        zt::copy_matrix<T>(rows, cols, a, b, batch);                                                                \
    }                                                                                                               \
    extern "C" __global__ void __launch_bounds__(1024) zl_trsm_zero_##S(int64_t rows, int64_t cols, zt::Op a,      \
                                                                         int batch) {                               \
        zt::set_zero<T>(rows, cols, a, batch);                                                                      \
    }                                                                                                               \
    extern "C" __global__ void __launch_bounds__(128) zl_trtri_fill_##S(int upper, int n, int64_t num_zero_elem,    \
                                                                        int64_t lda, int64_t sub_stride_A, zt::Op A, \
                                                                        int sub_batch_count, int batch_count) {     \
        zt::trtri_fill<T>(upper, n, num_zero_elem, lda, sub_stride_A, A, sub_batch_count, batch_count);            \
    }                                                                                                               \
    extern "C" __global__ void __launch_bounds__(16) zl_trtri_small_##S(int lower, int unit, int n, zt::Op A,       \
                                                                        int64_t sub_stride_A, zt::Op invA,          \
                                                                        int64_t sub_stride_invA, int batch_count) { \
        zt::trtri_small<16, T>(lower, unit, n, A, sub_stride_A, invA, sub_stride_invA, batch_count);               \
    }                                                                                                               \
    extern "C" __global__ void __launch_bounds__(32)                                                                \
        zl_trtri_remainder_##S(int lower, int unit, int n, zt::Op A, int64_t sub_stride_A, zt::Op invA,            \
                               int64_t sub_stride_invA, int batch_count) {                                          \
        zt::trtri_small<32, T>(lower, unit, n, A, sub_stride_A, invA, sub_stride_invA, batch_count);               \
    }                                                                                                               \
    extern "C" __global__ void __launch_bounds__(256)                                                               \
        zl_trtri_diagonal_##S(int lower, int unit, int n, zt::Op A, int64_t sub_stride_A, zt::Op invA,             \
                              int64_t sub_stride_invA, int batch_count) {                                           \
        zt::trtri_diagonal<16, T>(lower, unit, n, A, sub_stride_A, invA, sub_stride_invA, batch_count);            \
    }                                                                                                               \
    extern "C" __global__ void __launch_bounds__(256) zl_trtri_trsm_##S(int lower, int unit, zt::Op A, zt::Op invA, \
                                                                        int batch_count) {                          \
        zt::trtri_trsm<T>(lower, unit, A, invA, batch_count);                                                       \
    }                                                                                                               \
    extern "C" __global__ void __launch_bounds__(1024)                                                              \
        zl_trsm_substitution_##S(int forward, int transA, int TRANSA, int TRANSB, int UNIT, int64_t m, int64_t n,  \
                                 T alpha, zt::Op A, zt::Op B, int batch_count, int shared_mem_A) {                  \
        zt::block_substitution<T>(forward, transA, TRANSA, TRANSB, UNIT, m, n, alpha, A, B, batch_count,           \
                                  shared_mem_A);                                                                    \
    }

#define ZL_SMALL(S, T, NB, STEP)                                                                                    \
    extern "C" __global__ void __launch_bounds__(NB)                                                                \
        zl_trsm_small_left_##S##_##NB(int lower, int transA, int unit, int m, int n, T alpha, zt::Op A, zt::Op B,  \
                                      int batch) {                                                                  \
        zt::trsm_small_left<NB, STEP, false, T>(lower, transA, unit, m, n, alpha, A, B, batch);                    \
    }                                                                                                               \
    extern "C" __global__ void __launch_bounds__(NB)                                                                \
        zl_trsm_small_left_shared_##S##_##NB(int lower, int transA, int unit, int m, int n, T alpha, zt::Op A,     \
                                             zt::Op B, int batch) {                                                 \
        zt::trsm_small_left<NB, STEP, true, T>(lower, transA, unit, m, n, alpha, A, B, batch);                     \
    }                                                                                                               \
    extern "C" __global__ void __launch_bounds__(NB)                                                                \
        zl_trsm_small_right_##S##_##NB(int lower, int transA, int unit, int m, int n, T alpha, zt::Op A, zt::Op B, \
                                       int batch) {                                                                 \
        zt::trsm_small_right<T, NB>(lower, transA, unit, m, n, alpha, A, B, batch);                                \
    }

#define ZL_SMALLS(S, T)                                                                                             \
    ZL_SMALL(S, T, 4, 4)                                                                                            \
    ZL_SMALL(S, T, 8, 8)                                                                                            \
    ZL_SMALL(S, T, 12, 12)                                                                                          \
    ZL_SMALL(S, T, 16, 16)                                                                                          \
    ZL_SMALL(S, T, 20, 20)                                                                                          \
    ZL_SMALL(S, T, 24, 24)                                                                                          \
    ZL_SMALL(S, T, 28, 28)                                                                                          \
    ZL_SMALL(S, T, 32, 32)

ZL_TYPED(s, float)
ZL_TYPED(d, double)
ZL_TYPED(c, zt::cx<float>)
ZL_TYPED(z, zt::cx<double>)
ZL_SMALLS(s, float)
ZL_SMALLS(d, double)
ZL_SMALLS(c, zt::cx<float>)
ZL_SMALLS(z, zt::cx<double>)
ZL_SMALL(s, float, 64, 32)
ZL_SMALL(d, double, 64, 32)
ZL_SMALL(c, zt::cx<float>, 64, 32)

extern "C" __global__ void __launch_bounds__(64)
    zl_trsm_small64_left_z(int lower, int transA, int unit, int m, int n, zt::cx<double> alpha, zt::Op A, zt::Op B,
                           int batch) {
    zt::trsm_small64_left<zt::cx<double>, 64>(lower, transA, unit, m, n, alpha, A, B, batch);
}
extern "C" __global__ void __launch_bounds__(64)
    zl_trsm_small64_right_z(int lower, int transA, int unit, int m, int n, zt::cx<double> alpha, zt::Op A, zt::Op B,
                            int batch) {
    zt::trsm_small64_right<zt::cx<double>, 64>(lower, transA, unit, m, n, alpha, A, B, batch);
}
