use super::*;

fn brick(lower: &[usize], upper: &[usize], device: c_int) -> Brick {
    let length: Vec<usize> = lower.iter().zip(upper).map(|(l, u)| u - l).collect();
    Brick { lower: lower.to_vec(), upper: upper.to_vec(), stride: contiguous(&length), device }
}

#[test]
fn a_transform_batches_over_its_longest_other_dimension() {
    // Dimension 1 of a packed 4 x 6 x 3 brick: dimensions 0 (4 long) and 2 with the batch (3 x 2) left.
    let b = batching(&[4, 6, 3, 2], &[1, 4, 24, 72], 1);
    assert_eq!((b.n, b.stride, b.batch, b.dist), (6, 4, 6, 24));
    assert_eq!(b.offsets, [0, 1, 2, 3]);
    // The fastest dimension: everything else is one batch.
    let b = batching(&[8, 5, 2], &[1, 8, 40], 0);
    assert_eq!((b.n, b.stride, b.batch, b.dist, b.offsets.len()), (8, 1, 10, 8, 1));
}

#[test]
fn rows_split_on_one_device_and_columns_on_another_run_on_both() {
    // 8 x 6, batch 1: input rows split over devices 0 and 1, output columns split the same way.
    let inb = [brick(&[0, 0, 0], &[8, 3, 1], 0), brick(&[0, 3, 0], &[8, 6, 1], 1)];
    let outb = [brick(&[0, 0, 0], &[4, 6, 1], 0), brick(&[4, 0, 0], &[8, 6, 1], 1)];
    let g = Graph::build(&[8, 6], 1, &inb, &outb, 16).expect("rocFFT optimizes this plan");
    let ffts: Vec<(c_int, usize)> = g
        .items
        .iter()
        .filter_map(|i| match &i.op {
            Op::Fft { dim, .. } => Some((i.device, *dim)),
            _ => None,
        })
        .collect();
    // Dimension 0 on each input brick's device, dimension 1 on each output brick's.
    assert_eq!(ffts, [(0, 0), (1, 0), (0, 1), (1, 1)]);
    // Four intersections, each packed, sent and unpacked; two cross devices.
    let sends: Vec<(c_int, c_int)> = g
        .items
        .iter()
        .filter_map(|i| match i.op {
            Op::Send { .. } => Some((g.items[i.after[0]].device, i.device)),
            _ => None,
        })
        .collect();
    assert_eq!(sends, [(0, 0), (0, 1), (1, 0), (1, 1)]);
    // Temporary buffers on both devices: the input's transformed bricks, then pack and receive buffers.
    assert!(g.pool.bufs.iter().any(|b| b.0 == 1));
    // Each output transform follows the unpacking into its brick.
    let last = g.items.len() - 1;
    assert!(g.items[last].after.iter().all(|&a| matches!(g.items[a].op, Op::Copy { .. })));
}

#[test]
fn plans_rocfft_does_not_optimize_gather_instead() {
    // Both sides split along the batch only: no dimension whole in the output that the input splits.
    let inb = [brick(&[0, 0], &[16, 2], 0), brick(&[0, 2], &[16, 4], 1)];
    assert!(Graph::build(&[16], 4, &inb, &inb, 16).is_none());
}

#[test]
fn a_dimension_split_on_both_sides_is_made_whole_in_between() {
    // 4 x 6 x 8: input split along dimensions 1 and 2, output along 0 and 2.
    let mut inb = Vec::new();
    let mut outb = Vec::new();
    for (k, (a, b)) in [(0, 0), (0, 1), (1, 0), (1, 1)].into_iter().enumerate() {
        inb.push(brick(&[0, 3 * a, 4 * b, 0], &[4, 3 * a + 3, 4 * b + 4, 1], k as c_int));
        outb.push(brick(&[2 * a, 0, 4 * b, 0], &[2 * a + 2, 6, 4 * b + 4, 1], k as c_int));
    }
    let g = Graph::build(&[4, 6, 8], 1, &inb, &outb, 8).expect("optimized");
    let dims: Vec<usize> =
        g.items.iter().filter_map(|i| if let Op::Fft { dim, .. } = i.op { Some(dim) } else { None }).collect();
    assert_eq!(dims, [0, 0, 0, 0, 2, 2, 2, 2, 1, 1, 1, 1]);
    // The intermediate bricks have dimension 2 whole, split along the batch-free last long dimension (1).
    let t = make_dim_contiguous(&inb, &[4, 6, 8, 1], 2).unwrap();
    assert_eq!(t[0].lower, [0, 0, 0, 0]);
    assert_eq!(t[3].upper, [4, 6, 8, 1]);
    assert_eq!(t[1].stride[2], 1);
}
