use super::unaliased;

#[test]
fn affine_layout_validation_agrees_with_enumerated_offsets() {
    for rank in 1..=4 {
        for mut sample in 0..15usize.pow(rank) {
            let axes: Vec<_> = (0..rank)
                .map(|_| {
                    let (length, stride) = (sample % 3 + 1, (sample / 3) % 5 + 1);
                    sample /= 15;
                    (length, stride)
                })
                .collect();
            let mut offsets = vec![0];
            for &(length, stride) in &axes {
                offsets = (0..length).flat_map(|i| offsets.iter().map(move |offset| offset + i * stride)).collect();
            }
            offsets.sort_unstable();
            let expected = offsets.windows(2).all(|pair| pair[0] != pair[1]);
            assert_eq!(unaliased(axes.clone()), expected, "{axes:?}");
        }
    }
}
