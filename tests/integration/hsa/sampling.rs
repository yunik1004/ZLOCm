use super::*;

#[test]
fn pc_sampling_records_the_executing_amd_wave() {
    sample_dispatches(None);
}

#[test]
fn pc_sampling_records_cluster_workgroup_coordinates() {
    let Some(path) = std::env::var_os("ZLOCM_TEST_CLUSTER_SAMPLING_CODE_OBJECT") else { return };
    sample_dispatches(Some(&std::fs::read(path).unwrap()));
}

fn sample_dispatches(cluster_code: Option<&[u8]>) {
    let Some(o) = open(true) else { return };
    let g = o.gpus[0];
    let arch = name(g, HSA_AGENT_INFO_NAME);
    let clustered = cluster_code.is_some();
    let called_bytes = cluster_code.map(|code| {
        zlocm_loader::kernel::image(code)
            .unwrap()
            .symbols
            .into_iter()
            .find(|symbol| symbol.0 == "sample_lds")
            .unwrap()
            .2
    });
    if clustered {
        assert_eq!(arch, "gfx1250");
    }
    let (code, lanes): (&[u8], u16) = if let Some(code) = cluster_code {
        (code, 32)
    } else if arch == "gfx1250" {
        (include_bytes!("../../data/gfx1250/clock.co"), 32)
    } else {
        (include_bytes!("../../data/gfx950/clock.co"), 64)
    };
    let exe = executable_from(g, code);
    let (object, kernarg_size) = kernel(exe, g, if clustered { c"cluster_sample.kd" } else { c"clocks.kd" });
    let system = pool_with(o.cpu, HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_FINE_GRAINED);
    let kernarg = pool_with(o.cpu, HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_KERNARG_INIT);
    let result = alloc::<u64>(system, if clustered { 257 } else { 3 });
    let args = alloc::<u8>(kernarg, kernarg_size as usize);
    // SAFETY: both fixtures start with an output pointer and a 32-bit argument.
    unsafe {
        std::ptr::write_bytes(args, 0, kernarg_size as usize);
        args.cast::<*mut u64>().write(result);
        // Even one sample per instruction stays below BUFFER, including under memcheck.
        args.add(8).cast::<u32>().write(2_048);
    }
    #[derive(Default)]
    struct Delivery {
        records: Vec<[u64; 8]>,
        early_bytes: usize,
        pause_first: bool,
        paused: bool,
        copy_failed: bool,
    }

    unsafe extern "C" fn ready(
        data: *mut c_void,
        size: usize,
        _lost: usize,
        copy: hsa_ven_amd_pcs_data_copy_callback_t,
        copy_data: *mut c_void,
    ) {
        // SAFETY: the test keeps the destination alive until the session stops and flushes.
        let delivery = unsafe { &*data.cast::<Mutex<Delivery>>() };
        let mut delivery = delivery.lock().unwrap();
        let call = copy.unwrap();
        let pause = delivery.pause_first && delivery.early_bytes == 0;
        let limit = if pause { 1 } else { size / 64 };
        for _ in 0..limit {
            let mut record = [0; 8];
            if unsafe { call(copy_data, 64, record.as_mut_ptr().cast()) } != HSA_STATUS_SUCCESS {
                delivery.copy_failed = true;
                break;
            }
            delivery.records.push(record);
        }
        if pause {
            delivery.early_bytes = size;
            let mut unread = [0u64; 8];
            // SAFETY: the test uses the copy handle only while its notification is in progress.
            delivery.paused = unsafe {
                call(copy_data, 0, null_mut()) == HSA_STATUS_SUCCESS
                    && call(copy_data, 64, unread.as_mut_ptr().cast()) == HSA_STATUS_ERROR_INVALID_ARGUMENT
            };
        }
    }
    unsafe extern "C" fn configuration(
        config: *const hsa_ven_amd_pcs_configuration_t,
        data: *mut c_void,
    ) -> hsa_status_t {
        unsafe { data.cast::<hsa_ven_amd_pcs_configuration_t>().write(*config) };
        HSA_STATUS_SUCCESS
    }
    let mut config = hsa_ven_amd_pcs_configuration_t::default();
    ok!(h::hsa_ven_amd_pcs_iterate_configuration(g, Some(configuration), (&raw mut config).cast()));
    assert_eq!(config.method, HSA_VEN_AMD_PCS_METHOD_HOSTTRAP_V1);
    assert_eq!(config.units, HSA_VEN_AMD_PCS_INTERVAL_UNITS_MICRO_SECONDS);
    let mut queue = null_mut();
    ok!(h::hsa_queue_create(g, 64, HSA_QUEUE_TYPE_MULTI, None, null_mut(), u32::MAX, u32::MAX, &mut queue));
    let mut doorbell = 0u64;
    ok!(h::hsa_amd_queue_get_info(queue, HSA_AMD_QUEUE_INFO_DOORBELL_ID, (&raw mut doorbell).cast()));
    assert_ne!(doorbell, 0);
    assert!(doorbell.is_multiple_of(8));
    let doorbell = (doorbell >> 3) & 0x3ff;
    ok!(h::hsa_amd_profiling_set_profiler_enabled(queue, 1));
    let done = signal(1);
    let p = hsa_kernel_dispatch_packet_t {
        workgroup_size_x: lanes,
        workgroup_size_y: 1,
        workgroup_size_z: 1,
        grid_size_x: lanes.into(),
        grid_size_y: 1,
        grid_size_z: 1,
        kernel_object: object,
        kernarg_address: args.cast(),
        completion_signal: done,
        ..Default::default()
    };
    let dims = if clustered { 2 } else { 1 };
    let header = header(HSA_PACKET_TYPE_KERNEL_DISPATCH) | (dims << HSA_KERNEL_DISPATCH_PACKET_SETUP_DIMENSIONS) << 16;
    const BUFFER: usize = 64 * 65_536;
    let large_lds = zlocm_isa::profile(&arch).unwrap().lds_per_workgroup;
    let cases: &[(usize, u32, bool)] = if clustered {
        &[(0, 256, false), (0, large_lds, false), (0, 256, true), (0, large_lds, true)]
    } else {
        &[(0, 0, false), (10_000_000, 0, false), (0, large_lds, false), (10_000_000, large_lds, false)]
    };
    for &(latency, group_segment_size, extended) in cases {
        let delivery = Mutex::new(Delivery { pause_first: latency != 0, ..Default::default() });
        let mut sampling = hsa_ven_amd_pcs_t::default();
        ok!(h::hsa_ven_amd_pcs_create(
            g,
            config.method,
            config.units,
            config.min_interval,
            latency,
            BUFFER,
            Some(ready),
            (&raw const delivery).cast_mut().cast(),
            &mut sampling
        ));
        ok!(h::hsa_ven_amd_pcs_start(sampling));
        ok!(h::hsa_ven_amd_pcs_start(sampling));
        unsafe { h::hsa_signal_store_screlease(done, 1) };
        let block = if group_segment_size == 0 { lanes } else { 2 * lanes };
        if clustered {
            // SAFETY: the coherent result and argument allocations are idle between launches.
            unsafe {
                std::ptr::write_bytes(result, 0, 257);
                args.add(8).cast::<u32>().write(group_segment_size / 4 - u32::from(block));
            }
        }
        let packet = hsa_kernel_dispatch_packet_t {
            workgroup_size_x: block,
            grid_size_x: u32::from(block) * if clustered { 4 } else { 1 },
            grid_size_y: if clustered { 2 } else { 1 },
            group_segment_size,
            ..p
        };
        let index = if extended {
            publish(queue, extended_packet(packet, [2, 1, 1], [2, 2, 1]), extended_header())
        } else {
            publish(queue, packet, header)
        };
        assert_eq!(
            unsafe {
                h::hsa_signal_wait_scacquire(done, HSA_SIGNAL_CONDITION_EQ, 0, 10 * freq(), HSA_WAIT_STATE_BLOCKED)
            },
            0
        );
        // The completion signal precedes collection. Wait for the processor to finish the packet and its callback.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while unsafe { h::hsa_queue_load_read_index_scacquire(queue) } <= index {
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        {
            let delivery = delivery.lock().unwrap();
            if latency == 0 {
                assert!(delivery.records.is_empty());
            } else {
                assert!((65..BUFFER).contains(&delivery.early_bytes));
                assert_eq!(delivery.records.len(), 1);
                assert!(delivery.paused && !delivery.copy_failed);
            }
        }
        ok!(h::hsa_ven_amd_pcs_stop(sampling));
        ok!(h::hsa_ven_amd_pcs_stop(sampling));
        ok!(h::hsa_ven_amd_pcs_flush(sampling));
        ok!(h::hsa_ven_amd_pcs_destroy(sampling));
        assert_eq!(unsafe { h::hsa_ven_amd_pcs_flush(sampling) }, HSA_STATUS_ERROR_INVALID_ARGUMENT);
        let mut dispatch_time = hsa_amd_profiling_dispatch_time_t::default();
        ok!(h::hsa_amd_profiling_get_dispatch_time(g, done, &mut dispatch_time));
        let Delivery { records, early_bytes, copy_failed, .. } = delivery.into_inner().unwrap();
        assert!(!copy_failed && !records.is_empty());
        if latency != 0 {
            assert_eq!(records.len() * 64, early_bytes);
        }
        let exec = u64::MAX >> (64 - lanes);
        assert!(records.iter().any(|row| row[1] == exec));
        if block > lanes {
            assert!(records.iter().any(|row| row[3] >> 32 == 1));
        }
        if clustered {
            // SAFETY: the completed dispatch filled all 512 words in this coherent result allocation.
            let actual = unsafe { std::slice::from_raw_parts(result.cast::<u32>(), 512) };
            assert!(actual.iter().copied().eq(1..=512));
            // SAFETY: the first work-item recorded the called function's PC after the 512 output words.
            let called_pc = unsafe { *result.add(256) };
            assert_ne!(called_pc, 0);
            assert!(records.iter().any(|row| (called_pc..called_pc + called_bytes.unwrap()).contains(&row[0])));
            let recorded: std::collections::BTreeSet<_> = records.iter().map(|row| row[2]).collect();
            let expected: std::collections::BTreeSet<_> =
                (0..2).flat_map(|y| (0..4).map(move |x| (y << 32) | x)).collect();
            assert_eq!(recorded, expected);
        } else {
            assert!(records.iter().any(|row| (0x28..=0x68).contains(&(row[0] & 0xff))));
        }
        for row in &records {
            assert!(row[0] > 0 && row[0].is_multiple_of(4));
            let mut system_timestamp = 0;
            ok!(h::hsa_amd_profiling_convert_tick_to_system_domain(g, row[6], &mut system_timestamp));
            assert!((dispatch_time.start..=dispatch_time.end).contains(&system_timestamp));
            if !clustered {
                assert_eq!(row[2], 0);
            }
            assert_eq!(row[3] as u32, 0);
            assert!(row[3] >> 32 < u64::from(block / lanes));
            assert_eq!(&row[4..6], &[0, 0]);
            assert_eq!(row[7], (doorbell << 32) | (index % 64));
        }
    }
    assert!(unsafe { *result } > 0);
    ok!(h::hsa_signal_destroy(done));
    ok!(h::hsa_queue_destroy(queue));
    ok!(h::hsa_executable_destroy(exe));
    ok!(h::hsa_amd_memory_pool_free(result.cast()));
    ok!(h::hsa_amd_memory_pool_free(args.cast()));
}
