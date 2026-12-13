use super::*;
use zlocm_hip_sys::{HIP_API_ID_hipExtModuleLaunchKernel, hip_api_data_t};

const USE_COUNT: hsa_queue_info_attribute_t = 2;
const HW_ID: hsa_queue_info_attribute_t = 3;
type Callback = unsafe extern "C" fn(hsa_status_t, *mut hsa_queue_t, *mut c_void);

unsafe extern "C" {
    fn hsa_amd_counted_queue_acquire(
        agent: hsa_agent_t,
        kind: hsa_queue_type_t,
        priority: hsa_amd_queue_priority_t,
        callback: Option<Callback>,
        data: *mut c_void,
        flags: u64,
        queue: *mut *mut hsa_queue_t,
    ) -> hsa_status_t;
    fn hsa_amd_counted_queue_release(queue: *mut hsa_queue_t) -> hsa_status_t;
    fn hipRegisterTracerCallback(callback: *const c_void);
}

fn info(q: *mut hsa_queue_t, attr: hsa_queue_info_attribute_t) -> u32 {
    let mut value = 0;
    ok!(h::hsa_amd_queue_get_info(q, attr, (&raw mut value).cast()));
    value
}

#[repr(C)]
struct TraceData {
    api: hip_api_data_t,
    begin: u64,
    data: u64,
    enter: Option<unsafe extern "C" fn(u32, *mut TraceData)>,
    exit: Option<unsafe extern "C" fn(u32, *mut TraceData)>,
}

static STREAMS: Mutex<Vec<usize>> = Mutex::new(Vec::new());
static FAULT: Mutex<Option<(hsa_status_t, u64, usize)>> = Mutex::new(None);

unsafe extern "C" fn fault(status: hsa_status_t, queue: *mut hsa_queue_t, data: *mut c_void) {
    // SAFETY: the processor invokes the error callback with its live backing queue.
    *FAULT.lock().unwrap() = Some((status, unsafe { (*queue).id }, data as usize));
}

