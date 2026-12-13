use super::*;

#[test]
fn every_fp8_byte_converts_back_to_itself() {
    for bf8 in [false, true] {
        for b in 0..=255u8 {
            let x = from_fp8(b, bf8);
            if x.is_nan() {
                continue;
            }
            // Infinities (E5M2's) are out of range: the largest finite value without saturation too.
            let want = if x.is_infinite() { 0x7B | (b & 0x80) } else { b };
            assert_eq!(to_fp8(x, bf8, false), want, "{b:#x} bf8={bf8}");
        }
    }
}

#[test]
fn conversions_round_to_nearest_even_and_saturate_as_rccl() {
    // E4M3: 448 is the largest; 464, halfway to the next code (0x7F, NaN), rounds to even (448); 480 is out of
    // range (NaN without saturation).
    assert_eq!(to_fp8(448.0, false, false), 0x7E);
    assert_eq!(to_fp8(464.0, false, false), 0x7E);
    assert_eq!(to_fp8(480.0, false, false), 0x7F);
    assert_eq!(to_fp8(-1000.0, false, false), 0xFF);
    assert_eq!(to_fp8(-1000.0, false, true), 0xFE);
    assert_eq!(to_fp8(f32::INFINITY, false, true), 0x7E);
    assert_eq!(to_fp8(f32::NAN, false, true) & 0x7F, 0x7F);
    // 1 + 1/16 is halfway between 1 and 1.125: to even (1); 1 + 3/16 to 1.25.
    assert_eq!(to_fp8(1.0625, false, false), 0x38);
    assert_eq!(to_fp8(1.1875, false, false), 0x3A);
    // Subnormals: 2^-9 is the smallest E4M3, 2^-10 ties to 0.
    assert_eq!(to_fp8(2f32.powi(-9), false, false), 1);
    assert_eq!(to_fp8(2f32.powi(-10), false, false), 0);
    // E5M2: 57344 is the largest, past it the largest without saturation too (gfx950's conversion).
    assert_eq!(to_fp8(57344.0, true, false), 0x7B);
    assert_eq!(to_fp8(1e9, true, false), 0x7B);
    assert_eq!(to_fp8(f32::NAN, true, false), 0x7E);
}

#[test]
fn the_average_scales_by_an_fp8_reciprocal() {
    // RCCL's scalar is rccl_float8(float(1.0 / nRanks)): 1/3 rounds to 0.34375 in E4M3 (0x2B).
    let (op, pre, scalar) = operation(std::ptr::null_mut(), 10, 4, 3).unwrap();
    assert_eq!((op, pre, scalar), ("sum", 1, 0x2B));
    assert_eq!(from_fp8(0x2B, false), 0.34375);
    assert_eq!(operation(std::ptr::null_mut(), 10, 2, 3), Some(("max", 0, 0)));
    // An operation this library did not see created is not one.
    assert_eq!(operation(std::ptr::null_mut(), 10, 5, 3), None);
}

#[test]
fn the_kernels_are_one_per_type_and_operation() {
    let text = ptx();
    for t in [10, 11] {
        for op in ["sum", "prod", "max", "min"] {
            assert!(text.contains(&format!(".entry {}(", name(t, op))));
        }
    }
    // Sums round through half precision, as RCCL's hadd on gfx950.
    assert!(text.contains("add.rn.f16"));
}
