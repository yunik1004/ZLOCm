// rocBLAS's internal C++ templates (rocblas_internal_*), which rocSOLVER and other ROCm libraries call: each with
// rocBLAS's name and signature (internal.hpp), so of its mangled name, and instantiated for exactly the types
// librocblas.so.5 of ROCm 7.2.4 exports (instances.inc). Their work is zlocm's (src/internal.rs, over
// kernels/blas.cu): operands go there as descriptors (Op: a base pointer or an array of pointers, an element offset,
// an increment or leading dimension, a batch stride), scalars as pointers the handle's pointer mode reads (ScIn).
// What rocBLAS computes on the host (rotg and rotmg in host pointer mode, the workspace sizes) is computed here as
// rocBLAS computes it.
#include <dlfcn.h>

#include <cstring>
#include <map>
#include <mutex>

#include "internal.hpp"
#include "rocblas_ostream.hpp"
#include "trsm_workspace.hpp"

namespace {

// An operand, as src/generic.rs's Op.
struct Op {
    const void* p;
    int64_t off, ld, stride;
    int32_t array, type;
};
// A scalar, as src/internal.rs's ScIn.
struct ScIn {
    const void* p;
    int64_t stride;
    int32_t type, host;
};
// How the GEMM kernel reads an operand, as src/generic.rs's Shape.
struct Shape {
    int32_t mode, upper, unit, pad;
};

} // namespace

extern "C" {
rocblas_status zlocm_rbi_herk_ex(rocblas_handle, rocblas_fill, rocblas_operation, int64_t n, int64_t k,
                                 const void* alpha, Op a, const void* beta, Op c, rocblas_datatype, int64_t batch);
rocblas_status zlocm_rbi_axpy(rocblas_handle, int32_t ex, int64_t n, ScIn alpha, Op x, Op y, int64_t batch);
rocblas_status zlocm_rbi_scal(rocblas_handle, int32_t ex, int64_t n, ScIn alpha, Op x, int64_t batch);
rocblas_status zlocm_rbi_copy(rocblas_handle, int64_t n, Op x, Op y, int32_t swap, int64_t batch);
rocblas_status zlocm_rbi_rot(rocblas_handle, int32_t ex, int64_t n, Op x, Op y, ScIn c, ScIn s, int64_t batch);
rocblas_status zlocm_rbi_rotm(rocblas_handle, int64_t n, Op x, Op y, Op param, const double* host, int64_t batch);
rocblas_status zlocm_rbi_rotg(rocblas_handle, Op a, Op b, Op c, Op s, int64_t batch);
rocblas_status zlocm_rbi_rotmg(rocblas_handle, Op d1, Op d2, Op x1, Op y1, Op param, int64_t batch);
rocblas_status zlocm_rbi_reduce(rocblas_handle, int32_t ex, int32_t what, int64_t n, Op x, Op y, int64_t batch,
                                void* result, int32_t rty, void* work);
rocblas_status zlocm_rbi_amax(rocblas_handle, int32_t min, int32_t wide, int64_t n, Op x, int64_t batch, void* result,
                              int32_t rty, void* work);
rocblas_status zlocm_rbi_gemv(rocblas_handle, int32_t ex, int32_t trans, int64_t m, int64_t n, ScIn alpha, Op a, Op x,
                              ScIn beta, Op y, int64_t batch);
rocblas_status zlocm_rbi_ger(rocblas_handle, int32_t ex, int32_t conj, int64_t m, int64_t n, ScIn alpha, Op x, Op y,
                             Op a, int64_t batch);
rocblas_status zlocm_rbi_symv(rocblas_handle, int32_t ex, int32_t herm, int32_t upper, int64_t n, ScIn alpha, Op a,
                              Op x, ScIn beta, Op y, int64_t batch);
rocblas_status zlocm_rbi_syr2(rocblas_handle, int32_t ex, int32_t herm, int32_t upper, int64_t n, ScIn alpha, Op x,
                              Op y, Op a, int64_t batch);
rocblas_status zlocm_rbi_trmv(rocblas_handle, int32_t ex, int32_t upper, int32_t trans, int32_t unit, int64_t n, Op a,
                              Op x, void* w, int64_t ws, int64_t batch);
rocblas_status zlocm_rbi_trsv(rocblas_handle, int32_t ex, int32_t upper, int32_t trans, int32_t unit, int64_t n, Op a,
                              Op x, int64_t batch);
rocblas_status zlocm_rbi_gemm(rocblas_handle, int32_t ex, int32_t ta, int32_t tb, int64_t m, int64_t n, int64_t k,
                              ScIn alpha, Op a, Op b, ScIn beta, Op c, int64_t batch);
rocblas_status zlocm_rbi_gemm_shaped(rocblas_handle, int32_t ex, int32_t ta, int32_t tb, int64_t m, int64_t n,
                                     int64_t k, ScIn alpha, Op a, Shape sa, Op b, Shape sb, ScIn beta, Op c,
                                     int32_t fill, int32_t herm, int64_t batch);
rocblas_status zlocm_rbi_trsm(rocblas_handle, int32_t ex, int32_t batched, int32_t wide, int32_t left, int32_t upper,
                              int32_t trans, int32_t unit, int64_t m, int64_t n, ScIn alpha, Op a, Op b, int64_t batch,
                              int32_t optimal, void* w_x, void* w_inv, Op supplied, int64_t supplied_size);
rocblas_status zlocm_rbi_trmm(rocblas_handle, int32_t ex, int32_t left, int32_t upper, int32_t trans, int32_t unit,
                              int64_t m, int64_t n, ScIn alpha, Op a, Op b, Op c, int64_t batch);
rocblas_status zlocm_rbi_trtri(rocblas_handle, int32_t ex, int32_t upper, int32_t unit, int64_t n, Op a,
                               int64_t sub_a, Op inv, int64_t sub_inv, int64_t batch, int64_t sub_batch, Op c);
rocblas_status zlocm_rbi_geam_ex(rocblas_handle, int32_t ex, int32_t op, int32_t ta, int32_t tb, int64_t m, int64_t n,
                                 int64_t k, ScIn alpha, Op a, Op b, ScIn beta, Op c, Op d, int64_t batch);
rocblas_status zlocm_rbi_abnormal(rocblas_handle, int64_t rows, int64_t cols, int32_t fill, Op m, int64_t batch,
                                  uint32_t* flags);
int32_t zlocm_rbi_device(rocblas_handle);
}

