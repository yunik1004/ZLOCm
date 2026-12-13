#include <hip/hip_runtime.h>
#include <hipsolver/hipsolver.h>
#include <hipsparse/hipsparse.h>
#include <cstdio>
#include <cmath>
#include <dlfcn.h>
// hipSOLVER's sparse solves (zlocm's, AMD's on rocSOLVER, rocSPARSE and CHOLMOD) given a matrix descriptor of zlocm's
// hipSPARSE: csrlsvchol and csrlsvqr on an SPD tridiagonal 5 x 5 matrix (4 on the diagonal, -1 beside it) with
// b = A * ones, zero- and one-based, against x = ones. Without a CHOLMOD to load, hipsolverSpCreate is AMD's
// HIPSOLVER_STATUS_NOT_SUPPORTED and that is all there is to check. Exits 1 if anything fails.
int main() {
    const int n = 5;
    int fails = 0;
    bool cholmod = false;
    for (const char* name : {"libcholmod.so.5", "libcholmod.so.4", "libcholmod.so.3", "libcholmod.so"})
        cholmod = cholmod || dlopen(name, RTLD_NOW | RTLD_LOCAL) != nullptr;
    {
        hipsolverSpHandle_t h;
        hipsolverStatus_t s = hipsolverSpCreate(&h);
        if (!cholmod) {
            bool ok = s == HIPSOLVER_STATUS_NOT_SUPPORTED;
            printf("%s no CHOLMOD: hipsolverSpCreate status %d\n", ok ? "ok  " : "FAIL", s);
            return !ok;
        }
        if (s != HIPSOLVER_STATUS_SUCCESS) { printf("FAIL hipsolverSpCreate status %d\n", s); return 1; }
        hipsolverSpDestroy(h);
    }
    for (int base = 0; base <= 1; ++base) {
        double val[13]; int row[6], col[13], k = 0;
        for (int i = 0; i < n; ++i) {
            row[i] = k + base;
            for (int j = i - 1; j <= i + 1; ++j) if (j >= 0 && j < n) { val[k] = i == j ? 4 : -1; col[k++] = j + base; }
        }
        row[n] = k + base;
        double b[5];
        for (int i = 0; i < n; ++i) b[i] = (i == 0 || i == n - 1) ? 3 : 2;
        double *dv, *db, *dx; int *dr, *dc;
        (void)hipMalloc(&dv, sizeof val); (void)hipMalloc(&dr, sizeof row); (void)hipMalloc(&dc, sizeof col);
        (void)hipMalloc(&db, sizeof b); (void)hipMalloc(&dx, sizeof b);
        (void)hipMemcpy(dv, val, sizeof val, hipMemcpyHostToDevice); (void)hipMemcpy(dr, row, sizeof row, hipMemcpyHostToDevice);
        (void)hipMemcpy(dc, col, sizeof col, hipMemcpyHostToDevice); (void)hipMemcpy(db, b, sizeof b, hipMemcpyHostToDevice);
        hipsolverSpHandle_t h; hipsolverSpCreate(&h);
        hipsparseMatDescr_t d; hipsparseCreateMatDescr(&d);
        hipsparseSetMatType(d, HIPSPARSE_MATRIX_TYPE_GENERAL);
        hipsparseSetMatIndexBase(d, base ? HIPSPARSE_INDEX_BASE_ONE : HIPSPARSE_INDEX_BASE_ZERO);
        for (int qr = 0; qr <= 1; ++qr) {
            int sing = -2;
            (void)hipMemset(dx, 0, sizeof b);
            hipsolverStatus_t s = qr ? hipsolverSpDcsrlsvqr(h, n, k, d, dv, dr, dc, db, 0, 0, dx, &sing)
                                     : hipsolverSpDcsrlsvchol(h, n, k, d, dv, dr, dc, db, 0, 0, dx, &sing);
            double x[5]; (void)hipMemcpy(x, dx, sizeof x, hipMemcpyDeviceToHost);
            double err = 0; for (int i = 0; i < n; ++i) err = fmax(err, fabs(x[i] - 1));
            bool ok = s == HIPSOLVER_STATUS_SUCCESS && sing == -1 && err < 1e-12;
            printf("%s base %d %s: status %d singularity %d error %g\n", ok ? "ok  " : "FAIL", base, qr ? "csrlsvqr" : "csrlsvchol", s, sing, err);
            fails += !ok;
        }
        hipsparseDestroyMatDescr(d); hipsolverSpDestroy(h);
    }
    return fails != 0;
}
