//! libamdhip64.so.7: zlocm-hip linked as a shared library (see build.rs).
#![no_main]

extern crate amdhip64;

// These versioned entry points satisfy references before the linker extracts the weak, hidden
// compiler-builtins archive members.
std::arch::global_asm!(
    ".globl zlocm_f2h_ieee",
    ".type zlocm_f2h_ieee, @function",
    "zlocm_f2h_ieee:",
    "jmp {to_half}",
    ".size zlocm_f2h_ieee, . - zlocm_f2h_ieee",
    ".symver zlocm_f2h_ieee, __gnu_f2h_ieee@@hip_4.2, remove",
    ".globl zlocm_h2f_ieee",
    ".type zlocm_h2f_ieee, @function",
    "zlocm_h2f_ieee:",
    "jmp {to_float}",
    ".size zlocm_h2f_ieee, . - zlocm_h2f_ieee",
    ".symver zlocm_h2f_ieee, __gnu_h2f_ieee@@hip_4.2, remove",
    to_half = sym to_half,
    to_float = sym to_float,
);

extern "C" fn to_half(input: f32) -> u16 {
    let bits = input.to_bits();
    let sign = (bits >> 16) as u16 & 0x8000;
    let exponent = (bits >> 23) & 0xff;
    let fraction = bits & 0x7f_ffff;
    let magnitude = match exponent {
        255 if fraction != 0 => 0x7e00,
        143.. => 0x7c00,
        113..=142 => {
            let fraction = round_to_even(fraction, 13);
            (((exponent - 112) << 10) + fraction) as u16
        }
        102..=112 => round_to_even(fraction | 0x80_0000, 126 - exponent) as u16,
        _ => 0,
    };
    sign | magnitude
}

fn round_to_even(value: u32, shift: u32) -> u32 {
    let half = 1 << (shift - 1);
    (value + half - 1 + ((value >> shift) & 1)) >> shift
}

extern "C" fn to_float(input: u16) -> f32 {
    let bits = u32::from(input);
    let sign = (bits & 0x8000) << 16;
    let exponent = (bits >> 10) & 0x1f;
    let fraction = bits & 0x3ff;
    let magnitude = match exponent {
        0 if fraction == 0 => 0,
        0 => {
            let normalize = fraction.leading_zeros() - 21;
            ((113 - normalize) << 23) | (((fraction << normalize) & 0x3ff) << 13)
        }
        31 if fraction != 0 => 0x7fc0_0000 | (fraction << 13),
        31 => 0x7f80_0000,
        _ => ((exponent + 112) << 23) | (fraction << 13),
    };
    f32::from_bits(sign | magnitude)
}
