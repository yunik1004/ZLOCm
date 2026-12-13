use super::*;

#[test]
fn extended_aql_packets_select_the_cluster_shape() {
    let Some(path) = std::env::var_os("ZLOCM_TEST_CLUSTER_AQL_CODE_OBJECT") else { return };
    let Some(o) = open(true) else { return };
    let g = o.gpus[0];
    assert_eq!(name(g, HSA_AGENT_INFO_NAME), "gfx1250");
    let code = std::fs::read(path).unwrap();
    let exe = executable_from(g, &code);
    let (object, bytes) = kernel(exe, g, c"cluster_aql.kd");
    let system = pool_with(o.cpu, HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_FINE_GRAINED);
    let kernargs = pool_with(o.cpu, HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_KERNARG_INIT);
    const WORDS: usize = 512;
    let output = alloc::<u32>(system, WORDS);
    let seen = alloc::<u32>(system, WORDS);
    let words = alloc::<u32>(system, 2 * WORDS);
    let args = alloc::<u8>(kernargs, bytes as usize);
    let mut q = null_mut();
    ok!(h::hsa_queue_create(g, 64, HSA_QUEUE_TYPE_MULTI, None, null_mut(), u32::MAX, u32::MAX, &mut q));
    let done = signal(1);
    let dependency = signal(1);
    let cases = [
        ([2, 2, 1], [1, 1, 1], 0, 0),
        ([1, 2, 1], [2, 1, 1], 32, 0),
        ([2, 1, 1], [2, 2, 1], 128, 132 * 1024),
        ([1, 1, 1], [16, 1, 1], 256, 0),
    ];
    for (counts, shape, peer, lds) in cases {
        let [width, height, _] = std::array::from_fn(|i| counts[i] * u32::from(shape[i]));
        let n = (width * height * 32) as usize;
        // SAFETY: the preceding dispatch completed. These are live coherent allocations with the fixture's sizes.
        unsafe {
            for p in [output, seen] {
                std::ptr::write_bytes(p, 0xff, WORDS);
            }
            std::ptr::write_bytes(words, 0xff, 2 * WORDS);
            std::ptr::write_bytes(args, 0, bytes as usize);
            args.cast::<*mut u32>().write(output);
            args.add(8).cast::<*mut u32>().write(seen);
            args.add(16).cast::<*mut u32>().write(words);
            args.add(24).cast::<u32>().write(width);
            args.add(28).cast::<u32>().write(peer);
            h::hsa_signal_store_screlease(done, 1);
            h::hsa_signal_store_screlease(dependency, 1);
        }
        let packet = hsa_kernel_dispatch_packet_t {
            workgroup_size_x: 32,
            workgroup_size_y: 1,
            workgroup_size_z: 1,
            grid_size_x: width * 32,
            grid_size_y: height,
            grid_size_z: 1,
            group_segment_size: lds,
            kernel_object: object,
            kernarg_address: args.cast(),
            completion_signal: done,
            ..Default::default()
        };
        let expected_packet = if shape == [1; 3] {
            let hdr = header(HSA_PACKET_TYPE_KERNEL_DISPATCH) | 2 << 16;
            publish(q, packet, hdr);
            [hdr, 1]
        } else {
            let mut packet = extended_packet(packet, counts, shape);
            packet[23] = 0x15;
            packet[48..56].copy_from_slice(&dependency.handle.to_le_bytes());
            let hdr = extended_header();
            let expected_shape = u32::from_le_bytes(packet[20..24].try_into().unwrap());
            publish(q, packet, hdr);
            // The native packet dependency must hold the queue before it submits any kernel work.
            assert_eq!(
                unsafe {
                    h::hsa_signal_wait_scacquire(done, HSA_SIGNAL_CONDITION_EQ, 0, freq() / 50, HSA_WAIT_STATE_BLOCKED)
                },
                1
            );
            unsafe { h::hsa_signal_store_screlease(dependency, 0) };
            [hdr, expected_shape]
        };
        assert_eq!(
            unsafe {
                h::hsa_signal_wait_scacquire(done, HSA_SIGNAL_CONDITION_EQ, 0, 10 * freq(), HSA_WAIT_STATE_BLOCKED)
            },
            0
        );
        for i in 0..n {
            // SAFETY: the packet's completion signal acquires the writes to these output allocations.
            unsafe {
                assert_eq!(*output.add(i), i as u32);
                assert_eq!(*seen.add(i), i as u32 ^ peer);
                assert_eq!([*words.add(2 * i), *words.add(2 * i + 1)], expected_packet);
            }
        }
    }
    ok!(h::hsa_queue_destroy(q));
    for sig in [done, dependency] {
        ok!(h::hsa_signal_destroy(sig));
    }
    for allocation in [output.cast(), seen.cast(), words.cast(), args.cast()] {
        ok!(h::hsa_amd_memory_pool_free(allocation));
    }
    ok!(h::hsa_executable_destroy(exe));
}

