//! `stdhash`: iteration orders and string hashes as libstdc++ gives them (printed by a program iterating
//! `std::unordered_map`s filled in these orders, built with g++).

use super::*;

fn order(keys: &[u32]) -> Vec<u32> {
    let mut o = Order::default();
    for &k in keys {
        o.insert(k, u64::from(k));
    }
    o.iter().copied().collect()
}

#[test]
fn integer_keys() {
    assert_eq!(order(&[1, 2, 3]), [3, 2, 1]);
    assert_eq!(order(&[3, 2, 1]), [1, 2, 3]);
    assert_eq!(order(&[1, 3, 2]), [2, 3, 1]);
    assert_eq!(order(&[37, 38, 39, 40]), [40, 39, 38, 37]);
    // Same bucket of 13: the newest first among them.
    assert_eq!(order(&[14, 1, 27, 40, 53, 2]), [2, 53, 40, 27, 1, 14]);
    // A rehash to 29 buckets past 13 keys.
    let mut keys = vec![1u32 << 31 | 1];
    keys.extend(7..=26);
    assert_eq!(order(&keys), [26, 25, 24, 23, 22, 21, 20, 19, 12, 7, 8, 2147483649, 9, 10, 11, 13, 14, 15, 16, 17, 18]);
}

#[test]
fn erase_keeps_order() {
    let mut o = Order::default();
    for k in [5u32, 18, 31] {
        o.insert(k, u64::from(k));
    }
    o.remove(&18);
    o.insert(44, 44);
    assert_eq!(o.iter().copied().collect::<Vec<_>>(), [44, 31, 5]);
}

#[test]
fn string_keys() {
    assert_eq!(hash_str("GemmFwdRest"), 0x80fe_a09a_2f79_710b);
    assert_eq!(hash_str(""), 0x553e_9390_1e46_2a6e);
    let mut o = Order::default();
    for k in [
        "ConvDirectNaiveConvFwd",
        "GemmFwdRest",
        "ConvBinWinogradRxSf2x3g1",
        "ConvHipImplicitGemmFwdXdlops",
        "fft",
        "ConvOclDirectFwd",
    ] {
        o.insert(k, hash_str(k));
    }
    assert_eq!(
        o.iter().copied().collect::<Vec<_>>(),
        [
            "fft",
            "ConvBinWinogradRxSf2x3g1",
            "ConvHipImplicitGemmFwdXdlops",
            "GemmFwdRest",
            "ConvOclDirectFwd",
            "ConvDirectNaiveConvFwd"
        ]
    );
}