namespace {

// The element types of src/generic.rs (`ty`).
template <typename T> struct code;
template <> struct code<rocblas_half> {
    static constexpr int v = 0;
};
template <> struct code<rocblas_bfloat16> {
    static constexpr int v = 1;
};
template <> struct code<float> {
    static constexpr int v = 2;
};
template <> struct code<double> {
    static constexpr int v = 3;
};
template <> struct code<rocblas_float_complex> {
    static constexpr int v = 4;
};
template <> struct code<rocblas_double_complex> {
    static constexpr int v = 5;
};
template <> struct code<int32_t> {
    static constexpr int v = 6;
};
template <> struct code<int64_t> {
    static constexpr int v = 7;
};
template <> struct code<int8_t> {
    static constexpr int v = 8;
};
template <typename T> constexpr int ty = code<std::remove_cv_t<T>>::v;

// What a pointer parameter is: a pointer to elements, or an array of them (`array`).
template <typename P> struct ptr {
    using pointee = std::remove_cv_t<std::remove_pointer_t<std::remove_cv_t<P>>>;
    static constexpr bool array = std::is_pointer_v<pointee>;
    using elem = std::remove_cv_t<std::conditional_t<array, std::remove_pointer_t<pointee>, pointee>>;
};

template <typename P> Op op(P p, int64_t off, int64_t ld, int64_t stride) {
    return Op{(const void*)p, off, ld, stride, ptr<P>::array, ty<typename ptr<P>::elem>};
}
template <typename P> ScIn sc(P p, int64_t stride = 0) {
    return ScIn{(const void*)p, stride, ty<typename ptr<P>::elem>, 0};
}
int tr(rocblas_operation t) {
    return t == rocblas_operation_none ? 0 : t == rocblas_operation_transpose ? 1 : 2;
}
bool host_mode(rocblas_handle handle) {
    rocblas_pointer_mode mode = rocblas_pointer_mode_host;
    rocblas_get_pointer_mode(handle, &mode);
    return mode == rocblas_pointer_mode_host;
}

template <typename Tex, typename A, typename X, typename Y>
rocblas_status zl_axpy(rocblas_handle handle, int64_t n, A alpha, int64_t stride_alpha, X x, int64_t offx,
                       int64_t incx, int64_t stridex, Y y, int64_t offy, int64_t incy, int64_t stridey,
                       int64_t batch) {
    return zlocm_rbi_axpy(handle, ty<Tex>, n, sc(alpha, stride_alpha), op(x, offx, incx, stridex),
                          op(y, offy, incy, stridey), batch);
}

template <typename Tex, typename X, typename Y, typename R>
rocblas_status zl_dot(rocblas_handle handle, int conj, int64_t n, X x, int64_t offx, int64_t incx, int64_t stridex,
                      Y y, int64_t offy, int64_t incy, int64_t stridey, int64_t batch, R* results, void* workspace) {
    return zlocm_rbi_reduce(handle, ty<Tex>, conj, n, op(x, offx, incx, stridex), op(y, offy, incy, stridey), batch,
                            results, ty<R>, workspace);
}

template <typename X, typename I>
rocblas_status zl_amax(rocblas_handle handle, int min, int64_t n, X x, int64_t shiftx, int64_t incx, int64_t stridex,
                       int64_t batch, I* result, void* workspace) {
    constexpr bool wide = sizeof(I) == 8;
    return zlocm_rbi_amax(handle, min, wide, n, op(x, shiftx, incx, stridex), batch, result, wide ? 7 : 6, workspace);
}

// The element of batch b of a pointer parameter, as rocBLAS's load_ptr_batch.
template <typename P> auto element(P p, int64_t b, int64_t off, int64_t stride) {
    if constexpr (ptr<P>::array)
        return p[b] + off;
    else
        return p + off + b * stride;
}

// rotm: rocBLAS's rocblas_internal_rotm_launcher (rocblas_rotm_kernels.cpp): in host pointer mode, param's values
// for every batch (none of the batched forms: rocblas_status_not_implemented), and nothing for the flag -2.
template <bool BATCHED_OR_STRIDED, typename X, typename P>
rocblas_status zl_rotm(rocblas_handle handle, int64_t n, X x, int64_t offx, int64_t incx, int64_t stridex, X y,
                       int64_t offy, int64_t incy, int64_t stridey, P param, int64_t offparam, int64_t strideparam,
                       int64_t batch) {
    if (n <= 0 || batch <= 0)
        return rocblas_status_success;
    if (!host_mode(handle))
        return zlocm_rbi_rotm(handle, n, op(x, offx, incx, stridex), op(y, offy, incy, stridey),
                              op(param, offparam, 1, strideparam), nullptr, batch);
    if constexpr (!ptr<P>::array) {
        if (param[0] == -2 && strideparam == 0)
            return rocblas_status_success;
    }
    if constexpr (BATCHED_OR_STRIDED || ptr<P>::array) {
        return rocblas_status_not_implemented;
    } else {
        double host[5];
        for (int i = 0; i < 5; i++)
            host[i] = double(param[i]);
        Op none{};
        none.type = ty<typename ptr<P>::elem>;
        return zlocm_rbi_rotm(handle, n, op(x, offx, incx, stridex), op(y, offy, incy, stridey), none, host, batch);
    }
}

// rotg and rotmg: rocBLAS's launchers (rocblas_rotg_kernels.cpp, rocblas_rotmg_kernels.cpp): a kernel in device
// pointer mode, else each batch's on the host, rocblas_rotg_calc's and rocblas_rotmg_calc's (rot_calc.h).
template <typename T, typename U>
rocblas_status zl_rotg(rocblas_handle handle, T a, int64_t offa, int64_t stridea, T b, int64_t offb, int64_t strideb,
                       U c, int64_t offc, int64_t stridec, T s, int64_t offs, int64_t strides, int64_t batch) {
    if (batch <= 0)
        return rocblas_status_success;
    if (!host_mode(handle))
        return zlocm_rbi_rotg(handle, op(a, offa, 1, stridea), op(b, offb, 1, strideb), op(c, offc, 1, stridec),
                              op(s, offs, 1, strides), batch);
    for (int64_t i = 0; i < batch; i++)
        zl_rotg_calc(*element(a, i, offa, stridea), *element(b, i, offb, strideb), *element(c, i, offc, stridec),
                     *element(s, i, offs, strides));
    return rocblas_status_success;
}
template <typename T, typename U>
rocblas_status zl_rotmg(rocblas_handle handle, T d1, int64_t offd1, int64_t strided1, T d2, int64_t offd2,
                        int64_t strided2, T x1, int64_t offx1, int64_t stridex1, U y1, int64_t offy1,
                        int64_t stridey1, T param, int64_t offparam, int64_t strideparam, int64_t batch) {
    if (batch <= 0)
        return rocblas_status_success;
    if (!host_mode(handle))
        return zlocm_rbi_rotmg(handle, op(d1, offd1, 1, strided1), op(d2, offd2, 1, strided2),
                               op(x1, offx1, 1, stridex1), op(y1, offy1, 1, stridey1),
                               op(param, offparam, 1, strideparam), batch);
    for (int64_t i = 0; i < batch; i++)
        zl_rotmg_calc(*element(d1, i, offd1, strided1), *element(d2, i, offd2, strided2),
                      *element(x1, i, offx1, stridex1), *element(y1, i, offy1, stridey1),
                      element(param, i, offparam, strideparam));
    return rocblas_status_success;
}

// symm, hemm: C = alpha A B + beta C (left) or alpha B A + beta C, A symmetric (Hermitian) of its uplo triangle.
template <typename T>
rocblas_status zl_symm(rocblas_handle handle, bool herm, rocblas_side side, rocblas_fill uplo, int64_t m, int64_t n,
                       const T* alpha, Op a, Op b, const T* beta, Op c, int64_t batch) {
    Shape sym{herm ? 2 : 1, uplo == rocblas_fill_upper, 0, 0}, general{};
    if (side == rocblas_side_left)
        return zlocm_rbi_gemm_shaped(handle, ty<T>, 0, 0, m, n, m, sc(alpha), a, sym, b, general, sc(beta), c, 0, 0,
                                     batch);
    return zlocm_rbi_gemm_shaped(handle, ty<T>, 0, 0, m, n, n, sc(alpha), b, general, a, sym, sc(beta), c, 0, 0,
                                 batch);
}

// syrk, herk (b = a), syrkx, herkx, and with `two` syr2k, her2k: C's uplo triangle = alpha op(A) op(B)^T (^H:
// `herm`) + beta C, plus alpha op(B) op(A)^T (conj(alpha) op(B) op(A)^H) for `two`; Hermitian C's diagonal real.
rocblas_status zl_rank(rocblas_handle handle, bool herm, bool two, rocblas_fill uplo, rocblas_operation trans,
                       int64_t n, int64_t k, ScIn alpha, Op a, Op b, ScIn beta, Op c, int64_t batch) {
    int ta = tr(trans), tb = trans == rocblas_operation_none ? (herm ? 2 : 1) : 0;
    int fill = uplo == rocblas_fill_upper ? 1 : 2;
    rocblas_status s = zlocm_rbi_gemm_shaped(handle, c.type, ta, tb, n, n, k, alpha, a, Shape{}, b, Shape{}, beta, c,
                                             fill, herm ? 1 : 0, batch);
    if (s != rocblas_status_success || !two)
        return s;
    static const double one = 1;
    return zlocm_rbi_gemm_shaped(handle, c.type, ta, tb, n, n, k, alpha, b, Shape{}, a, Shape{}, ScIn{&one, 0, 3, 1},
                                 c, fill, herm ? 3 : 0, batch);
}

// trsm: rocBLAS's rocblas_internal_trsm_launcher (src/trsm.rs), with the caller's workspace (w_x_temp, invA) and
// inverse blocks (supplied_invA, offset_invA and stride_invA apart); the arrays of pointers rocBLAS sets up over the
// workspace (w_x_temparr, invAarr) are not needed.
template <typename T, typename P, typename Q>
rocblas_status zl_trsm(rocblas_handle handle, bool wide, rocblas_side side, rocblas_fill uplo, rocblas_operation transa,
                       rocblas_diagonal diag, int64_t m, int64_t n, const T* alpha, P a, int64_t offa, int64_t lda,
                       int64_t stridea, Q b, int64_t offb, int64_t ldb, int64_t strideb, int64_t batch, bool optimal,
                       void* w_x, void* w_inv, P supplied, int64_t supplied_size, int64_t offinv, int64_t strideinv) {
    return zlocm_rbi_trsm(handle, ty<T>, ptr<P>::array, wide, side == rocblas_side_left, uplo == rocblas_fill_upper,
                          tr(transa), diag == rocblas_diagonal_unit, m, n, sc(alpha), op(a, offa, lda, stridea),
                          op(b, offb, ldb, strideb), batch, optimal, w_x, w_inv,
                          op(supplied, offinv, ROCBLAS_TRSM_NB, strideinv), supplied_size);
}

// trtri: rocBLAS's rocblas_internal_trtri_template (src/trsm.rs): invA = A^-1 for each batch and sub-batch
// (sub_stride apart), w_C_tmp its GEMMs' temporary.
template <typename P, typename Q>
rocblas_status zl_trtri(rocblas_handle handle, rocblas_fill uplo, rocblas_diagonal diag, int64_t n, P a, int64_t offa,
                        int64_t lda, int64_t stridea, int64_t substridea, Q inv, int64_t offinv, int64_t ldinv,
                        int64_t strideinv, int64_t substrideinv, int64_t batch, int64_t subbatch, Q c) {
    using T = typename ptr<Q>::elem;
    return zlocm_rbi_trtri(handle, ty<T>, uplo == rocblas_fill_upper, diag == rocblas_diagonal_unit, n,
                           op(a, offa, lda, stridea), substridea, op(inv, offinv, ldinv, strideinv), substrideinv,
                           batch, subbatch, op(c, 0, 0, 0));
}

// The numerics checks: rocBLAS's rocblas_internal_check_numerics_{vector,matrix}_template (check_numerics_*.cpp):
// the flags of the operand, then rocblas_check_numerics_abnormal_struct's report; nothing in a capture.
rocblas_status report(const char* name, int mode, bool input, const uint32_t* flags);
rocblas_status zl_numerics(const char* name, rocblas_handle handle, int64_t rows, int64_t cols, int fill, Op m,
                           int64_t batch, int mode, bool input) {
    if (!rows || !cols || !batch || !m.p)
        return rocblas_status_success;
    uint32_t flags[4] = {};
    rocblas_status s = zlocm_rbi_abnormal(handle, rows, cols, fill, m, batch, flags);
    if (s == rocblas_status_continue)
        return rocblas_status_success;
    if (s == rocblas_status_memory_error)
        rocblas_cerr << "rocBLAS internal error: No workspace memory available to allocate the struct d_abnormal in "
                        "rocblas_check_numerics"
                     << std::endl;
    if (s != rocblas_status_success)
        return s;
    return report(name, mode, input, flags);
}

rocblas_status report(const char* name, int mode, bool input, const uint32_t* flags) {
    bool nan = flags[0], zero = flags[1], inf = flags[2], denorm = flags[3];
    bool is_abnormal = nan || inf || (denorm && !(mode & rocblas_check_numerics_mode_only_nan_inf));
    if ((mode & rocblas_check_numerics_mode_info) != 0 ||
        ((mode & rocblas_check_numerics_mode_warn) != 0 && is_abnormal)) {
        rocblas_cerr << "Function name:\t" << name << (input ? " :- Input :\t" : " :- Output :\t") << " has_NaN "
                     << nan << " has_zero " << zero << " has_Inf " << inf << " has_denorm " << denorm << std::endl;
    }
    if (is_abnormal && (mode & rocblas_check_numerics_mode_fail) != 0)
        return rocblas_status_check_numerics_fail;
    return rocblas_status_success;
}

// What the templates keep a handle: rocSOLVER's data (set_data_ptr) and the device's properties.
struct Kept {
    std::shared_ptr<void> data;
    std::unique_ptr<char[]> prop;
};
std::mutex kept_mutex;
std::map<rocblas_handle, Kept>& kept() {
    static auto* map = new std::map<rocblas_handle, Kept>;
    return *map;
}

} // namespace