#[test]
fn ordinary_aql_workgroups_can_publish_after_a_split_signal() {
    let Some(path) = std::env::var_os("ZLOCM_TEST_CLUSTER_WORKGROUP_CODE_OBJECT") else { return };
    let Some(o) = open(true) else { return };
    let g = o.gpus[0];
    assert_eq!(name(g, HSA_AGENT_INFO_NAME), "gfx1250");
    let exe = executable_from(g, &std::fs::read(path).unwrap());
    let system = pool_with(o.cpu, HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_FINE_GRAINED);
    let kernargs = pool_with(o.cpu, HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_KERNARG_INIT);
    const GROUP: usize = 96;
    const WORDS: usize = 3 * GROUP + 65;
    let output = alloc::<u32>(system, WORDS);
    let flags = alloc::<u32>(system, WORDS);
    let mut q = null_mut();
    ok!(h::hsa_queue_create(g, 64, HSA_QUEUE_TYPE_MULTI, None, null_mut(), u32::MAX, u32::MAX, &mut q));
    let done = signal(1);
    for (name, lds, expected) in [
        (c"ordinary_workgroup_split.kd", 0, [18, 17, 99]),
        (c"ordinary_workgroup_first.kd", 0, [0x8001_0021, 0, 99]),
        (c"ordinary_workgroup_first.kd", 132 * 1024, [0x8001_0021, 0, 99]),
    ] {
        let (object, bytes) = kernel(exe, g, name);
        let args = alloc::<u8>(kernargs, bytes as usize);
        // SAFETY: the previous dispatch completed, and the new kernarg allocation holds this kernel's arguments.
        unsafe {
            output.write_bytes(0xff, WORDS);
            flags.write_bytes(0, WORDS);
            args.write_bytes(0, bytes as usize);
            args.cast::<*mut u32>().write(output);
            args.add(8).cast::<*mut u32>().write(flags);
            args.add(16).cast::<u32>().write(GROUP as u32);
            h::hsa_signal_store_screlease(done, 1);
        }
        let packet = hsa_kernel_dispatch_packet_t {
            workgroup_size_x: GROUP as u16,
            workgroup_size_y: 1,
            workgroup_size_z: 1,
            grid_size_x: WORDS as u32,
            grid_size_y: 1,
            grid_size_z: 1,
            group_segment_size: lds,
            kernel_object: object,
            kernarg_address: args.cast(),
            completion_signal: done,
            ..Default::default()
        };
        publish(q, packet, header(HSA_PACKET_TYPE_KERNEL_DISPATCH) | 1 << 16);
        assert_eq!(
            unsafe {
                h::hsa_signal_wait_scacquire(done, HSA_SIGNAL_CONDITION_EQ, 0, 10 * freq(), HSA_WAIT_STATE_BLOCKED)
            },
            0
        );
        for i in 0..WORDS {
            // SAFETY: the packet's completion signal acquires these stores, including in the partial final workgroup.
            assert_eq!(unsafe { output.add(i).read() }, expected[(i % GROUP) / 32], "{name:?}, item {i}");
        }
        ok!(h::hsa_amd_memory_pool_free(args.cast()));
    }
    ok!(h::hsa_queue_destroy(q));
    ok!(h::hsa_signal_destroy(done));
    for allocation in [output, flags] {
        ok!(h::hsa_amd_memory_pool_free(allocation.cast()));
    }
    ok!(h::hsa_executable_destroy(exe));
}
