//! Matrix instructions (MFMA), computed with fused multiply-adds. An MFMA multiplies matrices spread over the 64
//! lanes of a wave: each lane holds pieces of A, B and C in its registers, by layouts that AMD's matrix instruction
//! calculator gives (`Shape::input`, `Shape::output`, transcribed from it). Each thread here holds two lanes; for
//! each output element it holds, it fetches the A row and the B column elements it needs from the lanes holding
//! them (`shfl.sync`, each register and lane pattern fetched once) and accumulates their products onto C in k order,
//! in f32 (f32, f16, bf16 and 8-bit float inputs), i32 (i8, four products at a time) or f64.

use super::{Ty, scalar, src32, src64, swmmac};
use crate::{Em, Result, unsupported};
use std::collections::HashMap;
use std::fmt::Write;
use zlocm_isa::gfx9::{Inst, Operand};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Elem {
    F32,
    F16,
    Bf16,
    I8,
    /// GFX12's 4-bit integers (`iu4`), signed or not by NEG as `iu8`.
    I4,
    F64,
    /// OCP 8-bit floats: E4M3 (`fp8`) and E5M2 (`bf8`).
    Fp8,
    Bf8,
    /// OCP 6-bit floats E2M3 and E3M2, and the 4-bit E2M1: `f8f6f4` operands.
    Fp6,
    Bf6,
    Fp4,
}

impl Elem {
    fn parse(s: &str) -> Option<Elem> {
        Some(match s {
            "f32" => Elem::F32,
            "f16" => Elem::F16,
            "bf16" => Elem::Bf16,
            "i8" => Elem::I8,
            "f64" => Elem::F64,
            "fp8" => Elem::Fp8,
            "bf8" => Elem::Bf8,
            _ => return None,
        })
    }
    fn bits(self) -> u32 {
        match self {
            Elem::F32 => 32,
            Elem::F16 | Elem::Bf16 => 16,
            Elem::I8 | Elem::Fp8 | Elem::Bf8 => 8,
            Elem::Fp6 | Elem::Bf6 => 6,
            Elem::Fp4 | Elem::I4 => 4,
            Elem::F64 => 64,
        }
    }
}

/// What an MFMA computes: `blocks` independent products of an `m` x `k` A and a `k` x `n` B, onto C.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Shape {
    pub m: u32,
    pub n: u32,
    pub k: u32,
    pub blocks: u32,
    pub a: Elem,
    pub b: Elem,
    /// The accumulator: F32, I8 for i32, or F64.
    pub out: Elem,
}

/// The element format code of an `f8f6f4` MFMA's CBSZ (A) or BLGP (B) field.
pub(crate) fn format(code: u8) -> Option<Elem> {
    Some(match code {
        0 => Elem::Fp8,
        1 => Elem::Bf8,
        2 => Elem::Fp6,
        3 => Elem::Bf6,
        4 => Elem::Fp4,
        _ => return None,
    })
}

/// The shape of an MFMA: `v_mfma_<out>_<m>x<n>x<k>[_<blocks>b]_<in>[_<in of B>]`, or gfx950's
/// `v_mfma_f32_<m>x<n>x<k>_f8f6f4`, whose formats are the CBSZ and BLGP fields (`cbsz`, `blgp`).
pub(crate) fn shape_of(name: &str, cbsz: u8, blgp: u8) -> Option<Shape> {
    let name = &name.replacen("v_mfma_scale_", "v_mfma_", 1);
    if let Some(dims) = name.strip_prefix("v_mfma_f32_").and_then(|r| r.strip_suffix("_f8f6f4")) {
        let dims: Vec<u32> = dims.split('x').map(|d| d.parse().ok()).collect::<Option<_>>()?;
        let [m, n, k] = dims[..] else { return None };
        return Some(Shape { m, n, k, blocks: 1, a: format(cbsz)?, b: format(blgp)?, out: Elem::F32 });
    }
    shape(name)
}

/// The shape of `v_mfma_<out>_<m>x<n>x<k>[_<blocks>b]_<in>[_<in of B>]`; `None` for the others.
pub(crate) fn shape(name: &str) -> Option<Shape> {
    let rest = name.strip_prefix("v_mfma_")?;
    let (out, rest) = rest.split_once('_')?;
    let out = match out {
        "f32" => Elem::F32,
        "i32" => Elem::I8,
        "f64" => Elem::F64,
        _ => return None,
    };
    let (dims, mut rest) = rest.split_once('_')?;
    let dims: Vec<u32> = dims.split('x').map(|d| d.parse().ok()).collect::<Option<_>>()?;
    let [m, n, k] = dims[..] else { return None };
    let mut blocks = 1;
    if let Some((b, r)) = rest.split_once('_')
        && let Some(b) = b.strip_suffix('b').and_then(|b| b.parse().ok())
    {
        (blocks, rest) = (b, r);
    }
    let (a, b) = match rest.split_once('_') {
        Some((a, b)) => (Elem::parse(a)?, Elem::parse(b)?),
        None => (Elem::parse(rest)?, Elem::parse(rest)?),
    };
    Some(Shape { m, n, k, blocks, a, b, out })
}

impl Shape {
    /// The lane holding A[i][k] of block `b` (`outer` = m), or B[k][j] (`outer` = n, `i` = j), and which element of
    /// that lane's operand it is.
    pub(crate) fn input(&self, outer: u32, i: u32, k: u32, b: u32) -> (u32, u32) {
        let per_lane = self.k / (64 / (outer * self.blocks));
        (b * outer + k / per_lane * outer * self.blocks + i, k % per_lane)
    }

    /// As `input`, for an element of `elem`: a lane holding 256 bits of it (an `f8f6f4` MFMA's 8-bit floats) holds
    /// them in 128-bit chunks, the lanes' chunks in turn along k (in `v_mfma_f32_32x32x64_f8f6f4`, lanes 0-31 hold
    /// k 0-15 and 32-47, lanes 32-63 k 16-31 and 48-63).
    pub(crate) fn input_of(&self, outer: u32, i: u32, k: u32, b: u32, elem: Elem) -> (u32, u32) {
        let groups = 64 / (outer * self.blocks);
        if self.k / groups * elem.bits() != 256 {
            return self.input(outer, i, k, b);
        }
        let chunk = 128 / elem.bits();
        let (c, g, j) = (k / (chunk * groups), k / chunk % groups, k % chunk);
        (b * outer + g * outer * self.blocks + i, c * chunk + j)
    }

    /// The lane holding D[i][j] of block `b`, and which element of that lane's result it is.
    pub(crate) fn output(&self, i: u32, j: u32, b: u32) -> (u32, u32) {
        let (m, n) = (self.m, self.n);
        let rows_per_reg = 64 / n;
        let height = if self.out == Elem::F64 { 1 } else { 4 };
        let blocks_per_reg = 64u32.div_ceil(n * m / height);
        let element = b * (m * n / 64) + i / (height * rows_per_reg) * height + i % height;
        let lane = (b % blocks_per_reg) * n + (i / height) % rows_per_reg * blocks_per_reg * n + j;
        (lane, element)
    }

    pub(crate) fn outputs_per_lane(&self) -> u32 {
        self.m * self.n * self.blocks / 64
    }
}

/// The A block that block `b` reads: CBSZ broadcasts block ABID of each group of 2^CBSZ blocks.
pub(crate) fn a_block(b: u32, cbsz: u8, abid: u8) -> u32 {
    let group = 1 << cbsz;
    b / group * group + abid as u32
}

/// The lane B is read from instead of `lane`, by the BLGP pattern.
pub(crate) fn b_lane(lane: u32, blgp: u8) -> u32 {
    match blgp {
        1 => lane % 32,
        2 if lane < 32 => lane + 32,
        3 => (lane + 16) % 64,
        4 => lane % 16,
        5 => lane % 16 + 16,
        6 => lane % 16 + 32,
        7 => lane % 16 + 48,
        _ => lane,
    }
}

/// Where a thread fetches from: the source index (0-31), and the half the source lanes are all in or else the
/// whole lane number (0-63) the half is told by.
#[derive(Clone)]
struct Index {
    low: String,
    half: std::result::Result<usize, String>,
}

/// Values fetched from other lanes, and their conversions, made once per instruction.
#[derive(Default)]
struct Fetches {
    regs: HashMap<(u16, [u32; 32]), String>,
    index: HashMap<[u32; 32], Index>,
    values: HashMap<(String, u32, Elem), String>,
    /// E8M0 scales as f32 by the register they are in, and values times them.
    scales: HashMap<String, String>,
    scaled: HashMap<(String, String), String>,
}