extern "C" rocblas_status zlocm_rocblas_numerics_report(const char* name, int mode, bool input,
                                                        const uint32_t* flags) {
    return report(name, mode, input, flags);
}

extern "C" void zlocm_rocblas_forget(rocblas_handle handle) {
    std::lock_guard<std::mutex> lock(kept_mutex);
    kept().erase(handle);
}

rocblas_status rocblas_internal_get_data_ptr(rocblas_handle handle, std::shared_ptr<void>& data_ptr) {
    if (!handle)
        return rocblas_status_invalid_handle;
    std::lock_guard<std::mutex> lock(kept_mutex);
    auto it = kept().find(handle);
    data_ptr = it == kept().end() ? nullptr : it->second.data;
    return rocblas_status_success;
}

rocblas_status rocblas_internal_set_data_ptr(rocblas_handle handle, std::shared_ptr<void>& data_ptr) {
    if (!handle)
        return rocblas_status_invalid_handle;
    std::lock_guard<std::mutex> lock(kept_mutex);
    kept()[handle].data = data_ptr;
    return rocblas_status_success;
}

// The handle's device's properties, HIP's (hipGetDevicePropertiesR0600 of the process's libamdhip64), read once.
const hipDeviceProp_t* rocblas_internal_get_device_prop(rocblas_handle handle) {
    if (!handle)
        return nullptr;
    std::lock_guard<std::mutex> lock(kept_mutex);
    Kept& k = kept()[handle];
    if (!k.prop) {
        using Get = int (*)(void*, int);
        auto get = reinterpret_cast<Get>(dlsym(RTLD_DEFAULT, "hipGetDevicePropertiesR0600"));
        // hipDeviceProp_tR0600 is 1472 bytes; the buffer leaves room.
        std::unique_ptr<char[]> prop(new char[4096]());
        if (!get || get(prop.get(), zlocm_rbi_device(handle)) != 0)
            return nullptr;
        k.prop = std::move(prop);
    }
    return reinterpret_cast<const hipDeviceProp_t*>(k.prop.get());
}

