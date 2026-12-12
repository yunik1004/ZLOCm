// rocALUTION's HIP backend (librocalution_hip, ROCm's, unchanged) on zlocm's librocsparse: a 2D Poisson problem
// solved on the accelerator by several solver and preconditioner pairs, and products in each matrix format, all
// checked against the same computation on the host. Prints "rocalution ok" and exits 0 when all agree.
// Build: clang++ -std=c++17 -I/opt/rocm/include rocalution_solve.cpp -L/opt/rocm/lib -lrocalution
#include <rocalution/rocalution.hpp>

#include <cmath>
#include <cstdio>
#include <string>
#include <vector>

using namespace rocalution;

static int failures = 0;

static void check(const std::string& what, double err, double tol) {
    bool ok = std::isfinite(err) && err <= tol;
    std::printf("%-40s %.3e %s\n", what.c_str(), err, ok ? "ok" : "FAILED");
    if (!ok) failures++;
}

// The n*n-point Laplacian on an n by n grid, in CSR.
static void poisson(LocalMatrix<double>& a, int n) {
    int rows = n * n;
    std::vector<int> ptr{0}, col;
    std::vector<double> val;
    for (int i = 0; i < n; i++)
        for (int j = 0; j < n; j++) {
            int r = i * n + j;
            if (i > 0) col.push_back(r - n), val.push_back(-1);
            if (j > 0) col.push_back(r - 1), val.push_back(-1);
            col.push_back(r), val.push_back(4);
            if (j < n - 1) col.push_back(r + 1), val.push_back(-1);
            if (i < n - 1) col.push_back(r + n), val.push_back(-1);
            ptr.push_back((int)col.size());
        }
    int nnz = (int)col.size();
    int* p = nullptr;
    int* c = nullptr;
    double* v = nullptr;
    allocate_host(rows + 1, &p);
    allocate_host(nnz, &c);
    allocate_host(nnz, &v);
    std::copy(ptr.begin(), ptr.end(), p);
    std::copy(col.begin(), col.end(), c);
    std::copy(val.begin(), val.end(), v);
    a.SetDataPtrCSR(&p, &c, &v, "A", nnz, rows, rows);
}

// || b - A x || / || b || on the host.
static double residual(const LocalMatrix<double>& a0, const LocalVector<double>& x0, const LocalVector<double>& b0) {
    LocalMatrix<double> a;
    LocalVector<double> x, b, r;
    a.CloneFrom(a0);
    x.CloneFrom(x0);
    b.CloneFrom(b0);
    a.MoveToHost();
    x.MoveToHost();
    b.MoveToHost();
    r.Allocate("r", b.GetSize());
    a.Apply(x, &r);
    r.ScaleAdd(-1.0, b);
    return r.Norm() / b.Norm();
}

template <class Solver, class Precond>
static void solve(const std::string& name, const LocalMatrix<double>& a0, const LocalVector<double>& b0,
                  Precond* p) {
    LocalMatrix<double> a;
    LocalVector<double> x, b;
    a.CloneFrom(a0);
    b.CloneFrom(b0);
    x.Allocate("x", a.GetN());
    x.Zeros();
    a.MoveToAccelerator();
    b.MoveToAccelerator();
    x.MoveToAccelerator();
    Solver s;
    s.SetOperator(a);
    if (p) s.SetPreconditioner(*p);
    s.Init(1e-10, 1e-8, 1e8, 2000);
    s.Verbose(0);
    s.Build();
    s.Solve(b, &x);
    check(name + " (" + std::to_string(s.GetIterationCount()) + " iterations)", residual(a0, x, b0), 1e-7);
    s.Clear();
}