impl Fetches {
    /// Register `reg` of the lane `lanes[t]` names for each thread `t`'s lane.
    fn reg(&mut self, em: &mut Em, reg: u16, lanes: [u32; 32]) -> Result<String> {
        if let Some(v) = self.regs.get(&(reg, lanes)) {
            return Ok(v.clone());
        }
        let half = lanes[0] / 32;
        let v = if (0..32).all(|t| lanes[t as usize] == t + 32 * half) {
            em.v(reg, half as usize)
        } else {
            let Index { low, half } = self.index(em, lanes)?;
            let v = em.t();
            match half {
                Ok(h) => {
                    let src = em.v(reg, h);
                    em.line(format!("shfl.sync.idx.b32 {v}, {src}, {low}, 31, -1"));
                }
                Err(full) => {
                    let (lo, hi, w, p) = (em.v(reg, 0), em.v(reg, 1), em.t(), em.p());
                    em.line(format!(
                        "shfl.sync.idx.b32 {v}, {lo}, {low}, 31, -1; shfl.sync.idx.b32 {w}, {hi}, {low}, 31, -1"
                    ));
                    em.line(format!("setp.ge.u32 {p}, {full}, 32; selp.b32 {v}, {w}, {v}, {p}"));
                }
            }
            v
        };
        self.regs.insert((reg, lanes), v.clone());
        Ok(v)
    }

    /// Where `lanes` are, as an immediate or registers computed from `%lane`.
    fn index(&mut self, em: &mut Em, lanes: [u32; 32]) -> Result<Index> {
        if let Some(i) = self.index.get(&lanes) {
            return Ok(i.clone());
        }
        let half = lanes[0] / 32;
        let constant_half = lanes.iter().all(|l| l / 32 == half).then_some(half as usize);
        let r = if lanes.iter().all(|&l| l == lanes[0]) {
            Index { low: (lanes[0] % 32).to_string(), half: Ok(half as usize) }
        } else {
            // lanes[t] = c + sum of t's bits weighted (mod 64): what lane formulas made of shifts and masks are.
            let c = lanes[0];
            let w: Vec<u32> = (0..5).map(|k| (lanes[1 << k] + 64 - c) % 64).collect();
            let fits = (0..32u32).all(|t| {
                (c + (0..5).filter(|k| t >> k & 1 == 1).map(|k| w[k as usize]).sum::<u32>()) % 64 == lanes[t as usize]
            });
            if !fits {
                return unsupported("matrix instruction lane pattern");
            }
            let (i, b) = (em.t(), em.t());
            em.line(format!("mov.u32 {i}, {c}"));
            let mut k = 0;
            while k < 5 {
                if w[k] == 0 {
                    k += 1;
                    continue;
                }
                // A run of bits weighted as one field.
                let mut len = 1;
                while k + len < 5 && w[k + len] == (w[k] << len) % 64 {
                    len += 1;
                }
                em.line(format!("bfe.u32 {b}, %lane, {k}, {len}; mad.lo.u32 {i}, {b}, {}, {i}", w[k]));
                k += len;
            }
            em.line(format!("and.b32 {i}, {i}, 63; and.b32 {b}, {i}, 31"));
            Index { low: b, half: constant_half.ok_or(i) }
        };
        self.index.insert(lanes, r.clone());
        Ok(r)
    }

    /// `element`, made once per register, element and type: an f16's register gives both its halves.
    fn value(&mut self, em: &mut Em, v: &str, sub: u32, elem: Elem) -> String {
        let key = (v.to_string(), sub, elem);
        if let Some(x) = self.values.get(&key) {
            return x.clone();
        }
        if elem == Elem::F16 {
            let (lo, hi) = f16_halves(em, v);
            self.values.insert((v.to_string(), 0, elem), lo.clone());
            self.values.insert((v.to_string(), 16, elem), hi.clone());
            return if sub == 0 { lo } else { hi };
        }
        let x = element(em, v, sub, elem);
        self.values.insert(key, x.clone());
        x
    }

    /// `x` times the E8M0 scale in byte `byte` of `w`: 2^(e - 127), NaN for 255.
    fn scale(&mut self, em: &mut Em, x: &str, w: &str, byte: u8) -> String {
        let key = format!("{w}.{byte}");
        let s = match self.scales.get(&key) {
            Some(s) => s.clone(),
            None => {
                let (s, e, p) = (em.t(), em.t(), em.p());
                em.line(format!("bfe.u32 {e}, {w}, {}, 8", 8 * byte));
                e8m0(em, &s, &e, &p);
                self.scales.insert(key, s.clone());
                s
            }
        };
        let k = (x.to_string(), s.clone());
        if let Some(v) = self.scaled.get(&k) {
            return v.clone();
        }
        let v = em.t();
        em.line(format!("mul.rn.f32 {v}, {x}, {s}"));
        self.scaled.insert(k, v.clone());
        v
    }
}

/// The two halves of the f16 pair in `v` as f32s.
fn f16_halves(em: &mut Em, v: &str) -> (String, String) {
    let (lo, hi) = (em.t(), em.t());
    em.line(format!("{{ .reg .b16 %l, %h; mov.b32 {{%l, %h}}, {v}; cvt.f32.f16 {lo}, %l; cvt.f32.f16 {hi}, %h; }}"));
    (lo, hi)
}

/// `x` = the E8M0 scale `e` as an f32 (2^(e - 127), NaN for 255), through the predicate `p`.
fn e8m0(em: &mut Em, x: &str, e: &str, p: &str) {
    em.line(format!("shl.b32 {x}, {e}, 23"));
    em.line(format!("setp.eq.u32 {p}, {e}, 0; selp.b32 {x}, 0x00400000, {x}, {p}"));
    em.line(format!("setp.eq.u32 {p}, {e}, 255; selp.b32 {x}, 0x7FC00000, {x}, {p}"));
}

/// Element `sub` (in bits) of the register `v` as an f32 (f64 and i8 are handled by their callers).
pub(super) fn element(em: &mut Em, v: &str, sub: u32, elem: Elem) -> String {
    match elem {
        Elem::F32 | Elem::F64 | Elem::I8 | Elem::I4 => v.to_string(),
        Elem::F16 => {
            let (lo, hi) = f16_halves(em, v);
            if sub == 0 { lo } else { hi }
        }
        Elem::Bf16 => {
            let x = em.t();
            if sub == 0 {
                em.line(format!("shl.b32 {x}, {v}, 16"));
            } else {
                em.line(format!("and.b32 {x}, {v}, 0xFFFF0000"));
            }
            x
        }
        Elem::Fp8 | Elem::Bf8 => {
            // The magnitude bits, shifted to f32's exponent and scaled by the bias difference, are the value
            // (subnormals included); all-ones magnitudes are NaN (E4M3) or infinity and NaN (E5M2).
            let (x, m, s, p) = (em.t(), em.t(), em.t(), em.p());
            em.line(format!("bfe.u32 {m}, {v}, {sub}, 7; bfe.u32 {s}, {v}, {}, 1; shl.b32 {s}, {s}, 31", sub + 7));
            if elem == Elem::Fp8 {
                em.line(format!("shl.b32 {x}, {m}, 20; mul.rn.f32 {x}, {x}, 0f7B800000"));
                em.line(format!("setp.eq.u32 {p}, {m}, 0x7F; selp.b32 {x}, 0x7FC00000, {x}, {p}"));
            } else {
                em.line(format!("shl.b32 {x}, {m}, 21; mul.rn.f32 {x}, {x}, 0f77800000"));
                em.line(format!("setp.eq.u32 {p}, {m}, 0x7C; selp.b32 {x}, 0x7F800000, {x}, {p}"));
                em.line(format!("setp.gt.u32 {p}, {m}, 0x7C; selp.b32 {x}, 0x7FC00000, {x}, {p}"));
            }
            em.line(format!("or.b32 {x}, {x}, {s}"));
            x
        }
        Elem::Fp6 | Elem::Bf6 | Elem::Fp4 => {
            // As the 8-bit floats: magnitude bits to f32's exponent, times 2^(127 - bias). No infinities or
            // NaNs.
            let (bits, shift, scale) = match elem {
                Elem::Fp6 => (5, 20, "0f7E800000"),
                Elem::Bf6 => (5, 21, "0f7D800000"),
                _ => (3, 22, "0f7E800000"),
            };
            let (x, m, s) = (em.t(), em.t(), em.t());
            em.line(format!(
                "bfe.u32 {m}, {v}, {sub}, {bits}; bfe.u32 {s}, {v}, {}, 1; shl.b32 {s}, {s}, 31",
                sub + bits
            ));
            em.line(format!("shl.b32 {x}, {m}, {shift}; mul.rn.f32 {x}, {x}, {scale}; or.b32 {x}, {x}, {s}"));
            x
        }
    }
}

/// For an MFMA of shape `s`, the (block, row, column) of D that each thread's lane of half `h` holds as its result
/// element `e`.
fn output_coords(s: &Shape) -> impl Fn(u32, u32) -> [(u32, u32, u32); 32] {
    let outs = s.outputs_per_lane();
    let mut at = vec![(0, 0, 0); (64 * outs) as usize];
    for blk in 0..s.blocks {
        for r in 0..s.m {
            for c in 0..s.n {
                let (lane, e) = s.output(r, c, blk);
                at[(lane * outs + e) as usize] = (blk, r, c);
            }
        }
    }
    move |h, e| std::array::from_fn(|t| at[((t as u32 + 32 * h) * outs + e) as usize])
}