namespace {
// hipDeviceProp_tR0600 of the current HIP device (hipGetDevice, hipGetDevicePropertiesR0600 of the process's
// libamdhip64), whose gcnArchName (char[256] at byte 1160) is all rocBLAS reads of it here.
std::string current_arch() {
    using Get = int (*)(void*, int);
    using Dev = int (*)(int*);
    auto get = reinterpret_cast<Get>(dlsym(RTLD_DEFAULT, "hipGetDevicePropertiesR0600"));
    auto dev = reinterpret_cast<Dev>(dlsym(RTLD_DEFAULT, "hipGetDevice"));
    int device = 0;
    std::unique_ptr<char[]> prop(new char[4096]());
    if (dev)
        dev(&device);
    if (get)
        get(prop.get(), device);
    return std::string(prop.get() + 1160, strnlen(prop.get() + 1160, 256));
}
} // namespace

// rocBLAS's (rocblas_auxiliary.cpp; ArchName: gcnArchName up to its first ':').
std::string rocblas_internal_get_arch_name() {
    std::string name = current_arch();
    return name.substr(0, name.find(':'));
}
bool rocblas_internal_tensile_supports_xdl_math_op(rocblas_math_mode) {
    return current_arch().find("gfx942") != std::string::npos;
}
bool rocblas_internal_tensile_debug_skip_launch() {
    static const bool skip_launch = [] {
        const char* db2 = std::getenv("TENSILE_DB2");
        return db2 && (strtol(db2, nullptr, 0) & 1) != 0;
    }();
    return skip_launch;
}

