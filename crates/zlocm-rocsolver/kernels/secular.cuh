// rocSOLVER 3.32's secular equation solvers (seq_eval, seq_solve, seq_solve_ext of lapack_device_functions.hpp),
// statement for statement; stedc and stedcj share them. seq_solve's and seq_solve_ext's ssfmin and ssfmax
// parameters, unused by rocSOLVER, are left out.
//
// Derived from rocSOLVER (https://github.com/ROCm/rocm-libraries, projects/rocsolver), Copyright (c) 2018-2025
// Advanced Micro Devices, Inc., and LAPACK 3.7.0 (Univ. of Tennessee, Univ. of California Berkeley, Univ. of
// Colorado Denver and NAG Ltd.), BSD licenses: redistributions of source code must retain this notice; the software
// is provided "as is", without warranties of any kind.
#pragma once
#include "tridiag.cuh"

#define MAXITERS 50

namespace roc {

// seq_eval (lapack_device_functions.hpp).
template <class S>
__device__ void seq_eval(int type, int k, int dd, S *D, const S *z, S p, S cor, S *pt_fx, S *pt_fdx, S *pt_gx,
                         S *pt_gdx, S *pt_hx, S *pt_hdx, S *pt_er, bool modif) {
    S er, fx, gx, hx, fdx, gdx, hdx, zz, tmp;
    int gout = 0, hout = 0;
    if (type == 0) {
        gout = k + 1;
        hout = k;
    } else if (type == 1) {
        if (modif) {
            tmp = D[k] - cor;
            D[k] = tmp;
        }
        gout = k;
        hout = k;
    } else if (type == 2) {
        if (modif) {
            tmp = D[k] - cor;
            D[k] = tmp;
            tmp = D[k + 1] - cor;
            D[k + 1] = tmp;
        }
        gout = k;
        hout = k + 1;
    }
    gx = 0;
    gdx = 0;
    er = 0;
    for (int i = 0; i < gout; ++i) {
        tmp = D[i] - cor;
        if (modif) D[i] = tmp;
        zz = z[i];
        tmp = zz / tmp;
        gx += zz * tmp;
        gdx += tmp * tmp;
        er += gx;
    }
    er = rabs(er);
    hx = 0;
    hdx = 0;
    for (int i = dd - 1; i > hout; --i) {
        tmp = D[i] - cor;
        if (modif) D[i] = tmp;
        zz = z[i];
        tmp = zz / tmp;
        hx += zz * tmp;
        hdx += tmp * tmp;
        er += hx;
    }
    fx = p + gx + hx;
    fdx = gdx + hdx;
    *pt_fx = fx;
    *pt_fdx = fdx;
    *pt_gx = gx;
    *pt_gdx = gdx;
    *pt_hx = hx;
    *pt_hdx = hdx;
    *pt_er = er;
}

// seq_solve: the k-th root (interior interval) of the secular equation.
template <class S> __device__ int seq_solve(int dd, S *D, const S *z, S p, int k, S *ev, S tol) {
    bool converged = false;
    bool up, fixed;
    S lowb, uppb, aa, bb, cc, x;
    S er, fx, fdx, gx, gdx, hx, hdx, oldfx;
    S tau, eta;
    S dk, dk1, ddk, ddk1;
    int kk;
    int k1 = k + 1;

    dk = D[k];
    dk1 = D[k1];
    x = (dk + dk1) / 2;
    tau = (dk1 - dk);
    S pinv = 1 / p;

    seq_eval(2, k, dd, D, z, pinv, x, &cc, &fdx, &gx, &gdx, &hx, &hdx, &er, false);
    gdx = z[k] * z[k];
    hdx = z[k1] * z[k1];
    fx = cc + 2 * (hdx - gdx) / tau;
    if (fx > 0) {
        lowb = 0;
        uppb = tau / 2;
        up = true;
        kk = k;
        aa = cc * tau + gdx + hdx;
        bb = gdx * tau;
        eta = sqrt(rabs(aa * aa - 4 * bb * cc));
        if (aa > 0)
            tau = 2 * bb / (aa + eta);
        else
            tau = (aa - eta) / (2 * cc);
        x = dk + tau;
    } else {
        lowb = -tau / 2;
        uppb = 0;
        up = false;
        kk = k + 1;
        aa = cc * tau - gdx - hdx;
        bb = hdx * tau;
        eta = sqrt(rabs(aa * aa + 4 * bb * cc));
        if (aa < 0)
            tau = 2 * bb / (aa - eta);
        else
            tau = -(aa + eta) / (2 * cc);
        x = dk1 + tau;
    }

    seq_eval(0, kk, dd, D, z, pinv, (up ? dk : dk1), &fx, &fdx, &gx, &gdx, &hx, &hdx, &er, true);
    seq_eval(1, kk, dd, D, z, pinv, tau, &fx, &fdx, &gx, &gdx, &hx, &hdx, &er, true);
    bb = z[kk];
    aa = bb / D[kk];
    fdx += aa * aa;
    bb *= aa;
    fx += bb;
    er += 8 * (hx - gx) + 2 * pinv + 3 * rabs(bb) + rabs(tau) * fdx;

    if (rabs(fx) <= tol * er)
        converged = true;
    else {
        lowb = (fx <= 0) ? fmax(lowb, tau) : lowb;
        uppb = (fx > 0) ? fmin(uppb, tau) : uppb;
        ddk = D[k];
        ddk1 = D[k1];
        if (up)
            cc = fx - ddk1 * fdx - (dk - dk1) * z[k] * z[k] / ddk / ddk;
        else
            cc = fx - ddk * fdx - (dk1 - dk) * z[k1] * z[k1] / ddk1 / ddk1;
        aa = (ddk + ddk1) * fx - ddk * ddk1 * fdx;
        bb = ddk * ddk1 * fx;
        if (cc == 0) {
            if (aa == 0) {
                if (up)
                    aa = z[k] * z[k] + ddk1 * ddk1 * (gdx + hdx);
                else
                    aa = z[k1] * z[k1] + ddk * ddk * (gdx + hdx);
            }
            eta = bb / aa;
        } else {
            eta = sqrt(rabs(aa * aa - 4 * bb * cc));
            if (aa <= 0)
                eta = (aa - eta) / (2 * cc);
            else
                eta = (2 * bb) / (aa + eta);
        }
        if (fx * eta >= 0) eta = -fx / fdx;
        if (tau + eta > uppb || tau + eta < lowb) {
            if (fx < 0)
                eta = (uppb - tau) / 2;
            else
                eta = (lowb - tau) / 2;
        }
        tau += eta;
        x = (up ? dk : dk1) + tau;

        oldfx = fx;
        seq_eval(1, kk, dd, D, z, pinv, eta, &fx, &fdx, &gx, &gdx, &hx, &hdx, &er, true);
        bb = z[kk];
        aa = bb / D[kk];
        fdx += aa * aa;
        bb *= aa;
        fx += bb;
        er += 8 * (hx - gx) + 2 * pinv + 3 * rabs(bb) + rabs(tau) * fdx;

        cc = up ? -1 : 1;
        fixed = (cc * fx) > (rabs(oldfx) / 10);

        for (int i = 1; i < MAXITERS; ++i) {
            if (rabs(fx) <= tol * er) {
                converged = true;
                break;
            }
            lowb = (fx <= 0) ? fmax(lowb, tau) : lowb;
            uppb = (fx > 0) ? fmin(uppb, tau) : uppb;
            ddk = D[k];
            ddk1 = D[k1];
            if (fixed) {
                if (up)
                    cc = fx - ddk1 * fdx - (dk - dk1) * z[k] * z[k] / ddk / ddk;
                else
                    cc = fx - ddk * fdx - (dk1 - dk) * z[k1] * z[k1] / ddk1 / ddk1;
            } else {
                if (up)
                    gdx += aa * aa;
                else
                    hdx += aa * aa;
                cc = fx - ddk * gdx - ddk1 * hdx;
            }
            aa = (ddk + ddk1) * fx - ddk * ddk1 * fdx;
            bb = ddk * ddk1 * fx;
            if (cc == 0) {
                if (aa == 0) {
                    if (fixed) {
                        if (up)
                            aa = z[k] * z[k] + ddk1 * ddk1 * (gdx + hdx);
                        else
                            aa = z[k1] * z[k1] + ddk * ddk * (gdx + hdx);
                    } else
                        aa = ddk * ddk * gdx + ddk1 * ddk1 * hdx;
                }
                eta = bb / aa;
            } else {
                eta = sqrt(rabs(aa * aa - 4 * bb * cc));
                if (aa <= 0)
                    eta = (aa - eta) / (2 * cc);
                else
                    eta = (2 * bb) / (aa + eta);
            }
            if (fx * eta >= 0) eta = -fx / fdx;
            if (tau + eta > uppb || tau + eta < lowb) {
                if (fx < 0)
                    eta = (uppb - tau) / 2;
                else
                    eta = (lowb - tau) / 2;
            }
            tau += eta;
            x = (up ? dk : dk1) + tau;
            oldfx = fx;
            seq_eval(1, kk, dd, D, z, pinv, eta, &fx, &fdx, &gx, &gdx, &hx, &hdx, &er, true);
            bb = z[kk];
            aa = bb / D[kk];
            fdx += aa * aa;
            bb *= aa;
            fx += bb;
            er += 8 * (hx - gx) + 2 * pinv + 3 * rabs(bb) + rabs(tau) * fdx;
            if (fx * oldfx > 0 && rabs(fx) > rabs(oldfx) / 10) fixed = !fixed;
        }
    }
    *ev = x;
    return converged ? 0 : 1;
}

// seq_solve_ext: the last root of the secular equation.
template <class S> __device__ int seq_solve_ext(int dd, S *D, const S *z, S p, S *ev, S tol) {
    bool converged = false;
    S lowb, uppb, aa, bb, cc, x;
    S er, fx, fdx, gx, gdx, hx, hdx;
    S tau, eta;
    S dk, dkm1, ddk, ddkm1;
    int k = dd - 1;
    int km1 = dd - 2;

    dk = D[k];
    dkm1 = D[km1];
    x = dk + p / 2;
    S pinv = 1 / p;

    seq_eval(2, km1, dd, D, z, pinv, x, &cc, &fdx, &gx, &gdx, &hx, &hdx, &er, false);
    gdx = z[km1] * z[km1];
    hdx = z[k] * z[k];
    fx = cc + gdx / (dkm1 - x) - 2 * hdx * pinv;
    if (fx > 0) {
        lowb = 0;
        uppb = p / 2;
        tau = dk - dkm1;
        aa = -cc * tau + gdx + hdx;
        bb = hdx * tau;
        eta = sqrt(aa * aa + 4 * bb * cc);
        if (aa < 0)
            tau = 2 * bb / (eta - aa);
        else
            tau = (aa + eta) / (2 * cc);
    } else {
        lowb = p / 2;
        uppb = p;
        eta = gdx / (dk - dkm1 + p) + hdx / p;
        if (cc <= eta)
            tau = p;
        else {
            tau = dk - dkm1;
            aa = -cc * tau + gdx + hdx;
            bb = hdx * tau;
            eta = sqrt(aa * aa + 4 * bb * cc);
            if (aa < 0)
                tau = 2 * bb / (eta - aa);
            else
                tau = (aa + eta) / (2 * cc);
        }
    }
    x = dk + tau;

    seq_eval(0, km1, dd, D, z, pinv, dk, &fx, &fdx, &gx, &gdx, &hx, &hdx, &er, true);
    seq_eval(0, km1, dd, D, z, pinv, tau, &fx, &fdx, &gx, &gdx, &hx, &hdx, &er, true);
    er += rabs(tau) * (hdx + gdx) - 8 * (hx + gx) - hx + pinv;

    if (rabs(fx) <= tol * er)
        converged = true;
    else {
        lowb = (fx <= 0) ? fmax(lowb, tau) : lowb;
        uppb = (fx > 0) ? fmin(uppb, tau) : uppb;
        ddk = D[k];
        ddkm1 = D[km1];
        cc = rabs(fx - ddkm1 * gdx - ddk * hdx);
        aa = (ddk + ddkm1) * fx - ddk * ddkm1 * (gdx + hdx);
        bb = ddk * ddkm1 * fx;
        if (cc == 0) {
            eta = uppb - tau;
        } else {
            eta = sqrt(rabs(aa * aa - 4 * bb * cc));
            if (aa >= 0)
                eta = (aa + eta) / (2 * cc);
            else
                eta = (2 * bb) / (aa - eta);
        }
        if (fx * eta > 0) eta = -fx / (gdx + hdx);
        if (tau + eta > uppb || tau + eta < lowb) {
            if (fx < 0)
                eta = (uppb - tau) / 2;
            else
                eta = (lowb - tau) / 2;
        }
        tau += eta;
        x = dk + tau;
        seq_eval(0, km1, dd, D, z, pinv, eta, &fx, &fdx, &gx, &gdx, &hx, &hdx, &er, true);
        er += rabs(tau) * (hdx + gdx) - 8 * (hx + gx) - hx + pinv;

        for (int i = 1; i < MAXITERS; ++i) {
            if (rabs(fx) <= tol * er) {
                converged = true;
                break;
            }
            lowb = (fx <= 0) ? fmax(lowb, tau) : lowb;
            uppb = (fx > 0) ? fmin(uppb, tau) : uppb;
            ddk = D[k];
            ddkm1 = D[km1];
            cc = fx - ddkm1 * gdx - ddk * hdx;
            aa = (ddk + ddkm1) * fx - ddk * ddkm1 * (gdx + hdx);
            bb = ddk * ddkm1 * fx;
            eta = sqrt(rabs(aa * aa - 4 * bb * cc));
            if (aa >= 0)
                eta = (aa + eta) / (2 * cc);
            else
                eta = (2 * bb) / (aa - eta);
            if (fx * eta > 0) eta = -fx / (gdx + hdx);
            if (tau + eta > uppb || tau + eta < lowb) {
                if (fx < 0)
                    eta = (uppb - tau) / 2;
                else
                    eta = (lowb - tau) / 2;
            }
            tau += eta;
            x = dk + tau;
            seq_eval(0, km1, dd, D, z, pinv, eta, &fx, &fdx, &gx, &gdx, &hx, &hdx, &er, true);
            er += rabs(tau) * (hdx + gdx) - 8 * (hx + gx) - hx + pinv;
        }
    }
    *ev = x;
    return converged ? 0 : 1;
}

} // namespace roc