/// The lanes `place` gives each thread's output (lane, element), and the element, which must be the same for all.
fn agreeing(place: impl Fn(usize) -> (u32, u32)) -> Result<([u32; 32], u32)> {
    let mut lanes = [0; 32];
    let mut element = None;
    for (t, lane) in lanes.iter_mut().enumerate() {
        let (l, el) = place(t);
        if element.is_some_and(|x| x != el) {
            return unsupported("matrix instruction element pattern");
        }
        (*lane, element) = (l, Some(el));
    }
    Ok((lanes, element.unwrap()))
}

/// An MFMA; gfx950's scaled ones (`v_mfma_scale_*_f8f6f4`) multiply each element of A and B by the E8M0 scale
/// of its block of 32 along k: block b of row (or column) i is lane i + m (or n) x b's, in the scale operand's byte
/// the prefix names.
pub(super) fn mfma(em: &mut Em, i: &Inst) -> Result<()> {
    let scaled_formats = i.name.ends_with("_f8f6f4");
    let scales = i.mods.scale;
    let Some(s) = shape_of(i.name, i.mods.cbsz, i.mods.blgp) else { return unsupported("matrix instruction") };
    // In f8f6f4 forms CBSZ and BLGP are formats: no broadcast, no B lane pattern. ABID counts only with a nonzero
    // CBSZ; f64 forms ignore both and take BLGP as the negation of A, B and C (CDNA 4 ISA, 7.1.6 and 13.3).
    let f64_neg = if s.out == Elem::F64 { i.mods.blgp } else { 0 };
    let (cbsz, abid, blgp) = match (scaled_formats || s.out == Elem::F64, i.mods.cbsz) {
        (true, _) => (0, 0, 0),
        (false, 0) => (0, 0, i.mods.blgp),
        (false, c) => (c, i.mods.abid, i.mods.blgp),
    };
    let (Operand::V(a), Operand::V(b), Operand::V(d)) = (i.src[0], i.src[1], i.dst) else {
        return unsupported("matrix instruction operands");
    };
    let outs = s.outputs_per_lane();
    let at = output_coords(&s);
    let mut f = Fetches::default();
    let mut results = Vec::new();
    // MODE: f32 sources flushed by its f32 input-denormal control (CDNA 4 ISA 7.4: "V_MFMA_F32_*_F32 instructions
    // ... honor the denormal-handling flags in MODE"; C, D and smaller formats never flushed); FP16_OVFL clamps.
    let flush = if s.a == Elem::F32 { scalar::mode_is(em, 0x10, 0) } else { "0".into() };
    let ovfl = Overflow::new(em, s.out);
    for h in 0..2u32 {
        for e in 0..outs {
            let coords = at(h, e);
            let acc = em.d();
            let acc32 = em.t();
            match s.out {
                Elem::F64 => {
                    let c = match i.src[2] {
                        Operand::V(c) => src64(em, Operand::V(c + 2 * e as u16), h as usize, Ty::F64)?,
                        o => src64(em, o, h as usize, Ty::F64)?,
                    };
                    em.line(format!("mov.b64 {acc}, {c}"));
                    if f64_neg & 4 != 0 {
                        em.line(format!("neg.f64 {acc}, {acc}"));
                    }
                }
                _ => {
                    let ty = if s.out == Elem::I8 { Ty::B32 } else { Ty::F32 };
                    let c = match i.src[2] {
                        Operand::V(c) => src32(em, Operand::V(c + e as u16), h as usize, ty)?,
                        o => src32(em, o, h as usize, ty)?,
                    };
                    em.line(format!("mov.b32 {acc32}, {c}"));
                }
            }
            let mut inf = ovfl.start(em, &acc32);
            let step = if s.out == Elem::I8 { 4 } else { 1 };
            for k in (0..s.k).step_by(step) {
                // Where A[i][k] and B[k][j] are for each thread's output.
                let sources = |outer: u32, base: u16, elem: Elem, f: &mut Fetches, em: &mut Em, b_side: bool| {
                    let (lanes, element) = agreeing(|t| {
                        let (blk, r, c) = coords[t];
                        if b_side {
                            let (l, el) = s.input_of(outer, c, k, blk, elem);
                            (b_lane(l, blgp), el)
                        } else {
                            s.input_of(outer, r, k, a_block(blk, cbsz, abid), elem)
                        }
                    })?;
                    let bit = element * elem.bits();
                    let reg = base + (bit / 32) as u16;
                    if elem == Elem::F64 {
                        let (lo, hi, x) = (f.reg(em, reg, lanes)?, f.reg(em, reg + 1, lanes)?, em.d());
                        em.line(format!("mov.b64 {x}, {{{lo}, {hi}}}"));
                        if f64_neg >> b_side as u8 & 1 != 0 {
                            em.line(format!("neg.f64 {x}, {x}"));
                        }
                        return Ok(x);
                    }
                    let v = f.reg(em, reg, lanes)?;
                    let x = if bit % 32 + elem.bits() > 32 {
                        // A 6-bit element across two registers.
                        let (hi, x) = (f.reg(em, reg + 1, lanes)?, em.t());
                        em.line(format!("shf.r.wrap.b32 {x}, {v}, {hi}, {}", bit % 32));
                        f.value(em, &x, 0, elem)
                    } else {
                        f.value(em, &v, bit % 32, elem)
                    };
                    let Some(sc) = scales else { return Ok(x) };
                    let (reg, byte) = if b_side { (sc.b, sc.b_byte) } else { (sc.a, sc.a_byte) };
                    // The scale of block k / 32 of row (column) i is lane i + outer x (k / 32)'s.
                    let w = match reg {
                        Operand::V(r) => {
                            let lanes = std::array::from_fn(|t| {
                                let (_, r, c) = coords[t];
                                (if b_side { c } else { r }) + outer * (k / 32)
                            });
                            f.reg(em, r, lanes)?
                        }
                        o => src32(em, o, 0, Ty::B32)?,
                    };
                    Ok(f.scale(em, &x, &w, byte))
                };
                let x = sources(s.m, a, s.a, &mut f, em, false)?;
                let x = flush_f32(em, &flush, x);
                let y = sources(s.n, b, s.b, &mut f, em, true)?;
                let y = flush_f32(em, &flush, y);
                match s.out {
                    Elem::F64 => em.line(format!("fma.rn.f64 {acc}, {x}, {y}, {acc}")),
                    Elem::I8 => em.line(format!("dp4a.s32.s32 {acc32}, {x}, {y}, {acc32}")),
                    _ => {
                        ovfl.sources(em, &mut inf, &[&x, &y]);
                        em.line(format!("fma.rn.f32 {acc32}, {x}, {y}, {acc32}"));
                    }
                }
            }
            ovfl.finish(em, &acc32, inf);
            results.push((h, e, if s.out == Elem::F64 { acc } else { acc32 }));
        }
    }
    // Written after every lane read its sources: D may overlap A, B or C.
    let ex = every_lane(em);
    for (h, e, v) in results {
        if s.out == Elem::F64 {
            let (lo, hi) = (em.v(d + 2 * e as u16, h as usize), em.v(d + 2 * e as u16 + 1, h as usize));
            em.pending.push(format!("{ex}mov.b64 {{{lo}, {hi}}}, {v}"));
        } else {
            let r = em.v(d + e as u16, h as usize);
            em.pending.push(format!("{ex}mov.b32 {r}, {v}"));
        }
    }
    Ok(())
}