// rocBLAS's (tensile_host.cpp): set by Tensile's host, which zlocm does not have.
std::atomic_bool& rocblas_internal_tensile_is_initialized() {
    static std::atomic_bool init;
    return init;
}

// rocBLAS's (utility.cpp).
rocblas_status rocblas_internal_convert_hip_to_rocblas_status(hipError_t status) {
    switch (status) {
    case hipSuccess: return rocblas_status_success;
    case hipErrorMemoryAllocation:
    case hipErrorLaunchOutOfResources: return rocblas_status_memory_error;
    case hipErrorInvalidDevicePointer: return rocblas_status_invalid_pointer;
    case hipErrorInvalidDevice:
    case hipErrorInvalidResourceHandle: return rocblas_status_invalid_handle;
    case hipErrorInvalidValue: return rocblas_status_internal_error;
    case hipErrorNoBinaryForGpu: return rocblas_status_arch_mismatch;
    case hipErrorNotFound:
    case hipErrorNoDevice:
    case hipErrorUnknown:
    default: return rocblas_status_internal_error;
    }
}
rocblas_status rocblas_internal_convert_hip_to_rocblas_status_and_log(hipError_t status) {
    rocblas_status lib_status = rocblas_internal_convert_hip_to_rocblas_status(status);
    using Name = const char* (*)(hipError_t);
    auto name = reinterpret_cast<Name>(dlsym(RTLD_DEFAULT, "hipGetErrorName"));
    rocblas_cerr << "rocBLAS error from hip error code: '" << (name ? name(status) : "") << "':" << status << std::endl;
    return lib_status;
}

// ---- workspace sizes (rocBLAS's formulas: rocblas_gemv_kernels.cpp, rocblas_hemv_symv_kernels.cpp,
// rocblas_trtri_kernels.cpp, src64/blas2/rocblas_gemv_64.hpp, src64/blas3/rocblas_trsm_kernels_64.cpp) ----

