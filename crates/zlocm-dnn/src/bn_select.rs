//! MIOpen 7.2.4's choice of spatial batch normalization kernels (`projects/miopen/src/include/miopen/batchnorm/
//! common_spatial.hpp`): the heuristic default of `BnFwdTrainingSpatial` and `BnBwdTrainingSpatial`
//! (`PerformanceConfigBn*::HeuristicInit`, forward_spatial.cpp:70-99, backward_spatial.cpp:71-101), the first of
//! the kernel ids it lists. MIOpen 7.2.4 ships no tuned batch normalization configurations (no perf-db entries), so
//! the default is what runs unless a user tunes; tuning is not done here.

/// A kernel id: `Variant<v>-<vector size>` (spatial single, one work-group per channel) or
/// `Variant2-<vector size>-<x>-<y>-<z>-<n elements>` (spatial multiple).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kid {
    Single(u32),
    Multiple { vec: usize, xl: usize, yl: usize, zl: usize, nelem: usize },
}

/// What the heuristics read of a problem: lengths (5 dimensions reshaped to 4), layout, data type (float, half or
/// else bfloat16; parameters are float), direction and `0.6 * compute units` (`min_workgroups`,
/// batchnormocl.cpp:134, 387).
#[derive(Clone, Copy, Debug)]
pub struct Problem {
    pub n: usize,
    pub c: usize,
    pub hw: usize,
    pub nhwc: bool,
    pub float: bool,
    pub half: bool,
    pub backward: bool,
    pub min_wg: usize,
}

/// `size_t{1 << int(std::ceil(std::log2(v)))}`, 1 for 0 (x86 masks the shift count of `1 << INT_MIN` to 0).
fn pow2_ceil(v: usize) -> usize {
    if v == 0 { 1 } else { v.next_power_of_two() }
}

impl Problem {
    /// `UseMultiple` (common_spatial.hpp:115-149).
    fn use_multiple(&self) -> bool {
        let (n, hw, nhw) = (self.n, self.hw, self.n * self.hw);
        let mix = !self.float;
        let big = 32 * 1024 * 1024;
        if self.nhwc {
            return true;
        }
        if self.backward {
            (nhw >= big || hw <= 1024) && (nhw >= big || hw <= 512) && hw > 512
        } else {
            (n >= 3
                && hw > 512
                && (nhw >= 33554432 || hw <= 1024)
                && (n < 256 || hw <= 60 || !mix)
                && (!mix || hw <= 512))
                || (n > 768 && hw > 150)
        }
    }

    /// `DefaultConfigSpatialSingle` (common_spatial.hpp:236-360).
    fn single(&self, out: &mut Vec<Kid>) {
        let (n, hw, nhw) = (self.n, self.hw, self.n * self.hw);
        let mix = !self.float;
        let s = Kid::Single;
        if self.nhwc {
            out.push(s(1));
            return;
        }
        let pick: &[u32] = if self.backward {
            // This bfpmixparm is half only (common_spatial.hpp:245-248).
            if (hw < 200 && hw > 60 && self.half) || (nhw < 32 * 1024 * 1024 && hw > 1024) {
                &[1]
            } else if nhw < 32 * 1024 * 1024 && hw > 512 {
                if n >= 32 { &[1] } else { &[3, 1] }
            } else if hw <= 512 {
                if n > 64 && hw > 160 { &[3, 1] } else { &[0, 1] }
            } else {
                &[1]
            }
        } else if hw > 512 && hw <= 1024 && n < 32 {
            &[3, 1]
        } else if (nhw < 33554432 && hw > 1024) || (n >= 256 && hw > 60 && mix) || (hw > 512 && mix) {
            if hw <= 512 { &[1, 0] } else { &[1] }
        } else if hw <= 512 {
            &[0, 1]
        } else {
            &[1]
        };
        out.extend(pick.iter().map(|&v| s(v)));
    }

