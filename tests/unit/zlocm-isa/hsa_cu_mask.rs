use super::parse;
use std::collections::BTreeMap;

#[test]
fn decodes_gpu_lists_and_little_endian_cu_masks() {
    assert_eq!(
        parse(" 0, 2-3 : 0X0f0000000f ; 1:31-33,64 ; ", 4, 128),
        BTreeMap::from([(0, vec![0xf, 0xf]), (1, vec![0x8000_0000, 3, 1]), (2, vec![0xf, 0xf]), (3, vec![0xf, 0xf]),]),
    );
}

#[test]
fn keeps_earlier_sets_and_stops_at_the_first_error() {
    for invalid in ["1:0x0", "1:2-1", "1:1,1-2", "1,1:2", "1,0:2", "1:0xg0000000000000000", "1:2:3"] {
        let input = format!("0:1;{invalid};2:3");
        assert_eq!(parse(&input, 3, 64), BTreeMap::from([(0, vec![2])]), "{input}");
    }
}

#[test]
fn clips_ranges_and_hex_words_to_the_rocr_parser_bounds() {
    assert_eq!(
        parse("0,6-9:30-100;1:0x010000000000000002", 1, 33),
        BTreeMap::from([(0, vec![0xc000_0000, 3]), (1, vec![2])]),
    );
}