namespace {
constexpr int64_t c_i32_max = int64_t(std::numeric_limits<int32_t>::max());
constexpr int64_t c_ILP64_i32_max = c_i32_max;
constexpr int64_t c_i64_grid_YZ_chunk = int64_t((std::numeric_limits<uint16_t>::max() & ~0xf));

template <typename T> size_t rocblas_gemvt_sn_crossover() {
    return 256;
}
template <> size_t rocblas_gemvt_sn_crossover<double>() {
    return 128;
}
template <> size_t rocblas_gemvt_sn_crossover<rocblas_float_complex>() {
    return 64;
}
template <> size_t rocblas_gemvt_sn_crossover<rocblas_double_complex>() {
    return 16;
}
template <typename T> bool rocblas_gemvt_skinny_n(rocblas_operation transA, rocblas_int m, rocblas_int n) {
    size_t cross_over_n = rocblas_gemvt_sn_crossover<T>();
    const size_t skinny_constant = 2048;
    return transA != rocblas_operation_none && size_t(n) < cross_over_n && size_t(m) >= skinny_constant * n;
}
size_t rocblas_gemvt_sn_kernel_block_count(rocblas_int m) {
    if (m <= 0)
        m = 1;
    return size_t(m - 1) / (256 * 4) + 1;
}
constexpr bool rocblas_is_po2(rocblas_int x) {
    return (x && !(x & (x - 1)));
}
constexpr rocblas_int rocblas_previous_po2(rocblas_int x) {
    return x ? decltype(x){1} << (8 * sizeof(x) - 1 - __builtin_clz(x)) : 0;
}
} // namespace

template <typename To>
size_t rocblas_internal_gemv_kernel_workspace_size(rocblas_operation transA, rocblas_int m, rocblas_int n,
                                                   rocblas_int batch_count) {
    if (m <= 0 || n <= 0 || batch_count <= 0)
        return 0;
    if (!rocblas_gemvt_skinny_n<To>(transA, m, n))
        return 0;
    auto blocks = rocblas_gemvt_sn_kernel_block_count(m);
    return sizeof(To) * blocks * n * batch_count;
}

template <typename To>
size_t rocblas_internal_gemv_kernel_workspace_size_64(rocblas_operation transA, int64_t m_64, int64_t n_64,
                                                      int64_t batch_count_64) {
    rocblas_int m = std::min(c_i32_max, m_64);
    rocblas_int n = std::min(c_i32_max, n_64);
    rocblas_int batch_count = std::min(c_i64_grid_YZ_chunk, batch_count_64);
    size_t work_size = rocblas_internal_gemv_kernel_workspace_size<To>(transA, m, n, batch_count);
    if (m_64 > c_ILP64_i32_max || n_64 > c_ILP64_i32_max)
        work_size += sizeof(rocblas_double_complex);
    return work_size;
}

template <typename To> size_t rocblas_internal_hemv_symv_kernel_workspace_size(rocblas_int n, rocblas_int batch_count) {
    auto blocks = (n - 1) / 64 + 1;
    return sizeof(To) * blocks * n * batch_count;
}

size_t rocblas_internal_trtri_temp_elements(rocblas_int n, rocblas_int batch_count) {
    rocblas_int IB = ROCBLAS_TRTRI_NB * 2;
    size_t size = 0;
    if (n > IB && batch_count > 0) {
        rocblas_int current_n = IB;
        while (current_n * 2 <= n)
            current_n *= 2;
        rocblas_int remainder = (n / IB) * IB - current_n;
        if (!rocblas_is_po2(remainder))
            remainder = rocblas_previous_po2(remainder);
        rocblas_int oddRemainder = n - current_n - remainder;
        size_t sizeRemainder = remainder ? remainder * current_n : 0;
        size_t sizeOdd = 0;
        while (oddRemainder) {
            current_n = n - oddRemainder;
            size_t curSizeOdd = oddRemainder * (n - oddRemainder);
            sizeOdd = sizeOdd > curSizeOdd ? sizeOdd : curSizeOdd;
            if (!rocblas_is_po2(oddRemainder) && oddRemainder > IB) {
                oddRemainder = rocblas_previous_po2(oddRemainder);
                oddRemainder = n - current_n - oddRemainder;
            } else {
                oddRemainder = 0;
            }
        }
        if (sizeRemainder || sizeOdd)
            size = (sizeRemainder > sizeOdd ? sizeRemainder : sizeOdd) * batch_count;
    }
    return size;
}