    /// `GetLocalConfigNHWC` (common_spatial.hpp:41-74): x and y local sizes, left as they are where the loop does
    /// not run.
    fn local_nhwc(&self, vec: usize, xl: &mut usize, yl: &mut usize) {
        let limit = if vec > 1 { if self.float { 16 } else { 32 } } else { 64 };
        let mut max_local = 1024 / vec;
        let mut nwg = 0;
        while nwg < self.min_wg && max_local >= limit && max_local > 64 {
            *xl = pow2_ceil(self.c / vec).min(limit);
            *yl = max_local / *xl;
            nwg = (self.c / vec).div_ceil(*xl) * self.hw.div_ceil(*yl);
            max_local >>= 1;
        }
    }

    /// `GetSpatialMultipleConfig` (common_spatial.hpp:79-111).
    fn multiple_config(&self, vec: usize, xl: &mut usize, yl: &mut usize) {
        if self.nhwc {
            if !self.c.is_multiple_of(vec) {
                return;
            }
            self.local_nhwc(vec, xl, yl);
        } else {
            if !self.hw.is_multiple_of(vec) {
                return;
            }
            *xl = 1;
            *yl = 1024;
            if *yl > self.hw / vec {
                *yl = 64.max(pow2_ceil(self.hw / vec));
            }
        }
    }

    /// `IsSpatialMultipleApplicable` (common_spatial.hpp:364-437).
    pub fn multiple_applicable(&self, vec: usize, stash: usize, yl: usize, zl: usize, nelem: usize) -> bool {
        let reference = if self.nhwc { self.c } else { self.hw };
        if !reference.is_multiple_of(vec) || yl == 0 {
            return false;
        }
        let stash = stash * if self.float { 1 } else { 2 };
        let last_y = if self.hw.is_multiple_of(yl) { yl } else { self.hw % yl };
        let zn = zl * nelem;
        let last_z = if self.n.is_multiple_of(zn) { zn } else { self.n % zn };
        if self.nhwc && !self.float && !self.c.is_multiple_of(2) && last_z < stash {
            return false;
        }
        !(last_y < stash && last_z < stash)
    }

    /// `GetHeuristicsConfigTuningNHWC` (common_spatial.hpp:440-552): vector size and x local size.
    fn tuning_nhwc(&self) -> (usize, usize) {
        let (n, c, hw) = (self.n, self.c, self.hw);
        let (mut vec, mut xl) = (1, 64);
        if c != pow2_ceil(c) {
            let mut max_mod = 0;
            let mut vs = 8;
            while vs > 1 {
                let mut x = 64;
                while x > 8 {
                    let xp = pow2_ceil(c / vs).min(x);
                    let m = c % (xp * vs);
                    if m == 0 {
                        (vec, xl) = (vs, xp);
                        break;
                    } else if m > max_mod {
                        (vec, xl, max_mod) = (vs, xp, m);
                    }
                    x >>= 1;
                }
                vs >>= 1;
            }
            return (vec, xl);
        }
        (vec, xl) = if !self.backward {
            match c {
                0..=64 => (2, 32),
                128 => (2, if hw >= 4096 { 64 } else { 32 }),
                256 => (if hw >= 1024 { 8 } else { 2 }, if hw >= 1024 { 32 } else { 64 }),
                512 => (if hw >= 256 { 8 } else { 2 }, if hw >= 256 { 32 } else { 64 }),
                1024 => (if n > 64 || hw > 64 { 8 } else { 2 }, 32),
                _ => (if n > 64 || hw > 64 { 8 } else { 4 }, if hw >= 256 { 64 } else { 32 }),
            }
        } else {
            match c {
                0..=64 => (2, 32),
                128 => (2, if hw >= 64 { 64 } else { 32 }),
                256 if n < 64 => (if hw > 4096 { 8 } else { 2 }, if hw <= 4096 { 64 } else { 32 }),
                256 => (if hw >= 1024 { 8 } else { 2 }, if hw < 1024 { 64 } else { 32 }),
                512 if n < 64 => (if hw >= 4096 { 8 } else { 2 }, if hw >= 4096 { 32 } else { 64 }),
                512 => (if hw >= 256 { 8 } else { 2 }, if hw > 256 { 32 } else { 64 }),
                1024 if n < 64 => (if hw <= 1024 { 2 } else { 8 }, if hw <= 1024 { 64 } else { 32 }),
                1024 => (if hw <= 256 { 4 } else { 8 }, if hw <= 256 { 64 } else { 32 }),
                _ => (if hw <= 64 { 4 } else { 8 }, 64),
            }
        };
        (vec, pow2_ceil(c / vec).min(xl))
    }