fn exercise_callback(gpu: hsa_agent_t) {
    *FAULT.lock().unwrap() = None;
    let queues: [_; 3] = std::array::from_fn(|i| {
        let mut q = null_mut();
        ok!(hsa_amd_counted_queue_acquire(
            gpu,
            HSA_QUEUE_TYPE_MULTI,
            HSA_AMD_QUEUE_PRIORITY_LOW,
            Some(fault),
            (i + 1) as *mut c_void,
            0,
            &mut q,
        ));
        q
    });
    // An invalid packet reaches host validation only. ROCr installs the first acquirer's callback on the ring.
    publish(queues[2], [0u32; 16], header(0x7f));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let result = loop {
        if let Some(result) = *FAULT.lock().unwrap() {
            break result;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    };
    assert_eq!(result, (HSA_STATUS_ERROR_INVALID_PACKET_FORMAT, unsafe { (*queues[0]).id }, 1));
    for q in queues {
        ok!(hsa_amd_counted_queue_release(q));
    }
}

unsafe extern "C" fn trace_stream(_: u32, data: *mut TraceData) {
    // SAFETY: the tracer installs this callback only for hipExtModuleLaunchKernel.
    let stream = unsafe { (*data).api.args.hipExtModuleLaunchKernel.hStream };
    STREAMS.lock().unwrap().push(stream as usize);
}

unsafe extern "C" fn trace(domain: u32, operation: u32, data: *mut c_void) -> i32 {
    if domain != 3 || operation != HIP_API_ID_hipExtModuleLaunchKernel {
        return -1;
    }
    // SAFETY: the HIP API tracer's data is writable during the callback.
    unsafe { (*data.cast::<TraceData>()).enter = Some(trace_stream) };
    0
}

fn wait(done: hsa_signal_t) {
    assert_eq!(
        unsafe { h::hsa_signal_wait_scacquire(done, HSA_SIGNAL_CONDITION_EQ, 0, 10 * freq(), HSA_WAIT_STATE_BLOCKED) },
        0
    );
}

fn exercise_rings(o: &Open, gpu: hsa_agent_t, a: *mut hsa_queue_t, b: *mut hsa_queue_t, c: *mut hsa_queue_t) {
    const BLOCKS: usize = 128;
    let exe = executable_from(gpu, include_bytes!("../../data/gfx950/system.co"));
    let (object, bytes) = kernel(exe, gpu, c"smid.kd");
    let system = pool_with(o.cpu, HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_FINE_GRAINED);
    let kernarg = pool_with(o.cpu, HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_KERNARG_INIT);
    let slots: [(_, _, _); 3] = std::array::from_fn(|_| {
        let output = alloc::<u32>(system, BLOCKS);
        let args = alloc::<u8>(kernarg, bytes as usize);
        // SAFETY: the live allocations have exactly the packet's argument and output sizes.
        unsafe {
            std::ptr::write_bytes(output, 0xff, BLOCKS);
            std::ptr::write_bytes(args, 0, bytes as usize);
            args.cast::<*mut u32>().write(output);
        }
        (output, args, signal(1))
    });
    let dispatch = |queue, slot: usize| {
        let (_, args, done) = slots[slot];
        let packet = hsa_kernel_dispatch_packet_t {
            workgroup_size_x: 64,
            workgroup_size_y: 1,
            workgroup_size_z: 1,
            grid_size_x: (64 * BLOCKS) as u32,
            grid_size_y: 1,
            grid_size_z: 1,
            kernel_object: object,
            kernarg_address: args.cast(),
            completion_signal: done,
            ..Default::default()
        };
        publish(queue, packet, header(HSA_PACKET_TYPE_KERNEL_DISPATCH) | (1 << 16));
    };
    let gate = signal(1);
    let mut before = hsa_barrier_and_packet_t::default();
    before.dep_signal[0] = gate;
    publish(a, before, header(HSA_PACKET_TYPE_BARRIER_AND));
    dispatch(a, 0);
    assert_eq!(unsafe { h::hsa_queue_load_write_index_scacquire(c) }, 2);
    ok!(hsa_amd_counted_queue_release(a));
    assert_eq!(unsafe { hsa_amd_counted_queue_release(a) }, HSA_STATUS_ERROR_INVALID_ARGUMENT);
    assert_eq!(info(c, USE_COUNT), 1);

    struct Tracer;
    impl Drop for Tracer {
        fn drop(&mut self) {
            unsafe { hipRegisterTracerCallback(null()) };
        }
    }
    STREAMS.lock().unwrap().clear();
    unsafe { hipRegisterTracerCallback(trace as *const c_void) };
    let tracer = Tracer;
    dispatch(b, 1);
    wait(slots[1].2);
    // c's packet occupies a later slot in the same ring and must wait for the retired alias's barrier.
    dispatch(c, 2);
    assert_eq!(unsafe { h::hsa_queue_load_write_index_scacquire(c) }, 3);
    assert_eq!(unsafe { h::hsa_signal_load_scacquire(slots[2].2) }, 1);
    unsafe { h::hsa_signal_store_screlease(gate, 0) };
    wait(slots[0].2);
    wait(slots[2].2);
    drop(tracer);
    let used = STREAMS.lock().unwrap();
    assert_eq!(used.len(), 3);
    assert_eq!(used[1], used[2]);
    assert_ne!(used[0], used[1]);
    drop(used);
    for (output, args, done) in slots {
        assert!(unsafe { std::slice::from_raw_parts(output, BLOCKS) }.iter().all(|&v| v != u32::MAX));
        let mut times = hsa_amd_profiling_dispatch_time_t::default();
        ok!(h::hsa_amd_profiling_get_dispatch_time(gpu, done, &mut times));
        assert!(times.start > 0 && times.end >= times.start);
        ok!(h::hsa_signal_destroy(done));
        ok!(h::hsa_amd_memory_pool_free(output.cast()));
        ok!(h::hsa_amd_memory_pool_free(args.cast()));
    }
    ok!(h::hsa_signal_destroy(gate));
    ok!(h::hsa_executable_destroy(exe));
}

#[test]
fn counted_queues_share_aql_rings_and_keep_published_work() {
    const CHILD: &str = "ZLOCM_TEST_COUNTED_QUEUES";
    if std::env::var_os(CHILD).is_none() {
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "counted::counted_queues_share_aql_rings_and_keep_published_work", "--nocapture"])
            .env(CHILD, "1")
            .env("GPU_MAX_HW_QUEUES", "2")
            .env("HSA_COUNTED_QUEUE_SIZE", "128")
            .status()
            .unwrap();
        assert!(child.success());
        return;
    }

    let Some(o) = open(true) else { return };
    let gpu = o.gpus[0];
    if name(gpu, HSA_AGENT_INFO_NAME) != "gfx950" {
        return;
    }
    let acquire = |priority| {
        let mut q = null_mut();
        ok!(hsa_amd_counted_queue_acquire(gpu, HSA_QUEUE_TYPE_MULTI, priority, None, null_mut(), 7, &mut q));
        assert_eq!(unsafe { (*q).size }, 128);
        q
    };
    let normal = HSA_AMD_QUEUE_PRIORITY_NORMAL;
    let [a, b, c] = std::array::from_fn(|_| acquire(normal));
    assert!(a != b && a != c && b != c);
    assert_eq!(unsafe { (*a).base_address }, unsafe { (*c).base_address });
    assert_ne!(unsafe { (*a).base_address }, unsafe { (*b).base_address });
    assert_eq!(unsafe { ((*a).id, (*a).doorbell_signal.handle) }, unsafe { ((*c).id, (*c).doorbell_signal.handle) });
    let (first, second) = (info(a, HW_ID), info(b, HW_ID));
    assert_ne!(first, second);
    assert_eq!(info(c, HW_ID), first);
    assert_eq!([info(a, USE_COUNT), info(b, USE_COUNT), info(c, USE_COUNT)], [2, 1, 2]);
    let hi = acquire(HSA_AMD_QUEUE_PRIORITY_HIGH);
    assert!(![first, second].contains(&info(hi, HW_ID)));
    ok!(hsa_amd_counted_queue_release(hi));

    let invalid_queue = HSA_STATUS_ERROR_INVALID_QUEUE;
    assert_eq!(unsafe { h::hsa_amd_queue_set_priority(a, normal) }, invalid_queue);
    assert_eq!(unsafe { h::hsa_amd_queue_cu_set_mask(a, 0, null()) }, invalid_queue);
    assert_eq!(unsafe { h::hsa_queue_destroy(a) }, invalid_queue);
    let mut own = null_mut();
    ok!(h::hsa_queue_create(gpu, 64, HSA_QUEUE_TYPE_MULTI, None, null_mut(), 0, 0, &mut own));
    assert_eq!(info(own, USE_COUNT), u32::MAX);
    assert_eq!(info(own, HW_ID), unsafe { (*own).id as u32 });
    assert_eq!(unsafe { hsa_amd_counted_queue_release(own) }, HSA_STATUS_ERROR);
    ok!(h::hsa_queue_destroy(own));

    exercise_rings(&o, gpu, a, b, c);
    exercise_callback(gpu);
    assert_eq!(info(c, USE_COUNT), 1);
    ok!(hsa_amd_counted_queue_release(b));
    let d = acquire(normal);
    assert_eq!(info(d, HW_ID), second);
    ok!(hsa_amd_counted_queue_release(c));
    ok!(hsa_amd_counted_queue_release(d));
    let retained = acquire(normal);
    assert_eq!(info(retained, HW_ID), first);

    // Final shutdown retires outstanding handles and the otherwise-idle hardware streams.
    drop(o);
    let Some(_o) = open(true) else { unreachable!() };
    let mut value = 0u32;
    assert_eq!(
        unsafe { h::hsa_amd_queue_get_info(retained, USE_COUNT, (&raw mut value).cast()) },
        HSA_STATUS_ERROR_INVALID_ARGUMENT,
    );
    let new = acquire(normal);
    assert!(![first, second].contains(&info(new, HW_ID)));
    ok!(hsa_amd_counted_queue_release(new));
}