namespace {
template <int BLOCK, bool BATCHED, typename T>
rocblas_status trsm_workspace_size_64(rocblas_side side, rocblas_operation transA, int64_t m, int64_t n, int64_t lda,
                                      int64_t ldb, int64_t batch_count, int64_t supplied_invA_size,
                                      size_t* w_x_tmp_size, size_t* w_x_tmp_arr_size, size_t* w_invA_size,
                                      size_t* w_invA_arr_size, size_t* w_x_tmp_size_backup) {
    if (!w_x_tmp_size || !w_x_tmp_arr_size || !w_invA_size || !w_invA_arr_size || !w_x_tmp_size_backup)
        return rocblas_status_invalid_pointer;
    if (n <= c_ILP64_i32_max && m < c_ILP64_i32_max && lda < c_ILP64_i32_max && ldb < c_ILP64_i32_max &&
        supplied_invA_size < c_ILP64_i32_max) {
        return rocblas_internal_trsm_workspace_size<BLOCK, BATCHED, T>(
            side, transA, m, n, std::min(batch_count, c_i64_grid_YZ_chunk), supplied_invA_size, w_x_tmp_size,
            w_x_tmp_arr_size, w_invA_size, w_invA_arr_size, w_x_tmp_size_backup);
    }
    *w_x_tmp_size = 0;
    *w_x_tmp_arr_size = 0;
    *w_invA_size = 0;
    *w_invA_arr_size = 0;
    *w_x_tmp_size_backup = 0;
    return rocblas_status_continue;
}

template <bool BATCHED, typename T>
rocblas_status trsm_workspace_max_size_64(rocblas_side side, int64_t m, int64_t n, int64_t batch_count,
                                          size_t* w_x_tmp_size, size_t* w_x_tmp_arr_size, size_t* w_invA_size,
                                          size_t* w_invA_arr_size, size_t* w_x_tmp_size_backup) {
    if (!w_x_tmp_size || !w_x_tmp_arr_size || !w_invA_size || !w_invA_arr_size || !w_x_tmp_size_backup)
        return rocblas_status_invalid_pointer;
    int64_t k = side == rocblas_side_left ? m : n;
    int64_t k2 = side == rocblas_side_left ? n : m;
    bool is_small = (k <= 32) || (m <= 64 && n <= 64);
    if (is_small) {
        *w_x_tmp_size = 0;
        *w_x_tmp_arr_size = 0;
        *w_invA_size = 0;
        *w_invA_arr_size = 0;
        *w_x_tmp_size_backup = 0;
    }
    int64_t x_size1 = ROCBLAS_TRSM_NB * k / 4;
    int64_t x_size2 = ROCBLAS_TRSM_NB * ROCBLAS_TRTRI_NB * 2;
    int64_t x_size3 = ROCBLAS_TRSM_NB * k2;
    int64_t x_size4 = m * n;
    *w_x_tmp_size = sizeof(T) * batch_count * std::max(std::max(x_size1, x_size2), std::max(x_size3, x_size4));
    *w_x_tmp_size_backup = sizeof(T) * batch_count * std::max(x_size4, int64_t(ROCBLAS_TRSM_NB));
    *w_invA_size = ROCBLAS_TRSM_NB * k * sizeof(T) * batch_count;
    *w_x_tmp_arr_size = BATCHED ? sizeof(T*) * batch_count : 0;
    *w_invA_arr_size = BATCHED ? sizeof(T*) * batch_count : 0;
    return rocblas_status_success;
}
} // namespace

template <typename T>
rocblas_status rocblas_internal_trsm_workspace_size_64(rocblas_side side, rocblas_operation transA, int64_t m_64,
                                                       int64_t n_64, int64_t lda_64, int64_t ldb_64,
                                                       int64_t batch_count_64, int64_t supplied_invA_size,
                                                       size_t* w_x_tmp_size, size_t* w_x_tmp_arr_size,
                                                       size_t* w_invA_size, size_t* w_invA_arr_size,
                                                       size_t* w_x_tmp_size_backup) {
    return trsm_workspace_size_64<ROCBLAS_TRSM_NB, false, T>(side, transA, m_64, n_64, lda_64, ldb_64,
                                                             batch_count_64, supplied_invA_size, w_x_tmp_size,
                                                             w_x_tmp_arr_size, w_invA_size, w_invA_arr_size,
                                                             w_x_tmp_size_backup);
}

template <typename T>
rocblas_status rocblas_internal_trsm_batched_workspace_size_64(rocblas_side side, rocblas_operation transA,
                                                               int64_t m_64, int64_t n_64, int64_t lda_64,
                                                               int64_t ldb_64, int64_t batch_count_64,
                                                               int64_t supplied_invA_size, size_t* w_x_tmp_size,
                                                               size_t* w_x_tmp_arr_size, size_t* w_invA_size,
                                                               size_t* w_invA_arr_size, size_t* w_x_tmp_size_backup) {
    return trsm_workspace_size_64<ROCBLAS_TRSM_NB, true, T>(side, transA, m_64, n_64, lda_64, ldb_64, batch_count_64,
                                                            supplied_invA_size, w_x_tmp_size, w_x_tmp_arr_size,
                                                            w_invA_size, w_invA_arr_size, w_x_tmp_size_backup);
}

template <typename T>
rocblas_status rocblas_internal_trsm_workspace_max_size_64(rocblas_side side, int64_t m, int64_t n,
                                                           int64_t batch_count, size_t* w_x_tmp_size,
                                                           size_t* w_invA_size, size_t* w_x_tmp_size_backup) {
    size_t tmp_x_arr_size, tmp_inva_arr_size;
    return trsm_workspace_max_size_64<false, T>(side, m, n, batch_count, w_x_tmp_size, &tmp_x_arr_size, w_invA_size,
                                                &tmp_inva_arr_size, w_x_tmp_size_backup);
}

template <typename T>
rocblas_status rocblas_internal_trsm_batched_workspace_max_size_64(rocblas_side side, int64_t m, int64_t n,
                                                                   int64_t batch_count, size_t* w_x_tmp_size,
                                                                   size_t* w_x_tmp_arr_size, size_t* w_invA_size,
                                                                   size_t* w_invA_arr_size,
                                                                   size_t* w_x_tmp_size_backup) {
    return trsm_workspace_max_size_64<true, T>(side, m, n, batch_count, w_x_tmp_size, w_x_tmp_arr_size, w_invA_size,
                                               w_invA_arr_size, w_x_tmp_size_backup);
}