/// A sparse MFMA (`v_smfmac_<out>_<m>x<n>x<k>_<in>[_<in of B>]`): D (which is also C) += A x B, where A holds two
/// of every four elements along k, in the layout of a dense MFMA of half the k, and src2 says where each sits in its
/// four: two bits per element of A in the lane holding it, in order, from bit (bits per lane) x ABID (with CBSZ
/// zero). B is dense.
pub(super) fn smfmac(em: &mut Em, i: &Inst) -> Result<()> {
    let name = i.name.replacen("v_smfmac_", "v_mfma_", 1);
    let Some(s) = shape(&name).filter(|s| s.blocks == 1 && s.out != Elem::F64) else {
        return unsupported("sparse matrix instruction");
    };
    let (Operand::V(a), Operand::V(b), Operand::V(idx), Operand::V(d)) = (i.src[0], i.src[1], i.src[2], i.dst) else {
        return unsupported("sparse matrix instruction operands");
    };
    let packed = Shape { k: s.k / 2, ..s };
    let ovfl = Overflow::new(em, s.out);
    // ABID picks the index set when CBSZ is zero (AMD's matrix instruction calculator).
    let abid = if i.mods.cbsz == 0 { i.mods.abid as u32 } else { 0 };
    let set = (2 * (packed.k / (64 / s.m)) * abid) % 32;
    let outs = s.outputs_per_lane();
    let at = output_coords(&s);
    let mut f = Fetches::default();
    let mut results = Vec::new();
    for h in 0..2u32 {
        for e in 0..outs {
            let coords = at(h, e);
            let acc = em.t();
            let ty = if s.out == Elem::I8 { Ty::B32 } else { Ty::F32 };
            let c = src32(em, Operand::V(d + e as u16), h as usize, ty)?;
            em.line(format!("mov.b32 {acc}, {c}"));
            let mut inf = ovfl.start(em, &acc);
            // The register and bit of an operand element for each thread's output, and the lanes it is in.
            let place = |sh: &Shape, outer: u32, k: u32, b_side: bool| {
                agreeing(|t| {
                    let (_, r, c) = coords[t];
                    sh.input(outer, if b_side { c } else { r }, k, 0)
                })
            };
            for kc in 0..packed.k {
                let (lanes, el) = place(&packed, s.m, kc, false)?;
                let bit = el * s.a.bits();
                let v = f.reg(em, a + (bit / 32) as u16, lanes)?;
                let x = match s.a {
                    Elem::I8 => {
                        let x = em.t();
                        em.line(format!("bfe.s32 {x}, {v}, {}, 8", bit % 32));
                        x
                    }
                    _ => f.value(em, &v, bit % 32, s.a),
                };
                // Where in its four the element sits.
                let ib = set + 2 * el;
                let iv = f.reg(em, idx + (ib / 32) as u16, lanes)?;
                let pos = em.t();
                em.line(format!("bfe.u32 {pos}, {iv}, {}, 2", ib % 32));
                // B at each of the four places, and the one the index names.
                let y = em.t();
                for q in 0..4 {
                    let (lanes, el) = place(&s, s.n, kc / 2 * 4 + q, true)?;
                    let bit = el * s.b.bits();
                    let v = f.reg(em, b + (bit / 32) as u16, lanes)?;
                    let w = match s.b {
                        Elem::I8 => {
                            let w = em.t();
                            em.line(format!("bfe.s32 {w}, {v}, {}, 8", bit % 32));
                            w
                        }
                        _ => f.value(em, &v, bit % 32, s.b),
                    };
                    let p = em.p();
                    em.line(format!("setp.eq.u32 {p}, {pos}, {q}; @{p} mov.b32 {y}, {w}"));
                }
                match s.out {
                    Elem::I8 => em.line(format!("mad.lo.s32 {acc}, {x}, {y}, {acc}")),
                    _ => {
                        ovfl.sources(em, &mut inf, &[&x, &y]);
                        em.line(format!("fma.rn.f32 {acc}, {x}, {y}, {acc}"));
                    }
                }
            }
            ovfl.finish(em, &acc, inf);
            results.push((h, e, acc));
        }
    }
    // Written after every lane read its sources: D may overlap A or B.
    let ex = every_lane(em);
    for (h, e, v) in results {
        let r = em.v(d + e as u16, h as usize);
        em.pending.push(format!("{ex}mov.b32 {r}, {v}"));
    }
    Ok(())
}

/// `x`, an f32 source, flushed to a signed zero if a denormal where `flush` (a predicate, "1" or "0").
fn flush_f32(em: &mut Em, flush: &str, x: String) -> String {
    match flush {
        "0" => x,
        "1" => {
            let y = em.t();
            em.line(format!("add.rn.ftz.f32 {y}, {x}, 0f80000000"));
            y
        }
        p => {
            let y = em.t();
            em.line(format!("add.rn.ftz.f32 {y}, {x}, 0f80000000; selp.b32 {y}, {y}, {x}, {p}"));
            y
        }
    }
}

/// MODE.FP16_OVFL in an MFMA (CDNA 4 ISA 7.1, "Clamp: Supported. uses the FP16_OVFL bit from MODE. If set, F32
/// Result on overflow is clamped to +/- MAX, otherwise the overflow result is normalized to +/-INF. If set, I32
/// Result is clamped to +/-MAX on overflow/underflow, otherwise the carry out bits are dropped"; the MODE field:
/// "while still preserving true INF values"). An f32 result is infinite by overflow when no source or C was
/// infinite. An i32 sum saturates once, adding C last: the products' sum cannot overflow (at most 64 x 128 x 128).
struct Overflow {
    /// FP16_OVFL: a predicate, "1" or "0".
    on: String,
    out: Elem,
}

impl Overflow {
    fn new(em: &mut Em, out: Elem) -> Overflow {
        let on = if matches!(out, Elem::F32 | Elem::I8) { scalar::mode_is(em, 1 << 23, 1 << 23) } else { "0".into() };
        Overflow { on, out }
    }

    /// For an f32 result, whether C (in `acc`) is infinite: the start of whether a true infinity reaches the
    /// result. For an i32 one, C, taken out of `acc` to be added last.
    fn start(&self, em: &mut Em, acc: &str) -> Option<String> {
        if self.on == "0" {
            return None;
        }
        if self.out == Elem::I8 {
            let c = em.t();
            em.line(format!("mov.b32 {c}, {acc}; mov.b32 {acc}, 0"));
            return Some(c);
        }
        let p = em.p();
        em.line(format!("testp.infinite.f32 {p}, {acc}"));
        Some(p)
    }

    fn sources(&self, em: &mut Em, inf: &mut Option<String>, xs: &[&str]) {
        let Some(p) = inf.as_ref().filter(|_| self.out == Elem::F32) else { return };
        let q = em.p();
        for x in xs {
            em.line(format!("testp.infinite.f32 {q}, {x}; or.pred {p}, {p}, {q}"));
        }
    }

    /// An f32 result `acc` that overflowed to infinity (`inf`: no true infinity reached it) clamped to +/-MAX; an
    /// i32 one's C (`inf`) added, saturating.
    fn finish(&self, em: &mut Em, acc: &str, inf: Option<String>) {
        let Some(t) = inf else { return };
        if self.out == Elem::I8 {
            match self.on.as_str() {
                "1" => em.line(format!("add.sat.s32 {acc}, {acc}, {t}")),
                on => em.line(format!("@{on} add.sat.s32 {acc}, {acc}, {t}; @!{on} add.s32 {acc}, {acc}, {t}")),
            }
            return;
        }
        let (q, s) = (em.p(), em.t());
        em.line(format!("testp.infinite.f32 {q}, {acc}; not.pred {t}, {t}; and.pred {q}, {q}, {t}"));
        if self.on != "1" {
            em.line(format!("and.pred {q}, {q}, {}", self.on));
        }
        em.line(format!("@{q} and.b32 {s}, {acc}, 0x80000000; @{q} or.b32 {acc}, {s}, 0x7F7FFFFF"));
    }
}

/// The guard of an MFMA's writes: MFMA ignores exec and writes every lane (CDNA 4 ISA, "Execution Mask: ignores
/// exec mask ... and forces it to 1 for all threads"), unless `s_setvskip` skips vector instructions.
fn every_lane(em: &Em) -> String {
    em.vskip.as_ref().map_or(String::new(), |p| format!("@!{p} "))
}

/// The shape of a dense GFX12 WMMA, `v_wmma_<out>_<m>x16x<k>_<in>[_<in of B>]` (scaled or not): its accumulator
/// (F32, F16, Bf16 or I8 for i32), A's and B's elements (`iu8` is I8), k and m (16, or 32 for
/// `v_wmma_f32_32x16x128_f4`); `None` for the others. `v_wmma_f32_16x16x128_f8f6f4` takes A's and B's formats from
/// `a_fmt` and `b_fmt` (MATRIX_A_FMT and MATRIX_B_FMT, coded as `format` reads).
pub(crate) fn wmma_shape(name: &str, a_fmt: u8, b_fmt: u8) -> Option<(Elem, Elem, Elem, u32, u32)> {
    let name = name.replacen("v_wmma_scale16_", "v_wmma_", 1).replacen("v_wmma_scale_", "v_wmma_", 1);
    match name.as_str() {
        "v_wmma_f32_16x16x128_f8f6f4" => {
            // Codes 5-7 are reserved; LLVM's disassembler gives them FP8's operand size, so they read as FP8.
            let f = |c: u8| if c > 4 { Some(Elem::Fp8) } else { format(c) };
            return Some((Elem::F32, f(a_fmt)?, f(b_fmt)?, 128, 16));
        }
        "v_wmma_f32_32x16x128_f4" => return Some((Elem::F32, Elem::Fp4, Elem::Fp4, 128, 32)),
        _ => {}
    }
    let rest = name.strip_prefix("v_wmma_")?;
    let (out, rest) = rest.split_once('_')?;
    let out = match out {
        "f32" => Elem::F32,
        "f16" => Elem::F16,
        // bf16 results of an f32 C (`c_elem`).
        "bf16" | "bf16f32" => Elem::Bf16,
        "i32" => Elem::I8,
        _ => return None,
    };
    let (dims, rest) = rest.split_once('_')?;
    let k = dims.strip_prefix("16x16x")?.parse().ok()?;
    let elem = |s: &str| match s {
        "iu8" => Some(Elem::I8),
        "iu4" => Some(Elem::I4),
        _ => Elem::parse(s).filter(|e| *e != Elem::F64),
    };
    let (a, b) = match rest.split_once('_') {
        Some((a, b)) => (elem(a)?, elem(b)?),
        None => (elem(rest)?, elem(rest)?),
    };
    Some((out, a, b, k, 16))
}

/// The type of a WMMA's C: its result's, but f32 for `v_wmma_bf16f32_*` (summed in f32, rounded to bf16).
fn c_elem(name: &str, out: Elem) -> Elem {
    if name.contains("_bf16f32_") { Elem::F32 } else { out }
}

