// HYB kernels (hyb.rs): conversions between CSR and HYB (an ELL part of column-major slots, -1 padding, and a COO
// part holding what exceeds the ELL width) and the HYB matrix check.
#include "common.cuh"

// Row by row: the first `width` entries into ELL slots (the rest of the slots padded with -1 and 0), the others into
// COO from the row's offset `coo_off[row]` (0-based).
#define CSR2HYB_P(T) \
    int64_t m, const T* val, const int32_t* ptr, const int32_t* ind, int64_t width, int32_t* ell_col, T* ell_val, \
        int32_t* coo_row, int32_t* coo_col, T* coo_val, const int32_t* coo_off, uint32_t base
template <class T> __device__ void csr2hyb(CSR2HYB_P(T)) {
    GRID_LOOP(row, m) {
        int64_t begin = ptr[row] - base, end = ptr[row + 1] - base, p = 0;
        int64_t c = coo_off ? coo_off[row] : 0;
        for (int64_t j = begin; j < end; j++) {
            if (p < width) {
                int64_t idx = p++ * m + row;
                ell_col[idx] = ind[j];
                ell_val[idx] = val[j];
            } else {
                coo_row[c] = (int32_t)(row + base);
                coo_col[c] = ind[j];
                coo_val[c] = val[j];
                c++;
            }
        }
        for (; p < width; p++) {
            ell_col[p * m + row] = -1;
            ell_val[p * m + row] = zero<T>();
        }
    }
}
INST_T(csr2hyb, CSR2HYB_P, (m, val, ptr, ind, width, ell_col, ell_val, coo_row, coo_col, coo_val, coo_off, base))

// coo_ptr[r] for r in 0..=m: the first COO entry of row r or a later row (the COO rows sorted), 0-based.
extern "C" __global__ void hyb_coo_ptr(int64_t m, int64_t nnz, const int32_t* coo_row, int32_t* coo_ptr,
                                       uint32_t base) {
    GRID_LOOP(r, m + 1) {
        int64_t lo = 0, hi = nnz;
        while (lo < hi) {
            int64_t mid = (lo + hi) / 2;
            if ((int64_t)coo_row[mid] - base < r)
                lo = mid + 1;
            else
                hi = mid;
        }
        coo_ptr[r] = (int32_t)lo;
    }
}

// csr_ptr[row + 1] = the row's ELL entries (slots up to the first column out of range) plus its COO entries,
// csr_ptr[0] = base: an inclusive scan then makes the row offsets.
extern "C" __global__ void hyb_row_nnz(int64_t m, int64_t n, int64_t width, const int32_t* ell_col,
                                       const int32_t* coo_ptr, int32_t* csr_ptr, uint32_t base) {
    GRID_LOOP(row, m) {
        int32_t k = coo_ptr ? coo_ptr[row + 1] - coo_ptr[row] : 0;
        for (int64_t p = 0; p < width; p++) {
            int64_t col = (int64_t)ell_col[p * m + row] - base;
            if (col < 0 || col >= n) break;
            k++;
        }
        csr_ptr[row + 1] = k;
        if (row == 0) csr_ptr[0] = (int32_t)base;
    }
}

// Each CSR row: its ELL entries, then its COO entries (from `coo_ptr[row]`, 0-based).
#define HYB2CSR_P(T) \
    int64_t m, int64_t n, int64_t width, const int32_t* ell_col, const T* ell_val, const int32_t* coo_ptr, \
        const int32_t* coo_col, const T* coo_val, const int32_t* csr_ptr, int32_t* csr_col, T* csr_val, uint32_t base
template <class T> __device__ void hyb2csr(HYB2CSR_P(T)) {
    GRID_LOOP(row, m) {
        int64_t k = csr_ptr[row] - base;
        for (int64_t p = 0; p < width; p++) {
            int64_t idx = p * m + row;
            int64_t col = (int64_t)ell_col[idx] - base;
            if (col < 0 || col >= n) break;
            csr_col[k] = ell_col[idx];
            csr_val[k++] = ell_val[idx];
        }
        if (coo_ptr)
            for (int64_t j = coo_ptr[row]; j < coo_ptr[row + 1]; j++) {
                csr_col[k] = coo_col[j];
                csr_val[k++] = coo_val[j];
            }
    }
}
INST_T(hyb2csr, HYB2CSR_P, (m, n, width, ell_col, ell_val, coo_ptr, coo_col, coo_val, csr_ptr, csr_col, csr_val, base))

// rocsparse_data_status of a value: 1 infinite, 2 NaN, else 0.
template <class T> __device__ uint32_t value_status(T v) {
    if (isinf(real(v)) || isinf(imag(v))) return 1;
    if (isnan(real(v)) || isnan(imag(v))) return 2;
    return 0;
}

// The ELL part's check: indices in range (-1 ends a row), finite values, increasing columns when `sorted`.
#define CHECK_ELL_P(T) \
    int64_t m, int64_t n, int64_t width, const T* val, const int32_t* col_ind, uint32_t base, bool sorted, \
        uint32_t* status
template <class T> __device__ void check_ell(CHECK_ELL_P(T)) {
    GRID_LOOP(row, m) {
        for (int64_t j = 0; j < width; j++) {
            int64_t idx = j * m + row;
            if (col_ind[idx] == -1) break;
            int64_t col = (int64_t)col_ind[idx] - base;
            if (col < 0 || col >= n) {
                *status = 4;
                break;
            }
            uint32_t s = value_status(val[idx]);
            if (s) {
                *status = s;
                break;
            }
            if (sorted && j > 0 && (int64_t)col_ind[idx - m] - base >= col) {
                *status = 6;
                break;
            }
        }
    }
}
INST_T(check_ell, CHECK_ELL_P, (m, n, width, val, col_ind, base, sorted, status))

// The COO part's check: indices in range, finite values, the fill of a non-general matrix (`fill` 0 lower, 1 upper,
// 2 general), columns increasing within a row when `sorted`.
#define CHECK_COO_P(T) \
    int64_t m, int64_t n, int64_t nnz, const T* val, const int32_t* row_ind, const int32_t* col_ind, uint32_t base, \
        uint32_t fill, bool sorted, uint32_t* status
template <class T> __device__ void check_coo(CHECK_COO_P(T)) {
    GRID_LOOP(k, nnz) {
        int64_t row = (int64_t)row_ind[k] - base, col = (int64_t)col_ind[k] - base;
        if (row < 0 || row >= m || col < 0 || col >= n) {
            *status = 4;
            continue;
        }
        uint32_t s = value_status(val[k]);
        if (s) {
            *status = s;
            continue;
        }
        if ((fill == 0 && row < col) || (fill == 1 && row > col)) {
            *status = 7;
            continue;
        }
        if (sorted && k + 1 < nnz && (int64_t)row_ind[k + 1] - base == row) {
            int64_t next = (int64_t)col_ind[k + 1] - base;
            if (col > next && next >= 0 && next < n) *status = 6;
        }
    }
}
INST_T(check_coo, CHECK_COO_P, (m, n, nnz, val, row_ind, col_ind, base, fill, sorted, status))