    /// `DefaultConfigSpatialMultiple` (common_spatial.hpp:563-774).
    fn multiple(&self, stash: usize, out: &mut Vec<Kid>) {
        let (n, c, hw) = (self.n, self.c, self.hw);
        let (mut xd, mut yd, mut vd, zd, nd) = (0, 0, 4, 1, n);
        let m = |vec, xl, yl, zl, nelem| Kid::Multiple { vec, xl, yl, zl, nelem };
        if !self.nhwc {
            while vd > 0 {
                self.multiple_config(vd, &mut xd, &mut yd);
                if self.multiple_applicable(vd, stash, yd, zd, nd) {
                    out.push(m(vd, xd, yd, zd, nd));
                }
                vd >>= 1;
            }
            return;
        }
        self.multiple_config(vd, &mut xd, &mut yd);
        if self.multiple_applicable(vd, stash, yd, zd, nd) {
            out.push(m(vd, xd, yd, zd, nd));
        } else {
            vd = 1;
            self.multiple_config(vd, &mut xd, &mut yd);
            if self.multiple_applicable(1, stash, yd, zd, nd) {
                out.push(m(vd, xd, yd, zd, nd));
            }
        }
        if c <= 4 {
            return;
        }
        let (mut vec, mut xl) = self.tuning_nhwc();
        while !c.is_multiple_of(vec) {
            vec >>= 1;
        }
        if vec == 1 {
            xl = pow2_ceil(c / vec).min(64);
        }
        let mut max_locals = vec![1024 / (1 << (vec / 8))];
        if vec > 1 {
            max_locals.push(1024 / vec);
        }
        let mut zls = vec![1];
        if n >= 10 {
            zls.push(2);
        }
        for &max_local in &max_locals {
            for &zl in &zls {
                let yl = max_local / xl / zl;
                let skip = if !self.backward || hw > 16384 { !(8..=32).contains(&yl) } else { yl > 16 };
                if skip {
                    continue;
                }
                let mut nelems = vec![n / zl];
                if n / zl > 64 {
                    nelems.push(32);
                }
                for &nelem in &nelems {
                    if nelem == 0 || !n.is_multiple_of(nelem) {
                        continue;
                    }
                    let xg = (c / vec).div_ceil(xl);
                    let yg = hw.div_ceil(yl);
                    let zg = (n / nelem).div_ceil(zl);
                    if hw > 64 && xg * yg * zg < self.min_wg {
                        continue;
                    }
                    if (vec, xl, yl, zl, nelem) == (vd, xd, yd, zd, nd) {
                        continue;
                    }
                    if self.multiple_applicable(vec, stash, yl, zl, nelem) {
                        out.push(m(vec, xl, yl, zl, nelem));
                    }
                }
            }
        }
    }

    /// The default kernel: the first of `HeuristicInit`'s list; `stash` is 2 values for the forward direction, 4
    /// (2 with saved statistics) for the backward one.
    pub fn default_kid(&self, stash: usize) -> Kid {
        let mut v = Vec::new();
        if self.use_multiple() {
            self.multiple(stash, &mut v);
            if (v.len() < 2 && self.nhwc) || !self.nhwc {
                self.single(&mut v);
            }
        } else {
            self.single(&mut v);
            if v.len() < 2 {
                self.multiple(stash, &mut v);
            }
        }
        v[0]
    }

    /// `GetStashMethod` (common_spatial.hpp:152-179).
    pub fn stash_method(&self, stash: usize, yl: usize, zl: usize, nelem: usize) -> i32 {
        let stash = stash * if self.float { 1 } else { 2 };
        let last_y = if self.hw.is_multiple_of(yl) { yl } else { self.hw % yl };
        let zn = zl * nelem;
        let last_z = if self.n.is_multiple_of(zn) { zn } else { self.n % zn };
        let mut method = 0;
        if last_y < stash && last_z >= stash {
            method = 1;
        }
        if self.nhwc && !self.float && !self.c.is_multiple_of(2) && last_z >= stash {
            method = 2;
        }
        method
    }
}