/// The lane holding element `k` of row `i` of a WMMA's A (or of column `i` of its B) of depth `depth`, and which
/// element of that lane's operand it is. Rows 0-15 are lanes 0-15 and again 16-31; k goes to the two lane halves
/// by turns, `wmma_run` elements at a time. Rows 16-31 of a 32-row A follow rows 0-15's elements.
pub(crate) fn wmma_input(i: u32, k: u32, depth: u32, bits: u32) -> (u32, u32) {
    let per_lane = depth / 2;
    let run = wmma_run(bits, depth);
    let half = (k / run) % 2;
    (i % 16 + 16 * half, (i / 16) * per_lane + (k / (2 * run)) * run + k % run)
}

/// How many k of a row a WMMA's lane half holds before the other half takes the next as many (`wmma_input`):
/// 128 bits (CDNA 5 ISA 7.12.2 and 7.12.6.1: 16-bit 16x32 A, F8 and FP4 block-scale A), but 32 6-bit elements
/// (7.12.6.1.2: lanes 0-15 hold K=0..31 in 6 registers) and, for GFX12's 16-bit WMMAs of depth 16, which CDNA 5
/// does not have, 64 bits (RDNA 4 ISA 7.12.2, as AMD's matrix instruction calculator gives it); at most a lane's
/// share. CDNA 5's table of dense 8-bit A has 64 bits at a time while its block-scale F8 and sparse 8-bit B tables
/// have 128; 128 is kept for all 8-bit forms, whose k order shows in no result (A and B share it, unscaled).
pub(crate) fn wmma_run(bits: u32, depth: u32) -> u32 {
    let run = match (bits, depth) {
        (6, _) => 32,
        (16, 16) => 4,
        _ => 128 / bits,
    };
    run.min(depth / 2)
}

/// The lane holding D[i][j] (and C[i][j]) of a WMMA, and which element of its result it is: rows 0-7 in lanes 0-15,
/// rows 8-15 in lanes 16-31, one row per element; rows 16-31 of a 32-row D as elements 8-15.
pub(crate) fn wmma_output(i: u32, j: u32) -> (u32, u32) {
    (j + 16 * ((i % 16) / 8), i % 8 + 8 * (i / 16))
}

/// A GFX12 WMMA: D = A x B + C over the 32 lanes of a wave (one per thread), laid out as `wmma_input` and
/// `wmma_output` say (16-bit results two per register). NEG_LO and NEG_HI negate the even and the odd k elements
/// of a 16-bit A or B (NEG_LO all of an f32 A or B; for iu8, NEG_LO makes A and B signed), and negate and take the
/// absolute value of C. A scaled WMMA multiplies each element of A and B by the scale of its block of 32 (or 16)
/// k: row i's scales are the bytes, block by block, of the scale register in lane i (of 16 rows: lane i, or i + 16
/// when the operand's MATRIX_*_SCALE is set), as E8M0, E5M3 or E4M3.
///
/// Each kind of WMMA (instruction, modifiers, constant operands) is one PTX function of the module, which every
/// WMMA of that kind calls with its registers: written out at each, kernels of thousands of WMMAs would be PTX too
/// large for ptxas to assemble.
pub(super) fn wmma(em: &mut Em, i: &Inst) -> Result<()> {
    let sparse = sparse_operands(em, i)?;
    let dense;
    let i = match &sparse {
        // The dense WMMA the sparse one is, its C the destination.
        Some(_) => {
            let name = i.name.replacen("v_swmmac_", "v_wmma_", 1);
            let Some(&name) = WMMA_OF_SPARSE.iter().chain(&swmmac::DENSE).find(|n| **n == name) else {
                return unsupported("WMMA");
            };
            // OP_SEL is the index key, used up by `sparse_operands`, as is a float A's NEG_LO and NEG_HI.
            let a_neg = if i.name.contains("_iu") { 0 } else { 1 };
            let mods =
                zlocm_isa::gfx9::Mods { op_sel: 0, neg: i.mods.neg & !a_neg, neg_hi: i.mods.neg_hi & !a_neg, ..i.mods };
            dense = Inst { name, src: [i.src[0], i.src[1], i.dst], mods, ..i.clone() };
            &dense
        }
        None => i,
    };
    let Some((out, ea, eb, k, m)) = wmma_shape(i.name, i.mods.op_sel, i.mods.op_sel_hi) else {
        return unsupported("WMMA");
    };
    let Operand::V(d) = i.dst else { return unsupported("WMMA operands") };
    let outs = (m / 2) as u16;
    // The registers passed: A, B, C (when registers), then the scales (when registers).
    // A sparse WMMA's A, then its B when made here.
    let (mut args, b_made) = match sparse {
        Some(s) => {
            let made = s.b.is_some();
            (s.a.into_iter().chain(s.b.into_iter().flatten()).collect(), made)
        }
        None => (Vec::new(), false),
    };
    let a_made = !args.is_empty();
    let mut f = Inst { dst: Operand::None, ..i.clone() };
    let mut pass = |em: &mut Em, o: Operand, n: u16| -> Result<Operand> {
        let at = args.len() as u16;
        match o {
            Operand::V(r) => (0..n).for_each(|j| args.push(em.v(r + j, 0))),
            Operand::S(r) => (0..n).for_each(|j| args.push(format!("%s{}", r as u16 + j))),
            // `null` (an inline constant): every register reads it.
            Operand::Int(_) => (0..n).try_for_each(|j| matrix_reg(em, o, j).map(|r| args.push(r)))?,
            o => return unsupported(format!("WMMA operand {o:?}")),
        }
        Ok(Operand::V(at))
    };
    f.src[0] =
        if a_made { Operand::V(0) } else { pass(em, i.src[0], ((m / 16) * (k / 2) * ea.bits()).div_ceil(32) as u16)? };
    f.src[1] = if b_made { Operand::V(16) } else { pass(em, i.src[1], ((k / 2) * eb.bits()).div_ceil(32) as u16)? };
    if let Operand::V(_) = i.src[2] {
        let c = c_elem(i.name, out);
        f.src[2] = pass(em, i.src[2], if matches!(c, Elem::F32 | Elem::I8) { outs } else { outs / 2 })?;
    }
    if let Some(mut sc) = i.mods.scale {
        let n = if sc.block16 { 2 } else { 1 };
        if matches!(sc.a, Operand::V(_) | Operand::S(_)) {
            sc.a = pass(em, sc.a, n)?;
        }
        if matches!(sc.b, Operand::V(_) | Operand::S(_)) {
            sc.b = pass(em, sc.b, n)?;
        }
        f.mods.scale = Some(sc);
    }
    let key = format!("{}_{:?}_{:?}", f.name, f.src, f.mods);
    // FNV-1a of the kind: a short name, the same in every build.
    let hash = key.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    let name = format!("zlocm_wmma_{hash:016x}");
    let results = em.outline(&name, &args, None, false, |sub| wmma_loop(sub, &f))?;
    // Written after every lane read its sources: D may overlap A, B or C.
    for (e, t) in results.iter().enumerate() {
        let r = em.v(d + e as u16, 0);
        em.pending.push(format!("@%ex0 mov.b32 {r}, {t}"));
    }
    Ok(())
}

/// The dense WMMAs of the sparse ones zlocm takes (`v_swmmac_*` with `v_wmma_` for `v_swmmac_`): the 16-bit forms
/// of depth 64 and the 8-bit ones of depth 128 (`v_wmma_bf16f32_16x16x64_bf16` and `v_wmma_i32_16x16x128_iu8` are
/// not instructions, but `wmma_loop` makes them as their names say).
const WMMA_OF_SPARSE: [&str; 14] = [
    "v_wmma_f32_16x16x64_f16",
    "v_wmma_f32_16x16x64_bf16",
    "v_wmma_f16_16x16x64_f16",
    "v_wmma_bf16_16x16x64_bf16",
    "v_wmma_bf16f32_16x16x64_bf16",
    "v_wmma_f32_16x16x128_fp8_fp8",
    "v_wmma_f32_16x16x128_fp8_bf8",
    "v_wmma_f32_16x16x128_bf8_fp8",
    "v_wmma_f32_16x16x128_bf8_bf8",
    "v_wmma_f16_16x16x128_fp8_fp8",
    "v_wmma_f16_16x16x128_fp8_bf8",
    "v_wmma_f16_16x16x128_bf8_fp8",
    "v_wmma_f16_16x16x128_bf8_bf8",
    "v_wmma_i32_16x16x128_iu8",
];

/// A sparse WMMA's operands as its dense WMMA's (`wmma_input`'s layout), in this lane: A (16 registers) and, for
/// the 16-bit forms, B (16 registers; the 8-bit forms' B is already so).
struct Sparse {
    a: Vec<String>,
    b: Option<Vec<String>>,
}

