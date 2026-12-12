use super::*;

#[test]
fn tiles_follow_cublaslt_ids() {
    assert_eq!(tile(0), None);
    assert_eq!(tile(1), Some((8.0, 8.0)));
    assert_eq!(tile(20), Some((128.0, 128.0)));
    assert_eq!(tile(24), Some((256.0, 128.0)));
    assert_eq!(tile(634), Some((512.0, 1024.0)));
    assert_eq!(tile(635), None);
}

#[test]
fn the_model_is_tensilelites() {
    let p = Problem { m: 1000.0, n: 1000.0, k: 512.0, batch: 1.0, bytes: [2.0; 4] };
    // 8 x 8 tiles of 128, the last 0.8125 used; 64 tiles on 256 CUs.
    let m = model(&p, (128.0, 128.0), 1.0, 256.0);
    let g = 7.8125 / 8.0;
    assert_eq!(
        m,
        Perf {
            total_granularity: g * g * 0.25,
            tiles_per_cu: 0.25,
            tile0_granularity: g,
            tile1_granularity: g,
            cu_granularity: 0.25,
            wave_granularity: 1.0,
            cus: 256,
            // A and B read once per tile of the other dimension, C once; D written once.
            mem_read_bytes: 16_000_000 + 2_000_000,
            mem_write_bytes_d: 2_000_000,
        }
    );
    // Split in 4 along K: a tile per CU, no read of C, D updated atomically.
    let m = model(&p, (128.0, 128.0), 4.0, 256.0);
    assert_eq!((m.tiles_per_cu, m.cu_granularity), (1.0, 1.0));
    assert_eq!((m.mem_read_bytes, m.mem_write_bytes_d), (16_000_000, 6_000_000));
}
