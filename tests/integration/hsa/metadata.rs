use super::*;

const SLOT: usize = 256;
const HEADERS: [usize; 4] = [0, 64, 128, 192];
const ROWS: usize = 64;
const PITCH: usize = 128;

fn put_word(packet: &mut [u8; SLOT], offset: usize, word: u32) {
    packet[offset..offset + 4].copy_from_slice(&word.to_le_bytes());
}

fn prefetch_packet(packet_type: u32, device_address: u64) -> [u8; SLOT] {
    let mut packet = [0; SLOT];
    for offset in HEADERS {
        put_word(&mut packet, offset, packet_type);
    }
    // ROCr 7.14.1's gfx1250 descriptor, with one device-scoped normal tile and one high-temporal tile.
    packet[204] = 1;
    for (i, (address, mode)) in [(device_address, 1), (8 << 8, 2)].into_iter().enumerate() {
        let control = ((ROWS as u32 - 1) << 16) | (2 << 3) | (i as u32 * 4) | 1;
        let stride = (mode << 30) | (PITCH as u32 * 4 / 256);
        for (j, word) in [control, address as u32, (address >> 32) as u32, stride].into_iter().enumerate() {
            put_word(&mut packet, 224 + i * 16 + j * 4, word);
        }
    }
    packet
}

#[test]
fn metadata_prefetches_both_address_modes() {
    let Some(path) = std::env::var_os("ZLOCM_TEST_PREFETCH_CODE_OBJECT") else { return };
    let Some(o) = open(true) else { return };
    let g = o.gpus[0];
    assert_eq!(name(g, HSA_AGENT_INFO_NAME), "gfx1250");
    assert_eq!(u32_info(g, 0xA123), 2);
    let executable = executable_from(g, &std::fs::read(path).unwrap());
    let (object, bytes) = kernel(executable, g, c"check_prefetch.kd");
    let vram = pool_with(g, HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_COARSE_GRAINED);
    let system = pool_with(o.cpu, HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_FINE_GRAINED);
    let a = alloc::<u32>(vram, ROWS * PITCH);
    let b = alloc::<u32>(vram, ROWS * PITCH);
    let output = alloc::<u32>(system, ROWS + 1);
    let args = alloc::<u8>(pool_with(o.cpu, HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_KERNARG_INIT), bytes as usize);
    for (p, step) in [(a, 3), (b, 5)] {
        assert_eq!(p as usize % 256, 0);
        let data: Vec<u32> = (0..ROWS * PITCH).map(|i| step * i as u32 + 1).collect();
        ok!(h::hsa_memory_copy(p.cast(), data.as_ptr().cast(), size_of_val(data.as_slice())));
    }
    // SAFETY: these are the fixture's kernargs, in their own allocation.
    unsafe {
        args.write_bytes(0, bytes as usize);
        for (i, p) in [a, b, output].into_iter().enumerate() {
            args.add(i * 8).cast::<*mut u32>().write(p);
        }
        args.add(24).cast::<u32>().write(PITCH as u32);
    }
    let mut q = null_mut();
    ok!(h::hsa_queue_create(g, 64, HSA_QUEUE_TYPE_MULTI, None, null_mut(), u32::MAX, u32::MAX, &mut q));
    for attribute in 4..=7 {
        let mut version = [0xffu8; 4];
        ok!(h::hsa_amd_queue_get_info(q, attribute, version.as_mut_ptr().cast()));
        assert_eq!(version, [0, 0xff, 0xff, 0xff]);
    }
    let mut ring = 0u64;
    ok!(h::hsa_amd_queue_get_info(q, 8, (&raw mut ring).cast()));
    // SAFETY: the live queue owns this contiguous allocation.
    let queue_size = unsafe { (*q).size as usize };
    assert_eq!(ring, unsafe { (*q).base_address as u64 } + queue_size as u64 * 64);
    let slot = |index: u64| (ring as *mut [u8; SLOT]).wrapping_add(index as usize % queue_size);
    let done = signal(1);
    let packet = hsa_kernel_dispatch_packet_t {
        workgroup_size_x: ROWS as u16,
        workgroup_size_y: 1,
        workgroup_size_z: 1,
        grid_size_x: ROWS as u32,
        grid_size_y: 1,
        grid_size_z: 1,
        kernel_object: object,
        kernarg_address: args.cast(),
        completion_signal: done,
        ..Default::default()
    };
    let wait_retired = |index| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while unsafe { h::hsa_queue_load_read_index_scacquire(q) } <= index {
            assert!(std::time::Instant::now() < deadline, "packet {index} did not retire");
            std::thread::yield_now();
        }
    };
    for (i, ty) in
        [Some(HSA_PACKET_TYPE_KERNEL_DISPATCH), Some(HSA_PACKET_TYPE_VENDOR_SPECIFIC), None].into_iter().enumerate()
    {
        // SAFETY: the preceding packet has retired, so the producer owns all accessed memory here.
        let write = unsafe {
            output.write_bytes(0, ROWS + 1);
            h::hsa_signal_store_screlease(done, 1);
            h::hsa_queue_load_write_index_relaxed(q)
        };
        if let Some(ty) = ty {
            // The associated metadata is published before the AQL header's release store.
            unsafe { slot(write).write(prefetch_packet(ty, a as u64)) };
        }
        let (index, expected_header) = if ty == Some(HSA_PACKET_TYPE_VENDOR_SPECIFIC) {
            let hdr = extended_header();
            (publish(q, extended_packet(packet, [1; 3], [1; 3]), hdr), hdr)
        } else {
            let hdr = header(HSA_PACKET_TYPE_KERNEL_DISPATCH) | 1 << 16;
            (publish(q, packet, hdr), hdr)
        };
        assert_eq!(write, index);
        assert_eq!(
            unsafe {
                h::hsa_signal_wait_scacquire(done, HSA_SIGNAL_CONDITION_EQ, 0, 10 * freq(), HSA_WAIT_STATE_BLOCKED)
            },
            0
        );
        for j in 0..ROWS {
            assert_eq!(unsafe { output.add(j).read() }, 8 * (j * PITCH) as u32 + 2);
        }
        assert_eq!(unsafe { output.add(ROWS).read() }, expected_header);
        wait_retired(index);
        for offset in HEADERS {
            assert_eq!(unsafe { slot(index).cast::<u8>().add(offset).cast::<u32>().read() }, HSA_PACKET_TYPE_INVALID);
        }
        if i < 2 {
            // Pad to the previous dispatch's physical slot, including ROCr's header0-only barrier metadata.
            unsafe { slot(index + 1).cast::<u32>().write(HSA_PACKET_TYPE_BARRIER_AND) };
            for _ in 1..queue_size {
                let barrier = hsa_barrier_and_packet_t::default();
                publish(q, barrier, header(HSA_PACKET_TYPE_BARRIER_AND));
            }
            wait_retired(index + queue_size as u64 - 1);
        }
    }
    ok!(h::hsa_queue_destroy(q));
    ok!(h::hsa_signal_destroy(done));
    for allocation in [a.cast(), b.cast(), args.cast(), output.cast()] {
        ok!(h::hsa_amd_memory_pool_free(allocation));
    }
    ok!(h::hsa_executable_destroy(executable));
}