/// For a sparse WMMA (`v_swmmac_*`), its operands as the dense WMMA's, else None. The layouts are those of AMD's
/// CDNA 5 ISA for the sparse forms (as pantheonsim, which executes that document's, reads it), element k of row
/// (or column) r: 16 bits, lane r + 16 (k % 32 / 16), register 8 (k / 32) + k % 16 / 2, half k % 2; 8 bits, lane
/// r + 16 (k % 32 / 16), register 8 (k / 64) + 4 (k % 64 / 32) + k % 16 / 4, byte k % 4. A holds two of each four
/// k (its row's k' = 2j, 2j + 1 for the group j = k / 4); the index (`src[2]`: one register for the 16-bit forms,
/// two for the 8-bit ones) of the lane holding k' has at bit 2 (k' % 16) of its register k' / 32 the places of
/// the two, among the group's four, where they go; the other two are zero, and of two in one place the first
/// counts. NEG_LO and NEG_HI of a 16-bit A negate the low and high halves of its packed registers (RDNA 4 ISA 7.12:
/// "applied on SRC0's low 16bit"; CDNA 5 does not say). A `null` A or B reads zeros. The GFX12 forms are
/// `swmmac::operands`'.
fn sparse_operands(em: &mut Em, i: &Inst) -> Result<Option<Sparse>> {
    if !i.name.starts_with("v_swmmac_") {
        return Ok(None);
    }
    let name = i.name.replacen("v_swmmac_", "v_wmma_", 1);
    if swmmac::DENSE.contains(&name.as_str()) {
        return swmmac::operands(em, i).map(|a| Some(Sparse { a, b: None }));
    }
    if !WMMA_OF_SPARSE.contains(&name.as_str()) || i.mods.op_sel & 2 != 0 {
        return unsupported("sparse WMMA");
    }
    let (a, b) = (i.src[0], i.src[1]);
    let Operand::V(x) = i.src[2] else {
        return unsupported("sparse WMMA operands");
    };
    let bits: u32 = if name.contains("x128") { 8 } else { 16 };
    let neg = |half: u8| bits == 16 && half & 1 != 0;
    let (neg_lo, neg_hi) = (neg(i.mods.neg), neg(i.mods.neg_hi));
    // INDEX_KEY 1 reads the index from its second half: the 16-bit forms' 32-bit index shifted right by 16, the
    // 8-bit forms' 64-bit one by 32 (as LLVM's SelectSWMMACIndex16 and SelectSWMMACIndex32 select it).
    let index: Vec<String> = match (i.mods.op_sel & 1, bits) {
        (0, 16) => vec![em.v(x, 0)],
        (0, _) => vec![em.v(x, 0), em.v(x + 1, 0)],
        (_, 16) => {
            let (w, r) = (em.t(), em.v(x, 0));
            em.line(format!("shr.u32 {w}, {r}, 16"));
            vec![w]
        }
        _ => vec![em.v(x + 1, 0), "0".to_string()],
    };
    let (m, h, p) = (em.t(), em.t(), em.p());
    em.line(format!("and.b32 {m}, %lane, 15; shr.u32 {h}, %lane, 4; setp.ne.u32 {p}, {h}, 0"));
    // Register `reg` of lane m + 16 s.
    let from = |em: &mut Em, reg: String, s: u32| {
        let (t, l) = (em.t(), em.t());
        em.line(format!("add.u32 {l}, {m}, {}; shfl.sync.idx.b32 {t}, {reg}, {l}, 31, -1", 16 * s));
        t
    };
    // Of two values for lane halves 0 and 1, this lane's.
    let pick = |em: &mut Em, v: [String; 2]| {
        let t = em.t();
        em.line(format!("selp.b32 {t}, {}, {}, {p}", v[1], v[0]));
        t
    };
    let mut dense_a = Vec::new();
    // Dense group g of this lane's A: 4 k, two registers of 16 bits or one of 8.
    for g in 0..(if bits == 16 { 8 } else { 16 }) {
        let (mut vals, mut fields) = ([String::new(), String::new()], [String::new(), String::new()]);
        for hh in 0..2u32 {
            // The group (k / 4) the dense layout keeps here, and where the sparse layout has its k' = 2j.
            let j = if bits == 16 { 4 * (g / 2) + 2 * hh + g % 2 } else { 8 * (g / 4) + 4 * hh + g % 4 };
            let k0 = 2 * j;
            let s = k0 % 32 / 16;
            let (reg, at) = if bits == 16 { (k0 % 16 / 2, 0) } else { (4 * (k0 / 32) + k0 % 16 / 4, 8 * (k0 % 4)) };
            let r = matrix_reg(em, a, reg as u16)?;
            let v = from(em, r, s);
            let (lo, hi) = (em.t(), em.t());
            em.line(format!("bfe.u32 {lo}, {v}, {at}, {bits}; bfe.u32 {hi}, {v}, {}, {bits}", at + bits));
            for (h, on) in [(&lo, neg_lo), (&hi, neg_hi)] {
                if on {
                    em.line(format!("xor.b32 {h}, {h}, 0x8000"));
                }
            }
            let iw = from(em, index[(k0 / 32) as usize].clone(), s);
            let f = em.t();
            em.line(format!("bfe.u32 {f}, {iw}, {}, 4", 2 * (k0 % 16)));
            // The two values, low 16 bits the first.
            let both = em.t();
            em.line(format!("prmt.b32 {both}, {lo}, {hi}, {}", if bits == 16 { "0x5410" } else { "0x0040" }));
            vals[hh as usize] = both;
            fields[hh as usize] = f;
        }
        let (both, f) = (pick(em, vals), pick(em, fields));
        let (v0, v1, i0, i1, q) = (em.t(), em.t(), em.t(), em.t(), em.p());
        em.line(format!("bfe.u32 {v0}, {both}, 0, {bits}; bfe.u32 {v1}, {both}, {bits}, {bits}"));
        em.line(format!("and.b32 {i0}, {f}, 3; shr.u32 {i1}, {f}, 2"));
        let mut place = Vec::new();
        for t in 0..4 {
            let v = em.t();
            em.line(format!("setp.eq.u32 {q}, {i1}, {t}; selp.b32 {v}, {v1}, 0, {q}"));
            em.line(format!("setp.eq.u32 {q}, {i0}, {t}; selp.b32 {v}, {v0}, {v}, {q}"));
            place.push(v);
        }
        if bits == 16 {
            for pair in place.chunks(2) {
                let r = em.t();
                em.line(format!("prmt.b32 {r}, {}, {}, 0x5410", pair[0], pair[1]));
                dense_a.push(r);
            }
        } else {
            let (r, t) = (em.t(), em.t());
            em.line(format!("prmt.b32 {r}, {}, {}, 0x0040", place[0], place[1]));
            em.line(format!("prmt.b32 {t}, {}, {}, 0x0040", place[2], place[3]));
            em.line(format!("prmt.b32 {r}, {r}, {t}, 0x5410"));
            dense_a.push(r);
        }
    }
    // 16-bit B: dense register r of lane half hh holds k = 16 (r / 4) + 8 hh + 2 (r % 4) and the next, which the
    // sparse layout has in register 8 (r / 8) + 4 hh + r % 4 of lane half r / 4 % 2.
    let dense_b = if bits == 16 {
        let mut regs = Vec::new();
        for r in 0..16u32 {
            let mut v = [String::new(), String::new()];
            for hh in 0..2 {
                let reg = matrix_reg(em, b, (8 * (r / 8) + 4 * hh + r % 4) as u16)?;
                v[hh as usize] = from(em, reg, r / 4 % 2);
            }
            regs.push(pick(em, v));
        }
        Some(regs)
    } else {
        // The 8-bit forms' B goes as it is; a `null` one as zeros.
        match b {
            Operand::V(_) => None,
            _ => Some((0..16).map(|j| matrix_reg(em, b, j)).collect::<Result<_>>()?),
        }
    };
    Ok(Some(Sparse { a: dense_a, b: dense_b }))
}

/// Register `j` of a matrix operand in this lane: of a VGPR range, or a `null` (inline constant) operand's value.
pub(crate) fn matrix_reg(em: &mut Em, o: Operand, j: u16) -> Result<String> {
    match o {
        Operand::V(r) => Ok(em.v(r + j, 0)),
        Operand::Int(v) => {
            let t = em.t();
            em.line(format!("mov.b32 {t}, {}", v as u32));
            Ok(t)
        }
        o => unsupported(format!("WMMA operand {o:?}")),
    }
}

