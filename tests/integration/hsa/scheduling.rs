use super::*;

#[test]
fn queue_descriptor_and_setters_schedule_real_dispatches() {
    queue_scheduling(None);
}

#[derive(Clone, Copy)]
struct QueueMaskCase {
    hip_cus: Option<usize>,
    hsa: bool,
    skip_initial: bool,
}

const LOW_CUS: u32 = 0x0000_000f;
const HIGH_CUS: u32 = 0x0f00_0000;

#[test]
fn queue_masks_keep_physical_indices_under_a_global_mask() {
    const CHILD: &str = "ZLOCM_TEST_HSA_GLOBAL_CU_MASK";
    if std::env::var_os(CHILD).is_some() {
        queue_scheduling(Some(QueueMaskCase { hip_cus: Some(8), hsa: false, skip_initial: false }));
        return;
    }
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "scheduling::queue_masks_keep_physical_indices_under_a_global_mask", "--nocapture"])
        .env(CHILD, "1")
        .env("ROC_GLOBAL_CU_MASK", format!("0x{:08x}00000000", LOW_CUS | HIGH_CUS))
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn hsa_cu_mask_limits_queue_creation_and_reset() {
    const CHILD: &str = "ZLOCM_TEST_HSA_CU_MASK";
    const TEST: &str = "scheduling::hsa_cu_mask_limits_queue_creation_and_reset";
    if let Ok(mode) = std::env::var(CHILD) {
        queue_scheduling(Some(QueueMaskCase {
            hip_cus: (mode == "both").then_some(9),
            hsa: true,
            skip_initial: mode == "skip",
        }));
        return;
    }
    for mode in ["hsa", "skip", "both"] {
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", TEST, "--nocapture"])
            .env(CHILD, mode)
            .env("HSA_CU_MASK", "0:32-35,56-59;0:0x0;0:0-7")
            .env("HSA_COOP_CU_COUNT", "1")
            .env("HSA_CU_MASK_SKIP_INIT", if mode == "skip" { "1" } else { "0" })
            .env_remove("ROC_GLOBAL_CU_MASK");
        if mode == "both" {
            command
                .env("ROC_GLOBAL_CU_MASK", format!("0x{:08x}00000001", LOW_CUS | HIGH_CUS))
                .env("HSA_CU_MASK", "0:32-35,40,56-59");
        }
        assert!(command.status().unwrap().success(), "{mode}");
    }
}

