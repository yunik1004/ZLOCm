//! Float minimum, maximum and median (`v_min`, `v_max`, `v_min3`, `v_max3`, `v_med3` of f16, f32 and f64) by the
//! CDNA 4 ISA's pseudocode: under MODE.IEEE a signaling NaN source gives itself quieted (src0's first); else a NaN
//! source gives the other source (src1 when src0 is NaN, whatever src1 is); -0 is below +0; the median of three
//! with a NaN among them is their minimum. PTX's min and max return a canonical NaN for two NaNs and do not quiet a
//! signaling one.

use std::fmt::Write;

/// Template text builder: `$0`-`$2` the sources' bits (an f16 in the low half), `$d` the result's.
struct Gen {
    ty: &'static str,
    ieee: String,
    body: String,
    n: usize,
}

impl Gen {
    fn bits(&self) -> &'static str {
        if self.ty == "f64" { "b64" } else { "b32" }
    }

    fn reg(&mut self, kind: &str) -> String {
        self.n += 1;
        let r = format!("%mm{}", self.n);
        write!(self.body, ".reg .{kind} {r}; ").unwrap();
        r
    }

    /// The value of bits `x` to compare: itself, or an f16's as f32.
    fn value(&mut self, x: &str) -> String {
        if self.ty != "f16" {
            return x.to_string();
        }
        let (h, v) = (self.reg("b16"), self.reg("f32"));
        write!(self.body, "cvt.u16.u32 {h}, {x}; cvt.f32.f16 {v}, {h}; ").unwrap();
        v
    }

    /// v_min / v_max of the bits `a` and `b`.
    fn two(&mut self, max: bool, a: &str, b: &str) -> String {
        let (b_, vt) = (self.bits(), if self.ty == "f64" { "f64" } else { "f32" });
        let (va, vb) = (self.value(a), self.value(b));
        let (r, p, na, nb) = (self.reg(b_), self.reg("pred"), self.reg("pred"), self.reg("pred"));
        let (cmp, zero) = if max { ("gt", "and") } else { ("lt", "or") };
        let (quiet, qbit) = match self.ty {
            "f16" => ("0x200", "0x200"),
            "f32" => ("0x400000", "0x400000"),
            _ => ("0x0008000000000000", "0x0008000000000000"),
        };
        let u = if b_ == "b64" { "u64" } else { "u32" };
        write!(
            self.body,
            "setp.{cmp}.{vt} {p}, {va}, {vb}; selp.{b_} {r}, {a}, {b}, {p}; setp.eq.{vt} {p}, {va}, {vb}; \
             @{p} {zero}.{b_} {r}, {a}, {b}; setp.nan.{vt} {na}, {va}, {va}; setp.nan.{vt} {nb}, {vb}, {vb}; \
             @{nb} mov.{b_} {r}, {a}; @{na} mov.{b_} {r}, {b}; "
        )
        .unwrap();
        if self.ieee != "0" {
            // Signaling: NaN with the quiet bit clear.
            let (t, s) = (self.reg(b_), self.reg("pred"));
            for (x, n) in [(b, &nb), (a, &na)] {
                write!(self.body, "and.{b_} {t}, {x}, {qbit}; setp.eq.and.{u} {s}, {t}, 0, {n}; ").unwrap();
                if self.ieee != "1" {
                    write!(self.body, "and.pred {s}, {s}, {}; ", self.ieee).unwrap();
                }
                write!(self.body, "@{s} or.{b_} {r}, {x}, {quiet}; ").unwrap();
            }
        }
        r
    }
}

/// The template of `v_<op>_<ty>` (op min, max, min3, max3 or med3), MODE.IEEE being `ieee` ("1", "0" or a
/// predicate); None for other instructions.
pub(crate) fn template(name: &str, ieee: &str) -> Option<String> {
    let (op, ty) = name.strip_prefix("v_")?.rsplit_once('_')?;
    let ty: &'static str = match ty {
        "f16" => "f16",
        "f32" => "f32",
        "f64" => "f64",
        _ => return None,
    };
    if !matches!(op, "min" | "max" | "min3" | "max3" | "med3") || ty == "f64" && op.ends_with('3') {
        return None;
    }
    let mut g = Gen { ty, ieee: ieee.to_string(), body: String::new(), n: 0 };
    let r = match op {
        "min" => g.two(false, "$0", "$1"),
        "max" => g.two(true, "$0", "$1"),
        "min3" | "max3" => {
            let m = g.two(op == "max3", "$0", "$1");
            g.two(op == "max3", &m, "$2")
        }
        _ => {
            // NaN among them: min3; else by which source max3 is.
            let lo = g.two(false, "$0", "$1");
            let min3 = g.two(false, &lo, "$2");
            let hi = g.two(true, "$0", "$1");
            let max3 = g.two(true, &hi, "$2");
            let (m12, m02, m01) = (g.two(true, "$1", "$2"), g.two(true, "$0", "$2"), g.two(true, "$0", "$1"));
            let vt = if ty == "f64" { "f64" } else { "f32" };
            let b = g.bits();
            let (v0, v1, v2, vm) = (g.value("$0"), g.value("$1"), g.value("$2"), g.value(&max3));
            let (r, p, q) = (g.reg(b), g.reg("pred"), g.reg("pred"));
            write!(
                g.body,
                "mov.{b} {r}, {m01}; setp.eq.{vt} {p}, {vm}, {v1}; @{p} mov.{b} {r}, {m02}; \
                 setp.eq.{vt} {p}, {vm}, {v0}; @{p} mov.{b} {r}, {m12}; setp.nan.{vt} {p}, {v0}, {v1}; \
                 setp.nan.{vt} {q}, {v2}, {v2}; or.pred {p}, {p}, {q}; @{p} mov.{b} {r}, {min3}; "
            )
            .unwrap();
            r
        }
    };
    let out = if ty == "f16" { format!("and.b32 $d, {r}, 0xFFFF; ") } else { format!("mov.{} $d, {r}; ", g.bits()) };
    Some(format!("{{ {}{out}}}", g.body))
}