/// The values of D's registers (in this lane) for the WMMA `i`, as `wmma` describes it, its registers the
/// function's arguments (`wmma` numbers them); its destination unused. A loop over k, with A and B copied to local
/// memory to be indexed: unrolled, the function would take so many registers that every call to it would have
/// ptxas save hundreds of the kernel's around it.
fn wmma_loop(em: &mut Em, i: &Inst) -> Result<Vec<String>> {
    let Some((out, ea, eb, k, m)) = wmma_shape(i.name, i.mods.op_sel, i.mods.op_sel_hi) else {
        return unsupported("WMMA");
    };
    let (Operand::V(a), Operand::V(b)) = (i.src[0], i.src[1]) else {
        return unsupported("WMMA operands");
    };
    if (i.mods.clamp && out != Elem::I8) || (out == Elem::I8 && i.mods.neg_hi != 0) {
        return unsupported("WMMA clamp");
    }
    // CLAMP of an integer WMMA: "clamp result to [INT_MIN, INT_MAX]" (CDNA 5 ISA 7.12.2). The products' sum fits an
    // i32 exactly, so the sum starts at 0 and C is added at the end, saturating.
    let clamp = i.mods.clamp;
    let mut cs = Vec::new();
    let (neg_lo, neg_hi) = (i.mods.neg, i.mods.neg_hi);
    let outs = m / 2;
    let per_lane = k / 2;
    let run = |e: Elem| wmma_run(e.bits(), k);
    // Row e % 8 + 8 (lane / 16) + 16 (e / 8) of D, column lane % 16, in result e; A's row i in lane i % 16 + 16 h,
    // B's column likewise, h alternating every run of k; rows 16-31 after rows 0-15's elements. What follows
    // computes these: check it against `wmma_output` and `wmma_input`.
    for r in 0..m {
        for c in 0..16 {
            let (lane, e) = wmma_output(r, c);
            if (e % 8 + 8 * (lane / 16) + 16 * (e / 8), lane % 16) != (r, c) {
                return unsupported("WMMA layout");
            }
        }
        for kk in 0..k {
            for (elem, rows) in [(ea, m), (eb, 16)] {
                let rn = run(elem);
                let want = (r % 16 + 16 * ((kk / rn) % 2), (r / 16) * per_lane + kk / (2 * rn) * rn + kk % rn);
                if r < rows && wmma_input(r, kk, k, elem.bits()) != want {
                    return unsupported("WMMA layout");
                }
            }
        }
    }
    let words = |rows: u32, e: Elem| ((rows / 16) * per_lane * e.bits()).div_ceil(32);
    let (na, nb) = (words(m, ea), words(16, eb));
    // A and B in local memory, a zero word after each (a 6-bit element's bits may run into the next word).
    for (name, base, n) in [("zwa", a, na), ("zwb", b, nb)] {
        em.line(format!(".local .align 4 .b32 {name}[{}]", n + 1));
        for j in 0..n {
            let r = em.v(base + j as u16, 0);
            em.line(format!("st.local.b32 [{name}+{}], {r}", 4 * j));
        }
        em.line(format!("st.local.b32 [{name}+{}], 0", 4 * n));
    }
    let mut f = Fetches::default();
    let mut accs = Vec::new();
    for e in 0..outs {
        let acc = em.t();
        let c = match (c_elem(i.name, out), i.src[2]) {
            (Elem::F32 | Elem::I8, Operand::V(c)) => em.v(c + e as u16, 0),
            (Elem::F32, o) => src32(em, o, 0, Ty::F32)?,
            (Elem::I8, o) => src32(em, o, 0, Ty::B32)?,
            (_, Operand::V(c)) => {
                let r = em.v(c + (e / 2) as u16, 0);
                f.value(em, &r, 16 * (e % 2), out)
            }
            (_, o) => {
                let r = src32(em, o, 0, if out == Elem::F16 { Ty::F16 } else { Ty::B32 })?;
                f.value(em, &r, 0, out)
            }
        };
        if clamp {
            let cv = em.t();
            em.line(format!("mov.b32 {cv}, {c}; mov.b32 {acc}, 0"));
            cs.push(cv);
        } else {
            em.line(format!("mov.b32 {acc}, {c}"));
        }
        if out != Elem::I8 {
            if neg_hi & 4 != 0 {
                em.line(format!("abs.f32 {acc}, {acc}"));
            }
            if neg_lo & 4 != 0 {
                em.line(format!("neg.f32 {acc}, {acc}"));
            }
        }
        accs.push(acc);
    }
    let (hi, col, kk, p) = (em.t(), em.t(), em.t(), em.p());
    em.line(format!("shr.u32 {hi}, %lane, 4; and.b32 {col}, %lane, 15; mov.u32 {kk}, 0"));
    // Scales, made again at the start of each block of k.
    let scale = i.mods.scale;
    let block = scale.map_or(k, |s| if s.block16 { 16 } else { 32 });
    let sa: Vec<String> = (0..outs).map(|_| em.t()).collect();
    let sb = em.t();
    let _ = writeln!(em.body, "ZWK:");
    if let Some(sc) = scale {
        let (blk, sel) = (em.t(), em.t());
        em.line(format!("and.b32 {blk}, {kk}, {}; setp.ne.u32 {p}, {blk}, 0; @{p} bra ZWS", block - 1));
        em.line(format!("div.u32 {blk}, {kk}, {block}"));
        // The scales of a lane: byte blk % 4 of register blk / 4 of the operand.
        let word = |em: &mut Em, reg: Operand, lane: &str| -> Result<String> {
            let w = em.t();
            match reg {
                Operand::V(r) => {
                    let (lo, hi2) = (em.v(r, 0), em.v(r + if sc.block16 { 1 } else { 0 }, 0));
                    em.line(format!(
                        "shr.u32 {sel}, {blk}, 2; setp.ne.u32 {p}, {sel}, 0; selp.b32 {w}, {hi2}, {lo}, {p}"
                    ));
                    em.line(format!("shfl.sync.idx.b32 {w}, {w}, {lane}, 31, -1"));
                }
                Operand::Int(v) => em.line(format!("mov.b32 {w}, {}", v as u32)),
                o => return unsupported(format!("WMMA scale operand {o:?}")),
            }
            em.line(format!("and.b32 {sel}, {blk}, 3; shl.b32 {sel}, {sel}, 3; bfe.u32 {w}, {w}, {sel}, 8"));
            Ok(w)
        };
        let lane = em.t();
        em.line(format!("add.u32 {lane}, {col}, {}", 16 * sc.b_high as u32));
        let w = word(em, sc.b, &lane)?;
        let v = scale_value(em, &w, sc.b_fmt)?;
        em.line(format!("mov.b32 {sb}, {v}"));
        for (e, s) in sa.iter().enumerate() {
            let e = e as u32;
            let high = if m == 32 { 16 * (e / 8) } else { 16 * sc.a_high as u32 };
            em.line(format!("mad.lo.u32 {lane}, {hi}, 8, {}", e % 8 + high));
            let w = word(em, sc.a, &lane)?;
            let v = scale_value(em, &w, sc.a_fmt)?;
            em.line(format!("mov.b32 {s}, {v}"));
        }
        let _ = writeln!(em.body, "ZWS:");
    }
    // Element kk of an operand from the lane `lane` + 16 h, `offset` words into its local copy.
    let operand =
        |em: &mut Em, array: &str, offset: u32, lane: &str, elem: Elem, side: u8, s: &str| -> Result<String> {
            let rn = run(elem);
            let (el, t, w, x) = (em.t(), em.t(), em.t(), em.t());
            // el = kk / 2rn * rn + kk % rn; h = kk / rn % 2.
            em.line(format!(
                "shr.u32 {el}, {kk}, {}; shl.b32 {el}, {el}, {}",
                (2 * rn).trailing_zeros(),
                rn.trailing_zeros()
            ));
            em.line(format!(
                "and.b32 {t}, {kk}, {}; add.u32 {el}, {el}, {t}; mul.lo.u32 {el}, {el}, {}",
                rn - 1,
                elem.bits()
            ));
            let (addr, wide, lo, hi2) = (em.d(), em.d(), em.t(), em.t());
            em.line(format!("shr.u32 {t}, {el}, 5; add.u32 {t}, {t}, {offset}; shl.b32 {t}, {t}, 2"));
            em.line(format!("mov.u64 {addr}, {array}; cvt.u64.u32 {wide}, {t}; add.u64 {addr}, {addr}, {wide}"));
            em.line(format!("ld.local.b32 {lo}, [{addr}]; ld.local.b32 {hi2}, [{addr}+4]; and.b32 {el}, {el}, 31"));
            em.line(format!("shf.r.wrap.b32 {w}, {lo}, {hi2}, {el}"));
            em.line(format!("bfe.u32 {t}, {kk}, {}, 1; mad.lo.u32 {t}, {t}, 16, {lane}", rn.trailing_zeros()));
            em.line(format!("shfl.sync.idx.b32 {x}, {w}, {t}, 31, -1"));
            let mut v = element(em, &x, 0, elem);
            let mask = 1 << side;
            let (even, odd) = match elem {
                Elem::F16 | Elem::Bf16 => (neg_lo & mask != 0, neg_hi & mask != 0),
                Elem::F32 => (neg_lo & mask != 0, neg_lo & mask != 0),
                _ => (false, false),
            };
            if even || odd {
                let n = em.t();
                em.line(format!("neg.f32 {n}, {v}"));
                if even && odd {
                    v = n;
                } else {
                    let (q, r) = (em.p(), em.t());
                    em.line(format!(
                        "and.b32 {r}, {kk}, 1; setp.eq.u32 {q}, {r}, {}; selp.b32 {r}, {n}, {v}, {q}",
                        odd as u32
                    ));
                    v = r;
                }
            }
            if scale.is_some() {
                let n = em.t();
                em.line(format!("mul.rn.f32 {n}, {v}, {s}"));
                v = n;
            }
            Ok(v)
        };
    let y = operand(em, "zwb", 0, &col, eb, 1, &sb)?;
    let lane = em.t();
    for (e, acc) in accs.iter().enumerate() {
        let e = e as u32;
        em.line(format!("mad.lo.u32 {lane}, {hi}, 8, {}", e % 8));
        let x = operand(em, "zwa", (e / 8) * words(16, ea), &lane, ea, 0, &sa[e as usize])?;
        if out == Elem::I8 {
            let sign = |side: u8| if neg_lo >> side & 1 == 1 { "s32" } else { "u32" };
            if ea == Elem::I4 {
                // Eight 4-bit elements as two words of four bytes each (the even and the odd ones), extended.
                for shift in [0, 4] {
                    let [xb, yb] = [(&x, 0u8), (&y, 1)].map(|(v, side)| nibbles(em, v, shift, neg_lo >> side & 1 == 1));
                    em.line(format!("dp4a.{}.{} {acc}, {xb}, {yb}, {acc}", sign(0), sign(1)));
                }
            } else {
                em.line(format!("dp4a.{}.{} {acc}, {x}, {y}, {acc}", sign(0), sign(1)));
            }
        } else {
            em.line(format!("fma.rn.f32 {acc}, {x}, {y}, {acc}"));
        }
    }
    let step = match ea {
        Elem::I4 => 8,
        Elem::I8 => 4,
        _ => 1,
    };
    em.line(format!("add.u32 {kk}, {kk}, {step}; setp.lt.u32 {p}, {kk}, {k}; @{p} bra ZWK"));
    for (acc, c) in accs.iter().zip(&cs) {
        em.line(format!("add.sat.s32 {acc}, {acc}, {c}"));
    }
    if matches!(out, Elem::F32 | Elem::I8) {
        return Ok(accs);
    }
    let ty = if out == Elem::F16 { "f16" } else { "bf16" };
    let mut packed = Vec::new();
    for pair in accs.chunks(2) {
        let p = em.t();
        em.line(format!(
            "{{ .reg .b16 %l, %h; cvt.rn.{ty}.f32 %l, {}; cvt.rn.{ty}.f32 %h, {}; mov.b32 {p}, {{%l, %h}}; }}",
            pair[0], pair[1]
        ));
        packed.push(p);
    }
    Ok(packed)
}

