use super::*;

#[test]
fn mt19937_is_the_standard_one() {
    // The C++ standard's check: the 10000th output of a default-constructed std::mt19937.
    assert_eq!(Mt19937::default().nth(9999), Some(4123659995));
}

#[test]
fn scramble_constants_are_rocrands() {
    let c32 = constants32();
    assert_eq!(c32.len(), DIMENSIONS);
    assert_eq!(c32[..4], [0xd091bb5c, 0x22ae9ef6, 0xe7e1faee, 0xd5c31f79]);
    assert_eq!(c32[DIMENSIONS - 4..], [0x76cb8bc3, 0xac7d2f07, 0x78283cae, 0xaaaa2bc1]);
    let c64 = constants64();
    assert_eq!(c64[..2], [0xd091bb5c22ae9ef6, 0xe7e1faeed5c31f79]);
    assert_eq!(c64[DIMENSIONS - 1], 0xbaa57b945eb14241);
}
