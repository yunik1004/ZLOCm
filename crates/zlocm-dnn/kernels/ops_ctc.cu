// What MIOpen's CTC loss needs around cuDNN's: the probabilities gathered into cuDNN's packed T, N, A layout with the
// blank label moved to 0 (and their logarithm when MIOpen is given probabilities, not activations), and cuDNN's
// gradient moved back (as the gradient with respect to the probabilities in that case).
#include "common.cuh"

// Class `a` of cuDNN's layout is class `a` of MIOpen's, but 0 and `blank` are swapped.
__device__ __forceinline__ int64_t swap_class(int64_t a, int blank) { return a == 0 ? blank : (a == blank ? 0 : a); }

extern "C" __global__ void ctc_in(Tensor p, const float* pp, float* out, int blank, int take_log) {
    const int64_t A = p.lens[2], N = p.lens[1];
    GRID_LOOP(i, p.numel()) {
        int64_t a = i % A, n = (i / A) % N, t = i / (A * N);
        float v = pp[t * p.strides[0] + n * p.strides[1] + swap_class(a, blank) * p.strides[2]];
        out[i] = take_log ? logf(v) : v;
    }
}

// Past an element's input length the gradient is 0.
extern "C" __global__ void ctc_out(Tensor g, float* gp, const float* in, Tensor p, const float* pp, int blank,
                                   int of_probs, const int* input_lengths) {
    const int64_t A = g.lens[2], N = g.lens[1];
    GRID_LOOP(i, g.numel()) {
        int64_t a = i % A, n = (i / A) % N, t = i / (A * N);
        float v = in[(t * N + n) * A + swap_class(a, blank)];
        if (t >= input_lengths[n]) {
            v = 0.f;
        } else if (of_probs) {
            float q = pp[t * p.strides[0] + n * p.strides[1] + a * p.strides[2]];
            v = (v - q) / q;
        }
        gp[t * g.strides[0] + n * g.strides[1] + a * g.strides[2]] = v;
    }
}