fn queue_scheduling(global: Option<QueueMaskCase>) {
    use std::collections::BTreeSet;
    use zlocm_hip_sys::{
        HIP_API_ID_hipExtModuleLaunchKernel, hip_api_data_t, hipDeviceAttributePhysicalMultiProcessorCount, hipSuccess,
    };

    let Some(o) = open(true) else { return };
    let gpu = o.gpus[0];
    if name(gpu, HSA_AGENT_INFO_NAME) != "gfx950" || zlocm_cuda::green().is_none() {
        return;
    }
    assert_eq!(unsafe { amdhip64::hipSetDevice(0) }, hipSuccess);
    let visible = u32_info(gpu, HSA_AMD_AGENT_INFO_COMPUTE_UNIT_COUNT) as usize;
    let mut physical = 0;
    assert_eq!(
        unsafe { amdhip64::hipDeviceGetAttribute(&mut physical, hipDeviceAttributePhysicalMultiProcessorCount, 0) },
        hipSuccess
    );
    let cus = physical as usize;
    let words = cus.div_ceil(32);
    let quarter = |first: usize| {
        let mut mask = vec![0u32; words];
        for cu in first..first + cus / 4 {
            mask[cu / 32] |= 1 << (cu % 32);
        }
        mask
    };
    let (low_cus, high_cus) = if let Some(case) = global {
        if cus < 60 {
            return;
        }
        assert_eq!(visible, case.hip_cus.unwrap_or(cus));
        if case.hsa {
            assert_eq!(u32_info(gpu, HSA_AMD_AGENT_INFO_COOPERATIVE_COMPUTE_UNIT_COUNT), 0);
        }
        let mut low_cus = vec![0u32; words];
        let mut high_cus = vec![0u32; words];
        low_cus[1] = LOW_CUS;
        high_cus[1] = HIGH_CUS;
        (low_cus, high_cus)
    } else {
        assert_eq!(cus, visible);
        (quarter(0), quarter(cus - cus / 4))
    };

    #[repr(C)]
    struct Descriptor {
        version: u16,
        flags: u16,
        engine: u8,
        reserved_header: [u8; 3],
        bytes: u32,
        priority: hsa_amd_queue_priority_t,
        callback: Option<unsafe extern "C" fn(hsa_status_t, *mut hsa_queue_t, *mut c_void)>,
        callback_data: *mut c_void,
        queue: *mut hsa_queue_t,
        mask: *const u32,
        queue_type: u32,
        private_segment: u32,
        mask_bits: u32,
        reserved_compute: [u32; 3],
        traffic_class: u32,
        reserved: [u8; 20],
    }
    const _: () = assert!(size_of::<Descriptor>() == 96 && std::mem::offset_of!(Descriptor, traffic_class) == 72);
    unsafe extern "C" {
        fn hsa_amd_queue_create(agent: hsa_agent_t, descriptors: *mut Descriptor, count: u32) -> hsa_status_t;
        fn hipRegisterTracerCallback(callback: *const c_void);
    }
    #[repr(C)]
    struct TraceData {
        api: hip_api_data_t,
        begin: u64,
        data: u64,
        enter: Option<unsafe extern "C" fn(u32, *mut TraceData)>,
        exit: Option<unsafe extern "C" fn(u32, *mut TraceData)>,
    }
    static PRIORITIES: Mutex<Vec<(u32, i32)>> = Mutex::new(Vec::new());
    unsafe extern "C" fn enter(_: u32, data: *mut TraceData) {
        // SAFETY: the tracer only installs this callback for hipExtModuleLaunchKernel.
        let stream = unsafe { (*data).api.args.hipExtModuleLaunchKernel.hStream };
        let mut priority = i32::MIN;
        let result = unsafe { amdhip64::hipStreamGetPriority(stream, &mut priority) };
        PRIORITIES.lock().unwrap().push((result, priority));
    }
    unsafe extern "C" fn report(domain: u32, operation: u32, data: *mut c_void) -> i32 {
        if domain == 3 && operation == HIP_API_ID_hipExtModuleLaunchKernel {
            // SAFETY: the HIP API tracing callback receives writable trace data.
            unsafe { (*data.cast::<TraceData>()).enter = Some(enter) };
            0
        } else {
            -1
        }
    }
    struct Tracer;
    impl Drop for Tracer {
        fn drop(&mut self) {
            unsafe { hipRegisterTracerCallback(null()) };
        }
    }

    let (mut least, mut greatest) = (0, 0);
    assert_eq!(unsafe { amdhip64::hipDeviceGetStreamPriorityRange(&mut least, &mut greatest) }, hipSuccess);
    let mut desc = Descriptor {
        version: 1,
        flags: 0,
        engine: 0,
        reserved_header: [0; 3],
        bytes: 64 * 64,
        priority: HSA_AMD_QUEUE_PRIORITY_HIGH,
        callback: None,
        callback_data: null_mut(),
        queue: null_mut(),
        mask: low_cus.as_ptr(),
        queue_type: HSA_QUEUE_TYPE_MULTI,
        private_segment: u32::MAX,
        mask_bits: (32 * words) as u32,
        reserved_compute: [0; 3],
        traffic_class: 0,
        reserved: [0; 20],
    };
    ok!(hsa_amd_queue_create(gpu, &mut desc, 1));
    let queue = desc.queue;
    assert!(!queue.is_null());
    let mut mask = vec![0u32; words];
    let restricted: Vec<u32> = low_cus.iter().zip(&high_cus).map(|(lo, hi)| lo | hi).collect();
    let default_queue = global.filter(|case| case.hsa).map(|case| {
        let mut default = null_mut();
        ok!(h::hsa_queue_create(gpu, 64, HSA_QUEUE_TYPE_MULTI, None, null_mut(), u32::MAX, u32::MAX, &mut default));
        ok!(h::hsa_amd_queue_cu_get_mask(default, desc.mask_bits, mask.as_mut_ptr()));
        if case.skip_initial {
            let full: Vec<u32> = (0..words).map(|word| ((1u64 << (cus - 32 * word).min(32)) - 1) as u32).collect();
            assert_eq!(mask, full);
        } else {
            assert_eq!(mask, restricted);
        }
        (default, case.skip_initial)
    });
    ok!(h::hsa_amd_queue_cu_get_mask(queue, desc.mask_bits, mask.as_mut_ptr()));
    assert_eq!(mask, low_cus);

    let exe = executable_from(gpu, include_bytes!("../../data/gfx950/system.co"));
    let (object, bytes) = kernel(exe, gpu, c"smid.kd");
    let system = pool_with(o.cpu, HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_FINE_GRAINED);
    let kernarg = pool_with(o.cpu, HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_KERNARG_INIT);
    const BLOCKS: usize = 4096;
    let output = alloc::<u32>(system, BLOCKS);
    let args = alloc::<u8>(kernarg, bytes as usize);
    unsafe {
        std::ptr::write_bytes(args, 0, bytes as usize);
        args.cast::<*mut u32>().write(output);
    }
    let done = signal(1);
    let packet = hsa_kernel_dispatch_packet_t {
        workgroup_size_x: 64,
        workgroup_size_y: 1,
        workgroup_size_z: 1,
        grid_size_x: (BLOCKS * 64) as u32,
        grid_size_y: 1,
        grid_size_z: 1,
        kernel_object: object,
        kernarg_address: args.cast(),
        completion_signal: done,
        ..Default::default()
    };
    let header = header(HSA_PACKET_TYPE_KERNEL_DISPATCH) | (1 << HSA_KERNEL_DISPATCH_PACKET_SETUP_DIMENSIONS) << 16;
    let run = |queue| {
        unsafe {
            h::hsa_signal_store_screlease(done, 1);
            std::ptr::write_bytes(output, 0xff, BLOCKS);
        }
        publish(queue, packet, header);
        assert_eq!(
            unsafe {
                h::hsa_signal_wait_scacquire(done, HSA_SIGNAL_CONDITION_EQ, 0, 10 * freq(), HSA_WAIT_STATE_BLOCKED)
            },
            0
        );
        let used = unsafe { std::slice::from_raw_parts(output, BLOCKS) }.iter().copied().collect::<BTreeSet<_>>();
        assert!(!used.is_empty() && !used.contains(&u32::MAX));
        used
    };
    PRIORITIES.lock().unwrap().clear();
    unsafe { hipRegisterTracerCallback(report as *const c_void) };
    let tracer = Tracer;
    let first = run(queue);
    ok!(h::hsa_amd_queue_set_priority(queue, HSA_AMD_QUEUE_PRIORITY_LOW));
    let mut requested = high_cus.clone();
    if global.is_some() {
        requested[0] = 1;
    }
    assert_eq!(
        unsafe { h::hsa_amd_queue_cu_set_mask(queue, desc.mask_bits, requested.as_ptr()) },
        if global.is_some() { HSA_STATUS_CU_MASK_REDUCED } else { HSA_STATUS_SUCCESS }
    );
    if global.is_some_and(|case| case.hsa) {
        let disabled = 1u32;
        assert_eq!(unsafe { h::hsa_amd_queue_cu_set_mask(queue, 32, &disabled) }, HSA_STATUS_ERROR_INVALID_ARGUMENT);
    }
    ok!(h::hsa_amd_queue_cu_get_mask(queue, desc.mask_bits, mask.as_mut_ptr()));
    assert_eq!(mask, high_cus);
    let second = run(queue);
    ok!(h::hsa_amd_queue_set_priority(queue, HSA_AMD_QUEUE_PRIORITY_NORMAL));
    ok!(h::hsa_amd_queue_cu_set_mask(queue, 0, null()));
    if global.is_some() {
        ok!(h::hsa_amd_queue_cu_get_mask(queue, desc.mask_bits, mask.as_mut_ptr()));
        assert_eq!(mask, restricted);
    }
    let all = run(queue);
    drop(tracer);
    assert_eq!(*PRIORITIES.lock().unwrap(), [(hipSuccess, greatest), (hipSuccess, least), (hipSuccess, 0)]);
    assert!(first.is_disjoint(&second), "{first:?} {second:?}");
    assert!(all.len() > first.len().max(second.len()));
    if let Some((default, initially_full)) = default_queue {
        let initial = run(default);
        if initially_full {
            assert!(initial.len() > all.len(), "{initial:?} {all:?}");
        } else {
            assert_eq!(initial, all);
        }
        ok!(h::hsa_amd_queue_cu_set_mask(default, 0, null()));
        assert_eq!(run(default), all);
        ok!(h::hsa_queue_destroy(default));
    }

    ok!(h::hsa_signal_destroy(done));
    ok!(h::hsa_queue_destroy(queue));
    ok!(h::hsa_executable_destroy(exe));
    ok!(h::hsa_amd_memory_pool_free(output.cast()));
    ok!(h::hsa_amd_memory_pool_free(args.cast()));
}