/// The 4-bit elements at bits `shift` + 8 j of `v` as the bytes j of a word, sign-extended when `signed`.
fn nibbles(em: &mut Em, v: &str, shift: u32, signed: bool) -> String {
    let (x, t) = (em.t(), em.t());
    em.line(format!("shr.u32 {x}, {v}, {shift}; and.b32 {x}, {x}, 0x0F0F0F0F"));
    if signed {
        // Bit 3 of each byte, times 30, sets its bits 4-7 (no carry between bytes).
        em.line(format!("and.b32 {t}, {x}, 0x08080808; mul.lo.u32 {t}, {t}, 30; or.b32 {x}, {x}, {t}"));
    }
    x
}

/// An 8-bit scale `b` (in the low bits of a register) as an f32, as CDNA 5's table of scale formats has them: E8M0
/// (`fmt` 0) is 2^(b - 127) (255: NaN), E5M3 (1) an unsigned float of bias 15 (255: NaN), E4M3 (2) OCP's (0x7F
/// NaN; the table gives 7 bits, bit 7 taken as the sign E4M3 elements have).
fn scale_value(em: &mut Em, b: &str, fmt: u8) -> Result<String> {
    let (x, p) = (em.t(), em.p());
    match fmt {
        0 => e8m0(em, &x, b, &p),
        // Exponent and mantissa to f32's, times 2^(127 - 15); 0xFF is NaN, there is no infinity (CDNA 5 ISA 7.12.6).
        1 => {
            em.line(format!("shl.b32 {x}, {b}, 20; mul.rn.f32 {x}, {x}, 0f77800000"));
            em.line(format!("setp.eq.u32 {p}, {b}, 255; selp.b32 {x}, 0x7FC00000, {x}, {p}"));
        }
        2 => return Ok(element(em, b, 0, Elem::Fp8)),
        _ => return unsupported("WMMA scale format"),
    }
    Ok(x)
}

/// GFX12's `v_cvt_scale_pk8_{f32,f16,bf16}_{fp8,bf8,fp4}` and `v_cvt_scale_pk16_{f32,f16,bf16}_{fp6,bf6}`: the
/// 8 or 16 small floats of `src[0]` (lowest first) times an E8M0 scale, one of the four bytes of `src[1]`. Which
/// is `scale_sel` (op_sel), the wave being a 16-row tile, lane `l` row `l % 16` (as composable_kernel describes
/// it): bit 0 takes the scales of lanes 0-15 or 16-31 (that of the row's lane); for 8-bit floats bits 1-2 pick the
/// byte (0, 2, 1, 3) for all lanes, or with bit 3 lanes 0-15 byte 2 * bit 1 and lanes 16-31 the next; for 4- and
/// 6-bit floats lanes 0-15 take byte 2 * bit 1 and lanes 16-31 the next, or with bit 2 byte bit 1 and the one two
/// above.
pub(crate) fn cvt_scale_pk(em: &mut Em, i: &Inst) -> Result<()> {
    let Some((count, rest)) = i.name.strip_prefix("v_cvt_scale_pk").and_then(|r| r.split_once('_')) else {
        return unsupported("scaled conversion");
    };
    let (Some((out, from)), Ok(count)) = (rest.split_once('_'), count.parse::<u32>()) else {
        return unsupported("scaled conversion");
    };
    let (elem, bits) = match from {
        "fp8" => (Elem::Fp8, 8),
        "bf8" => (Elem::Bf8, 8),
        "fp4" => (Elem::Fp4, 4),
        "fp6" => (Elem::Fp6, 6),
        "bf6" => (Elem::Bf6, 6),
        _ => return unsupported("scaled conversion"),
    };
    let Operand::V(d) = i.dst else { return unsupported("scaled conversion operands") };
    if em.halves != 1 || count * bits > 96 {
        return unsupported("scaled conversion");
    }
    let sel = i.mods.op_sel as u32;
    let (low, high) = if bits == 8 {
        if sel & 8 == 0 {
            let b = [0, 2, 1, 3][(sel >> 1 & 3) as usize];
            (b, b)
        } else {
            (2 * (sel >> 1 & 1), 2 * (sel >> 1 & 1) + 1)
        }
    } else if sel & 4 == 0 {
        (2 * (sel >> 1 & 1), 2 * (sel >> 1 & 1) + 1)
    } else {
        (sel >> 1 & 1, (sel >> 1 & 1) + 2)
    };
    // The scale word of the row's lane, then its byte.
    let word = match i.src[1] {
        Operand::V(n) => {
            let (from, w) = (em.t(), em.t());
            let v = em.v(n, 0);
            em.line(format!("and.b32 {from}, %lane, 15; add.u32 {from}, {from}, {}", 16 * (sel & 1)));
            em.line(format!("shfl.sync.idx.b32 {w}, {v}, {from}, 31, 0xffffffff"));
            w
        }
        o => src32(em, o, 0, Ty::B32)?,
    };
    let (shift, hi, e) = (em.t(), em.p(), em.t());
    em.line(format!("setp.ge.u32 {hi}, %lane, 16; selp.b32 {shift}, {}, {}, {hi}", 8 * high, 8 * low));
    em.line(format!("bfe.u32 {e}, {word}, {shift}, 8"));
    let factor = scale_value(em, &e, 0)?;
    // The source as one 96-bit window of words, each element moved to the bottom of a word.
    let words = (0..(count * bits).div_ceil(32))
        .map(|k| super::convert::word(em, i.src[0], k as u16, 0))
        .collect::<Result<Vec<_>>>()?;
    let mut fetch = Fetches::default();
    let mut values = Vec::new();
    for k in 0..count {
        let (at, off) = ((k * bits / 32) as usize, k * bits % 32);
        let x = if off + bits > 32 {
            let t = em.t();
            em.line(format!("shf.r.clamp.b32 {t}, {}, {}, {off}", words[at], words[at + 1]));
            fetch.value(em, &t, 0, elem)
        } else {
            fetch.value(em, &words[at], off, elem)
        };
        let y = em.t();
        em.line(format!("mul.rn.f32 {y}, {x}, {factor}"));
        values.push(y);
    }
    let ex = em.exec(0);
    match out {
        "f32" => {
            for (k, v) in values.iter().enumerate() {
                super::put_vector(em, Operand::V(d + k as u16), 0, v, Ty::F32, &ex)?;
            }
        }
        "f16" | "bf16" => {
            for (k, pair) in values.chunks(2).enumerate() {
                let r = em.t();
                em.line(format!("cvt.rn.{out}x2.f32 {r}, {}, {}", pair[1], pair[0]));
                super::put_vector(em, Operand::V(d + k as u16), 0, &r, Ty::B32, &ex)?;
            }
        }
        _ => return unsupported("scaled conversion"),
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-ptx/mfma.rs"]
mod tests;