int main() {
    init_rocalution();
    if (!_rocalution_available_accelerator()) {
        std::printf("no accelerator\n");
        return 1;
    }
    const int n = 40;
    LocalMatrix<double> a;
    poisson(a, n);
    LocalVector<double> b, x;
    b.Allocate("b", a.GetN());
    for (int i = 0; i < b.GetSize(); i++) b[i] = std::sin(0.1 * i) + 1.0;
    x.Allocate("x", a.GetN());
    for (int i = 0; i < x.GetSize(); i++) x[i] = std::cos(0.07 * i);

    // y = A x in each format on the accelerator, against CSR on the host.
    LocalVector<double> y_host;
    y_host.Allocate("y", a.GetM());
    a.Apply(x, &y_host);
    const unsigned formats[] = {CSR, COO, ELL, HYB, DIA, MCSR, BCSR, DENSE};
    const char* names[] = {"CSR", "COO", "ELL", "HYB", "DIA", "MCSR", "BCSR", "DENSE"};
    for (int f = 0; f < 8; f++) {
        LocalMatrix<double> m;
        LocalVector<double> xd, yd;
        m.CloneFrom(a);
        xd.CloneFrom(x);
        m.MoveToAccelerator();
        xd.MoveToAccelerator();
        m.ConvertTo(formats[f], formats[f] == BCSR ? 2 : 1);
        yd.MoveToAccelerator();
        yd.Allocate("y", m.GetM());
        m.Apply(xd, &yd);
        yd.MoveToHost();
        yd.ScaleAdd(-1.0, y_host);
        check(std::string("SpMV ") + names[f], yd.Norm() / y_host.Norm(), 1e-12);
        // Back to CSR on the accelerator, compared entry by entry on the host.
        m.ConvertToCSR();
        m.MoveToHost();
        LocalVector<double> z;
        z.Allocate("z", m.GetM());
        m.Apply(x, &z);
        z.ScaleAdd(-1.0, y_host);
        check(std::string("to CSR from ") + names[f], z.Norm() / y_host.Norm(), 1e-12);
    }

    // Matrix products and sums on the accelerator: A*A and A+A, against the host.
    {
        LocalMatrix<double> h, d;
        h.CloneFrom(a);
        d.CloneFrom(a);
        d.MoveToAccelerator();
        h.MatrixMult(a, a);
        LocalMatrix<double> ad;
        ad.CloneFrom(a);
        ad.MoveToAccelerator();
        d.MatrixMult(ad, ad);
        d.MatrixAdd(ad, 1.0, 2.0, true);
        h.MatrixAdd(a, 1.0, 2.0, true);
        d.MoveToHost();
        LocalVector<double> yh, yd;
        yh.Allocate("yh", a.GetM());
        yd.Allocate("yd", a.GetM());
        h.Apply(x, &yh);
        d.Apply(x, &yd);
        yd.ScaleAdd(-1.0, yh);
        check("A*A + 2A", yd.Norm() / yh.Norm(), 1e-12);
    }

    {
        Jacobi<LocalMatrix<double>, LocalVector<double>, double> p;
        solve<CG<LocalMatrix<double>, LocalVector<double>, double>>("CG, Jacobi", a, b, &p);
    }
    {
        ILU<LocalMatrix<double>, LocalVector<double>, double> p;
        solve<BiCGStab<LocalMatrix<double>, LocalVector<double>, double>>("BiCGStab, ILU(0)", a, b, &p);
    }
    {
        IC<LocalMatrix<double>, LocalVector<double>, double> p;
        solve<CG<LocalMatrix<double>, LocalVector<double>, double>>("CG, IC(0)", a, b, &p);
    }
    {
        ILUT<LocalMatrix<double>, LocalVector<double>, double> p;
        solve<GMRES<LocalMatrix<double>, LocalVector<double>, double>>("GMRES, ILUT", a, b, &p);
    }
    {
        ItILU0<LocalMatrix<double>, LocalVector<double>, double> p;
        solve<FGMRES<LocalMatrix<double>, LocalVector<double>, double>>("FGMRES, ItILU(0)", a, b, &p);
    }
    {
        MultiColoredSGS<LocalMatrix<double>, LocalVector<double>, double> p;
        solve<CG<LocalMatrix<double>, LocalVector<double>, double>>("CG, multicolored SGS", a, b, &p);
    }
    {
        MultiColoredILU<LocalMatrix<double>, LocalVector<double>, double> p;
        solve<BiCGStab<LocalMatrix<double>, LocalVector<double>, double>>("BiCGStab, multicolored ILU", a, b, &p);
    }
    {
        SAAMG<LocalMatrix<double>, LocalVector<double>, double> p;
        p.SetCoarsestLevel(200);
        p.InitMaxIter(1);
        p.Verbose(0);
        solve<CG<LocalMatrix<double>, LocalVector<double>, double>>("CG, smoothed aggregation AMG", a, b, &p);
    }
    {
        RugeStuebenAMG<LocalMatrix<double>, LocalVector<double>, double> p;
        p.SetCoarsestLevel(200);
        p.InitMaxIter(1);
        p.Verbose(0);
        solve<FCG<LocalMatrix<double>, LocalVector<double>, double>>("FCG, Ruge-Stueben AMG", a, b, &p);
    }
    stop_rocalution();
    if (failures) {
        std::printf("%d failed\n", failures);
        return 1;
    }
    std::printf("rocalution ok\n");
    return 0;
}