// ---- rocBLAS's choices of trsm's algorithm and sizes, for src/trsm.rs (t: src/generic.rs's element type) ----

namespace {
template <typename F> auto by_type(int32_t t, F f) {
    switch (t) {
    case 2: return f(float{});
    case 3: return f(double{});
    case 4: return f(rocblas_float_complex{});
    default: return f(rocblas_double_complex{});
    }
}
rocblas_operation operation(int32_t trans) {
    return trans == 0 ? rocblas_operation_none
                      : trans == 1 ? rocblas_operation_transpose : rocblas_operation_conjugate_transpose;
}
rocblas_side side_of(int32_t left) {
    return left ? rocblas_side_left : rocblas_side_right;
}
} // namespace

// rocblas_internal_trsm_workspace_size (batched: the _batched one): out = w_x_tmp_size, w_x_tmp_arr_size,
// w_invA_size, w_invA_arr_size, w_x_tmp_size_backup.
extern "C" rocblas_status zlocm_rb_trsm_sizes(int32_t t, int32_t batched, int32_t left, int32_t trans, int32_t m,
                                              int32_t n, int32_t batch, int32_t supplied, size_t* out) {
    return by_type(t, [&](auto v) {
        using T = decltype(v);
        auto f = batched ? rocblas_internal_trsm_workspace_size<ROCBLAS_TRSM_NB, true, T>
                         : rocblas_internal_trsm_workspace_size<ROCBLAS_TRSM_NB, false, T>;
        return f(side_of(left), operation(trans), m, n, batch, supplied, out, out + 1, out + 2, out + 3, out + 4);
    });
}
// rocblas_trsm_blksize: the substitution method's block size, 0 for none.
extern "C" int32_t zlocm_rb_trsm_blksize(int32_t t, int32_t batched, int32_t m, int32_t n) {
    return by_type(t, [&](auto v) {
        using T = decltype(v);
        return batched ? rocblas_trsm_blksize<true, T>(m, n) : rocblas_trsm_blksize<false, T>(m, n);
    });
}
// trsm_use_special_kernel.
extern "C" int32_t zlocm_rb_trsm_use_special(int32_t t, int32_t batched, int32_t left, int32_t trans, int32_t m,
                                             int32_t n, int32_t batch, int32_t supplied) {
    return by_type(t, [&](auto v) {
        using T = decltype(v);
        auto f = batched ? trsm_use_special_kernel<ROCBLAS_TRSM_NB, true, T>
                         : trsm_use_special_kernel<ROCBLAS_TRSM_NB, false, T>;
        return int32_t(f(side_of(left), operation(trans), m, n, batch, supplied));
    });
}
// rocblas_internal_trsm_use_substitution.
extern "C" int32_t zlocm_rb_trsm_use_substitution(int32_t left, int32_t m, int32_t n, int32_t batch) {
    return rocblas_internal_trsm_use_substitution(side_of(left), m, n, batch);
}
// rocblas_internal_trtri_temp_elements.
extern "C" size_t zlocm_rb_trtri_temp_elements(int32_t n, int32_t batch) {
    return rocblas_internal_trtri_temp_elements(n, batch);
}

// ---- the templates ----

#include "internal_defs.inc"

// ---- their instances ----

#include "instances.inc"

// ROCm 7.14 adds the two strided HERK_EX instances with complex-double computation.
template <typename Tex, typename Tab_ex, typename Ta, typename T>
ROCBLAS_INTERNAL_EXPORT rocblas_status rocblas_internal_herk_ex_template(
    rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, rocblas_int n, rocblas_int k,
    const Tab_ex* alpha, const Ta* a, rocblas_datatype a_type, rocblas_stride offset_a, rocblas_int lda,
    rocblas_stride stride_a, const Tab_ex* beta, T* c, rocblas_datatype c_type, rocblas_stride offset_c,
    rocblas_int ldc, rocblas_stride stride_c, rocblas_datatype compute_type, rocblas_int batch_count) {
    constexpr auto output = std::is_same_v<T, rocblas_float_complex> ? rocblas_datatype_f32_c : rocblas_datatype_f64_c;
    if (c_type != output) return rocblas_status_not_implemented;
    return zlocm_rbi_herk_ex(handle, uplo, trans, n, k, alpha, Op{a, offset_a, lda, stride_a, 0, int32_t(a_type)},
                             beta, Op{c, offset_c, ldc, stride_c, 0, int32_t(c_type)}, compute_type, batch_count);
}

template rocblas_status rocblas_internal_herk_ex_template<rocblas_double_complex>(
    rocblas_handle, rocblas_fill, rocblas_operation, rocblas_int, rocblas_int, const double*,
    const rocblas_float_complex*, rocblas_datatype, rocblas_stride, rocblas_int, rocblas_stride, const double*,
    rocblas_float_complex*, rocblas_datatype, rocblas_stride, rocblas_int, rocblas_stride, rocblas_datatype, rocblas_int);

template rocblas_status rocblas_internal_herk_ex_template<rocblas_double_complex>(
    rocblas_handle, rocblas_fill, rocblas_operation, rocblas_int, rocblas_int, const double*,
    const rocblas_float_complex*, rocblas_datatype, rocblas_stride, rocblas_int, rocblas_stride, const double*,
    rocblas_double_complex*, rocblas_datatype, rocblas_stride, rocblas_int, rocblas_stride, rocblas_datatype, rocblas_int);
