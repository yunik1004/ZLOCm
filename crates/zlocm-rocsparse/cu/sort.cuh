// A stable least-significant-digit radix sort of (key, value) pairs on the device, as rocPRIM's radix_sort_pairs
// that rocSPARSE sorts with: equal keys keep their order. Each pass sorts by 4 bits of the 64-bit keys: every
// thread counts the digits of a tile of RS_TILE pairs (rs_hist), one block scans the counts digit by digit
// (scan_offsets_i64), and every thread moves its tile's pairs to their places in order (rs_scatter). The host
// launches ceil(bits / 4) passes, alternating between two pairs of arrays (sort.rs).
#pragma once
#include "common.cuh"

#define RS_TILE 256
#define RS_DIGITS 16

// hist[d * tiles + t]: the pairs of tile t whose digit at `shift` is d.
extern "C" __global__ void rs_hist(int64_t n, const uint64_t* keys, int32_t shift, int64_t tiles, int64_t* hist) {
    GRID_LOOP(t, tiles) {
        int64_t c[RS_DIGITS];
        for (int d = 0; d < RS_DIGITS; d++) c[d] = 0;
        const int64_t end = min(n, (t + 1) * RS_TILE);
        for (int64_t i = t * RS_TILE; i < end; i++) c[(keys[i] >> shift) & (RS_DIGITS - 1)]++;
        for (int d = 0; d < RS_DIGITS; d++) hist[d * tiles + t] = c[d];
    }
}

// Moves the pairs of each tile, in order, to the places `offs` (the scanned histogram) gives their digits.
extern "C" __global__ void rs_scatter(int64_t n, const uint64_t* keys, const int64_t* vals, uint64_t* keys_out,
                                      int64_t* vals_out, int32_t shift, int64_t tiles, const int64_t* offs) {
    GRID_LOOP(t, tiles) {
        int64_t o[RS_DIGITS];
        for (int d = 0; d < RS_DIGITS; d++) o[d] = offs[d * tiles + t];
        const int64_t end = min(n, (t + 1) * RS_TILE);
        for (int64_t i = t * RS_TILE; i < end; i++) {
            const uint64_t k = keys[i];
            const int64_t p = o[(k >> shift) & (RS_DIGITS - 1)]++;
            keys_out[p] = k;
            vals_out[p] = vals[i];
        }
    }
}

// vals[i] = i: the identity permutation the sorts carry along.
extern "C" __global__ void rs_iota(int64_t n, int64_t* vals) {
    GRID_LOOP(i, n) vals[i] = i;
}
