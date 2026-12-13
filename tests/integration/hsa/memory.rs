use super::*;

fn vmem_granularity() -> usize {
    use zlocm_hip_sys::{
        hipMemAllocationGranularityMinimum, hipMemAllocationProp, hipMemAllocationTypePinned, hipMemLocation,
        hipMemLocationTypeDevice, hipSuccess,
    };

    let prop = hipMemAllocationProp {
        type_: hipMemAllocationTypePinned,
        location: hipMemLocation { type_: hipMemLocationTypeDevice, id: 0 },
        ..Default::default()
    };
    let mut size = 0;
    assert_eq!(
        unsafe { amdhip64::hipMemGetAllocationGranularity(&mut size, &prop, hipMemAllocationGranularityMinimum) },
        hipSuccess
    );
    size
}

#[test]
fn vmem_map_and_free_share_reservation_ownership() {
    use zlocm_hip_sys::hipSuccess;

    let Some(o) = open(true) else { return };
    let gpu = pool_with(o.gpus[0], HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_COARSE_GRAINED);
    let size = vmem_granularity();
    let mut memory = hsa_amd_vmem_alloc_handle_t { handle: 0 };
    ok!(h::hsa_amd_vmem_handle_create(gpu, size, MEMORY_TYPE_NONE, 0, &mut memory));

    let mut foreign = null_mut();
    assert_eq!(unsafe { amdhip64::hipMemAddressReserve(&mut foreign, size, 0, null_mut(), 0) }, hipSuccess);
    assert_eq!(unsafe { h::hsa_amd_vmem_map(foreign, size, 0, memory, 0) }, HSA_STATUS_ERROR_INVALID_ARGUMENT);
    assert_eq!(unsafe { amdhip64::hipMemAddressFree(foreign, size) }, hipSuccess);

    for _ in 0..16 {
        let mut address = null_mut();
        ok!(h::hsa_amd_vmem_address_reserve(&mut address, size, 0, 0));
        assert_eq!(unsafe { h::hsa_amd_vmem_map(address, 2 * size, 0, memory, 0) }, HSA_STATUS_ERROR_INVALID_ARGUMENT);
        let start = address as usize;
        let ready = std::sync::Barrier::new(2);
        let (mapped, freed) = std::thread::scope(|scope| {
            let worker = scope.spawn(|| {
                ready.wait();
                unsafe { h::hsa_amd_vmem_map(start as *mut c_void, size, 0, memory, 0) }
            });
            ready.wait();
            let freed = unsafe { h::hsa_amd_vmem_address_free(address, size) };
            (worker.join().unwrap(), freed)
        });
        if mapped == HSA_STATUS_SUCCESS {
            assert_eq!(freed, HSA_STATUS_ERROR_RESOURCE_FREE);
            ok!(h::hsa_amd_vmem_unmap(address, size));
            ok!(h::hsa_amd_vmem_address_free(address, size));
        } else {
            assert_eq!(mapped, HSA_STATUS_ERROR_INVALID_ARGUMENT);
            assert_eq!(freed, HSA_STATUS_SUCCESS);
        }
    }
    ok!(h::hsa_amd_vmem_handle_release(memory));
}

#[test]
fn vmem_pointer_info_reports_the_mapping_and_agent_access() {
    let Some(o) = open(true) else { return };
    let gpu = o.gpus[0];
    let pool = pool_with(gpu, HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_COARSE_GRAINED);
    let size = vmem_granularity();
    let mut base = null_mut();
    let mut memory = hsa_amd_vmem_alloc_handle_t { handle: 0 };
    ok!(h::hsa_amd_vmem_address_reserve(&mut base, 2 * size, 0, 0));
    ok!(h::hsa_amd_vmem_handle_create(pool, size, MEMORY_TYPE_NONE, 0, &mut memory));
    let inside = base.cast::<u8>().wrapping_add(8).cast();
    let query = |allowed: Option<hsa_agent_t>| {
        let mut info =
            hsa_amd_pointer_info_t { size: size_of::<hsa_amd_pointer_info_t>() as u32, ..Default::default() };
        let mut count = u32::MAX;
        let mut owners = std::ptr::dangling_mut();
        ok!(h::hsa_amd_pointer_info(inside, &mut info, Some(libc::malloc), &mut count, &mut owners));
        if let Some(agent) = allowed {
            assert_eq!(count, 1);
            // SAFETY: HSA supplied one live agent and allocated the array with malloc.
            unsafe {
                assert_eq!((*owners).handle, agent.handle);
                libc::free(owners.cast());
            }
        } else {
            assert_eq!(count, 0);
            assert!(owners.is_null());
        }
        info
    };
    let reserved = query(None);
    assert_eq!(reserved.type_, HSA_EXT_POINTER_TYPE_RESERVED_ADDR);
    assert!(reserved.agentBaseAddress.is_null());
    assert_eq!(reserved.hostBaseAddress, base);
    assert_eq!(reserved.sizeInBytes, 2 * size);
    assert!(reserved.registered);

    ok!(h::hsa_amd_vmem_map(base, size, 0, memory, 0));
    assert_eq!(query(None).type_, HSA_EXT_POINTER_TYPE_HSA_VMEM);
    let read = hsa_amd_memory_access_desc_t { agent_handle: gpu, permissions: HSA_ACCESS_PERMISSION_RO };
    ok!(h::hsa_amd_vmem_set_access(base, size, &read, 1));
    let mapped = query(Some(gpu));
    assert_eq!(mapped.type_, HSA_EXT_POINTER_TYPE_HSA_VMEM);
    assert_eq!(mapped.agentBaseAddress, inside);
    assert_eq!(mapped.hostBaseAddress, inside);
    assert_eq!(mapped.sizeInBytes, size);
    assert_eq!(mapped.agentOwner.handle, gpu.handle);
    assert_eq!(mapped.global_flags, HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_COARSE_GRAINED);
    assert!(mapped.registered);

    ok!(h::hsa_amd_vmem_unmap(base, size));
    assert_eq!(query(None).type_, HSA_EXT_POINTER_TYPE_RESERVED_ADDR);
    ok!(h::hsa_amd_vmem_address_free(base, 2 * size));
    ok!(h::hsa_amd_vmem_handle_release(memory));
}

#[test]
fn vmem_access_updates_complete_mappings() {
    let Some(o) = open(true) else { return };
    let gpu = o.gpus[0];
    let pool = pool_with(gpu, HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_COARSE_GRAINED);
    let size = vmem_granularity();
    let mut base = null_mut();
    ok!(h::hsa_amd_vmem_address_reserve(&mut base, 3 * size, 0, 0));
    let at = |offset| base.cast::<u8>().wrapping_add(offset).cast();
    let (middle, hole) = (at(size), at(2 * size));
    let mut handle = hsa_amd_vmem_alloc_handle_t { handle: 0 };
    assert_eq!(
        unsafe { h::hsa_amd_vmem_handle_create(pool, size, hsa_amd_memory_type_t::MAX, 0, &mut handle) },
        HSA_STATUS_ERROR_INVALID_ARGUMENT
    );
    let lds = pools(gpu)
        .into_iter()
        .find(|&p| pool_u32(p, HSA_AMD_MEMORY_POOL_INFO_SEGMENT) == HSA_AMD_SEGMENT_GROUP)
        .unwrap();
    assert_eq!(
        unsafe { h::hsa_amd_vmem_handle_create(lds, size, MEMORY_TYPE_NONE, 0, &mut handle) },
        HSA_STATUS_ERROR_INVALID_ALLOCATION
    );
    assert_eq!(handle.handle, 0);
    ok!(h::hsa_amd_vmem_handle_create(pool, size, MEMORY_TYPE_NONE, 0, &mut handle));
    ok!(h::hsa_amd_vmem_map(base, size, 0, handle, 0));
    ok!(h::hsa_amd_vmem_map(middle, size, 0, handle, 0));
    ok!(h::hsa_amd_vmem_handle_release(handle));

    let none = hsa_amd_memory_access_desc_t { agent_handle: gpu, permissions: HSA_ACCESS_PERMISSION_NONE };
    let read = hsa_amd_memory_access_desc_t { agent_handle: gpu, permissions: HSA_ACCESS_PERMISSION_RO };
    let write = hsa_amd_memory_access_desc_t { agent_handle: gpu, permissions: HSA_ACCESS_PERMISSION_RW };
    let cpu = hsa_amd_memory_access_desc_t { agent_handle: o.cpu, permissions: HSA_ACCESS_PERMISSION_NONE };
    let set = |address, len, desc: &[hsa_amd_memory_access_desc_t]| unsafe {
        h::hsa_amd_vmem_set_access(address, len, desc.as_ptr(), desc.len())
    };
    let get = |address, agent| {
        let mut permission = hsa_access_permission_t::MAX;
        let status = unsafe { h::hsa_amd_vmem_get_access(address, &mut permission, agent) };
        (status, permission)
    };

    assert_eq!(get(base, gpu), (HSA_STATUS_SUCCESS, HSA_ACCESS_PERMISSION_NONE));
    assert_eq!(get(at(2 * size + 8), o.cpu), (HSA_STATUS_ERROR_INVALID_ALLOCATION, HSA_ACCESS_PERMISSION_NONE));
    assert_eq!(get(at(8), hsa_agent_t { handle: 0 }), (HSA_STATUS_ERROR_INVALID_AGENT, HSA_ACCESS_PERMISSION_NONE));
    assert_eq!(set(base, size, &[]), HSA_STATUS_ERROR_INVALID_ARGUMENT);
    assert_eq!(set(base, 0, &[cpu]), HSA_STATUS_ERROR_INVALID_ARGUMENT);
    assert_eq!(set(null_mut(), size, &[cpu]), HSA_STATUS_ERROR_INVALID_ARGUMENT);
    assert_eq!(set(base, 4 * size, &[read]), HSA_STATUS_ERROR_INVALID_ARGUMENT);
    assert_eq!(set(at(8), size, &[read]), HSA_STATUS_ERROR_INVALID_ALLOCATION);
    assert_eq!(set(hole, size, &[cpu]), HSA_STATUS_ERROR_INVALID_ALLOCATION);
    assert_eq!(set(base, 3 * size, &[read]), HSA_STATUS_ERROR_INVALID_ALLOCATION);
    assert_eq!(get(base, gpu), (HSA_STATUS_SUCCESS, HSA_ACCESS_PERMISSION_NONE));
    assert_eq!(get(middle, gpu), (HSA_STATUS_SUCCESS, HSA_ACCESS_PERMISSION_NONE));

    assert_eq!(set(base, size, &[write, cpu]), HSA_STATUS_SUCCESS);
    let source = 0xa5c9_8140u32;
    ok!(h::hsa_memory_copy(base, (&raw const source).cast(), size_of::<u32>()));
    assert_eq!(set(base, size + 1, &[none, cpu, read]), HSA_STATUS_SUCCESS);
    assert_eq!(get(at(size - 8), gpu), (HSA_STATUS_SUCCESS, HSA_ACCESS_PERMISSION_RO));
    assert_eq!(get(at(2 * size - 8), gpu), (HSA_STATUS_SUCCESS, HSA_ACCESS_PERMISSION_RO));
    assert_eq!(get(middle, o.cpu), (HSA_STATUS_SUCCESS, HSA_ACCESS_PERMISSION_NONE));
    let mut got = 0u32;
    ok!(h::hsa_memory_copy((&raw mut got).cast(), middle, size_of::<u32>()));
    assert_eq!(got, source);

    assert_eq!(set(middle, size, &[none]), HSA_STATUS_SUCCESS);
    assert_eq!(get(base, gpu), (HSA_STATUS_SUCCESS, HSA_ACCESS_PERMISSION_RO));
    assert_eq!(get(middle, gpu), (HSA_STATUS_SUCCESS, HSA_ACCESS_PERMISSION_NONE));
    ok!(h::hsa_amd_agents_allow_access(1, &gpu, null(), at(8)));
    assert_eq!(get(base, gpu), (HSA_STATUS_SUCCESS, HSA_ACCESS_PERMISSION_RW));
    assert_eq!(get(middle, gpu), (HSA_STATUS_SUCCESS, HSA_ACCESS_PERMISSION_RW));
    assert_eq!(unsafe { h::hsa_amd_agents_allow_access(1, &gpu, null(), hole) }, HSA_STATUS_ERROR_INVALID_ALLOCATION);
    ok!(h::hsa_amd_vmem_unmap(base, 2 * size));
    assert_eq!(get(base, gpu), (HSA_STATUS_ERROR_INVALID_ALLOCATION, HSA_ACCESS_PERMISSION_NONE));
    assert_eq!(unsafe { h::hsa_amd_vmem_handle_release(handle) }, HSA_STATUS_ERROR_INVALID_ALLOCATION);
    ok!(h::hsa_amd_vmem_address_free(base, 3 * size));
}

#[test]
fn vmem_deallocation_callbacks_receive_the_registered_address() {
    use std::sync::atomic::AtomicUsize;

    unsafe extern "C" fn released(address: *mut c_void, data: *mut c_void) {
        // SAFETY: the test keeps the callback's output alive until the reservation has been freed.
        unsafe { &*data.cast::<AtomicUsize>() }.store(address as usize, Ordering::Release);
    }

    let Some(_o) = open(false) else { return };
    let size = usize::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).unwrap();
    let mut base = null_mut();
    ok!(h::hsa_amd_vmem_address_reserve(&mut base, size, 0, HSA_AMD_VMEM_ADDRESS_NO_REGISTER as u64));
    let delivered = AtomicUsize::new(0);
    let removed = AtomicUsize::new(0);
    let first = base.cast::<u8>().wrapping_add(16).cast();
    let second = base.cast::<u8>().wrapping_add(32).cast();
    ok!(h::hsa_amd_register_deallocation_callback(first, Some(released), (&raw const delivered).cast_mut().cast()));
    ok!(h::hsa_amd_register_deallocation_callback(second, Some(released), (&raw const removed).cast_mut().cast()));
    ok!(h::hsa_amd_deregister_deallocation_callback(second, Some(released)));
    assert_eq!(unsafe { h::hsa_amd_vmem_address_free(base, size * 2) }, HSA_STATUS_ERROR_INVALID_ARGUMENT);
    assert_eq!(delivered.load(Ordering::Acquire), 0);
    ok!(h::hsa_amd_vmem_address_free(base, size));
    assert_eq!(delivered.load(Ordering::Acquire), first as usize);
    assert_eq!(removed.load(Ordering::Acquire), 0);
}

#[test]
fn pool_allocations_copies_and_fills() {
    let Some(o) = open(true) else { return };
    let g = o.gpus[0];
    let system = pool_with(o.cpu, HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_FINE_GRAINED);
    let vram = pool_with(g, HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_COARSE_GRAINED);
    const N: usize = 4096;
    let host: *mut u32 = alloc(system, N);
    let dev: *mut u32 = alloc(vram, N);
    let back: *mut u32 = alloc(system, N);
    let h = unsafe { std::slice::from_raw_parts_mut(host, N) };
    let b = unsafe { std::slice::from_raw_parts_mut(back, N) };
    for (i, x) in h.iter_mut().enumerate() {
        *x = i as u32 * 3;
    }
    ok!(h::hsa_memory_copy(dev.cast(), host.cast(), N * 4));
    ok!(h::hsa_memory_copy(back.cast(), dev.cast(), N * 4));
    assert_eq!(h, b);
    // A fill of device memory, then an asynchronous copy that waits for its dependency.
    ok!(h::hsa_amd_memory_fill(dev.cast(), 0xabcd, N));
    let (dep, done) = (signal(1), signal(1));
    let mut deps = [dep];
    ok!(h::hsa_amd_memory_async_copy(back.cast(), o.cpu, dev.cast(), g, N * 4, 1, deps.as_mut_ptr(), done));
    assert_eq!(
        unsafe { h::hsa_signal_wait_scacquire(done, HSA_SIGNAL_CONDITION_EQ, 0, freq() / 20, HSA_WAIT_STATE_BLOCKED) },
        1
    );
    assert_eq!(b[0], 0);
    unsafe { h::hsa_signal_store_screlease(dep, 0) };
    assert_eq!(
        unsafe { h::hsa_signal_wait_scacquire(done, HSA_SIGNAL_CONDITION_EQ, 0, u64::MAX, HSA_WAIT_STATE_BLOCKED) },
        0
    );
    assert!(b.iter().all(|&x| x == 0xabcd));
    // Pointer information of a VRAM allocation, inside it.
    let mut info = hsa_amd_pointer_info_t { size: size_of::<hsa_amd_pointer_info_t>() as u32, ..Default::default() };
    ok!(h::hsa_amd_pointer_info(dev.wrapping_add(10).cast(), &mut info, None, null_mut(), null_mut()));
    assert_eq!(info.type_, HSA_EXT_POINTER_TYPE_HSA);
    assert_eq!(info.agentBaseAddress, dev.cast());
    assert_eq!(info.sizeInBytes, N * 4);
    assert_eq!(info.agentOwner.handle, g.handle);
    ok!(h::hsa_amd_pointer_info_set_userdata(dev.cast(), 7 as *mut c_void));
    ok!(h::hsa_amd_pointer_info(dev.cast(), &mut info, None, null_mut(), null_mut()));
    assert_eq!(info.userData as usize, 7);
    // Locked host memory: its device address reaches it.
    let mut plain = vec![5u32; N];
    let mut agent_ptr: *mut c_void = null_mut();
    ok!(h::hsa_amd_memory_lock(plain.as_mut_ptr().cast(), N * 4, null_mut(), 0, &mut agent_ptr));
    ok!(h::hsa_memory_copy(dev.cast(), agent_ptr, N * 4));
    ok!(h::hsa_amd_pointer_info(plain.as_ptr().cast(), &mut info, None, null_mut(), null_mut()));
    assert_eq!(info.type_, HSA_EXT_POINTER_TYPE_LOCKED);
    ok!(h::hsa_amd_memory_unlock(plain.as_mut_ptr().cast()));
    ok!(h::hsa_memory_copy(back.cast(), dev.cast(), N * 4));
    assert!(b.iter().all(|&x| x == 5));
    // Deallocation callbacks run when the memory is freed.
    static FREED: AtomicU32 = AtomicU32::new(0);
    unsafe extern "C" fn freed(_: *mut c_void, data: *mut c_void) {
        FREED.store(data as u32, Ordering::Release);
    }
    ok!(h::hsa_amd_register_deallocation_callback(dev.cast(), Some(freed), 3 as *mut c_void));
    ok!(h::hsa_amd_memory_pool_free(dev.cast()));
    assert_eq!(FREED.load(Ordering::Acquire), 3);
    assert_eq!(unsafe { h::hsa_amd_memory_pool_free(dev.cast()) }, HSA_STATUS_ERROR_INVALID_ALLOCATION);
    let mut x: *mut c_void = null_mut();
    assert_eq!(unsafe { h::hsa_amd_memory_pool_allocate(vram, 0, 0, &mut x) }, HSA_STATUS_ERROR_INVALID_ARGUMENT);
    ok!(h::hsa_amd_memory_pool_free(host.cast()));
    ok!(h::hsa_amd_memory_pool_free(back.cast()));
}

#[test]
fn exports_gpu_pool_as_a_dma_buf() {
    let Some(o) = open(true) else { return };
    let d = zlocm_cuda::driver().unwrap();
    let device = (0..o.gpus.len()).find(|&device| {
        let mut native = 0;
        // SAFETY: these CUDA devices back the enumerated HSA GPU agents.
        (unsafe { (d.cuDeviceGetAttribute)(&mut native, zlocm_cuda::attr::DMA_BUF_SUPPORTED, device as i32) == 0 })
            && native != 0
    });
    let mut supported = false;
    ok!(h::hsa_system_get_info(HSA_AMD_SYSTEM_INFO_DMABUF_SUPPORTED, (&raw mut supported).cast()));
    assert_eq!(supported, device.is_some());
    let Some(device) = device else { return };

    let gpu = pool_with(o.gpus[device], HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_COARSE_GRAINED);
    let host = pool_with(o.cpu, HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_FINE_GRAINED);
    let p = alloc::<u32>(gpu, 4097);
    let cpu = alloc::<u32>(host, 1);
    let size = 4097 * size_of::<u32>();
    const WORD: u32 = 0x8742_ec51;
    ok!(h::hsa_amd_memory_fill(p.cast(), WORD, 4097));
    let mut fd = -1;
    let mut offset = u64::MAX;
    let subrange = p.wrapping_add(1025);
    assert_eq!(
        unsafe { h::hsa_amd_portable_export_dmabuf(cpu.cast(), 4, &mut fd, &mut offset) },
        HSA_STATUS_ERROR_INVALID_AGENT
    );
    assert_eq!(
        unsafe { h::hsa_amd_portable_export_dmabuf(subrange.cast(), usize::MAX, &mut fd, &mut offset) },
        HSA_STATUS_ERROR_INVALID_ALLOCATION
    );
    assert_eq!((fd, offset), (-1, u64::MAX));

    ok!(h::hsa_amd_portable_export_dmabuf_v2(subrange.cast(), 3, &mut fd, &mut offset, 0));
    assert_eq!(offset, 4100);
    // SAFETY: all three calls below use a live caller-owned file descriptor.
    let exported = unsafe { libc::lseek(fd, 0, libc::SEEK_END) };
    let fd_flags = unsafe { libc::fcntl(fd, libc::F_GETFD) };
    assert!(exported >= size as i64);
    assert!(fd_flags >= 0 && fd_flags & libc::FD_CLOEXEC != 0);
    let info = std::fs::read_to_string(format!("/proc/self/fdinfo/{fd}")).unwrap();
    assert!(info.lines().any(|line| line.starts_with("exp_name:") && line.contains("nv_dmabuf")));

    // The Linux dma-buf API returns a sync-file for this allocation's reservation object.
    let mut sync = [1i32, -1];
    const DMA_BUF_IOCTL_EXPORT_SYNC_FILE: libc::c_ulong = 0xc008_6202;
    // SAFETY: the ioctl takes flags and one descriptor output, both 32 bits.
    if unsafe { libc::ioctl(fd, DMA_BUF_IOCTL_EXPORT_SYNC_FILE, sync.as_mut_ptr()) } == 0 {
        assert!(std::fs::read_link(format!("/proc/self/fd/{}", sync[1])).unwrap().ends_with("anon_inode:sync_file"));
        // SAFETY: the successful ioctl gave this caller ownership of the sync file.
        assert_eq!(unsafe { libc::close(sync[1]) }, 0);
    }
    ok!(h::hsa_memory_copy(cpu.cast(), subrange.cast(), 4));
    // SAFETY: the preceding copy completed before reading the initialized CPU word.
    assert_eq!(unsafe { cpu.read() }, WORD);

    ok!(h::hsa_amd_memory_pool_free(cpu.cast()));
    ok!(h::hsa_amd_memory_pool_free(p.cast()));
    // SAFETY: the exported descriptor is independent of the GPU VA and remains open.
    assert_eq!(unsafe { libc::lseek(fd, 0, libc::SEEK_END) }, exported);
    ok!(h::hsa_amd_portable_close_dmabuf(fd));
    assert_eq!(unsafe { libc::fcntl(fd, libc::F_GETFD) }, -1);
}

#[test]
fn svm_discard_reclaims_pages_used_by_a_gpu() {
    use amdhip64::{hipDeviceGetAttribute, hipMemPrefetchAsync, hipStreamSynchronize};
    use zlocm_hip_sys::{hipDeviceAttributePageableMemoryAccess, hipSuccess};

    unsafe extern "C" {
        fn hsa_amd_svm_discard_batch_async(
            pointers: *mut *mut c_void,
            sizes: *mut usize,
            count: u32,
            dep_count: u32,
            dependencies: *const hsa_signal_t,
            completion: hsa_signal_t,
        ) -> hsa_status_t;
    }

    let Some(o) = open(true) else { return };
    let mut pageable = 0;
    assert_eq!(unsafe { hipDeviceGetAttribute(&mut pageable, hipDeviceAttributePageableMemoryAccess, 0) }, hipSuccess);
    if pageable == 0 {
        return;
    }
    let mut size = 2 << 20;
    let mut address = null_mut();
    ok!(h::hsa_amd_vmem_address_reserve_align(
        &mut address,
        size,
        0,
        size as u64,
        HSA_AMD_VMEM_ADDRESS_NO_REGISTER as u64
    ));
    unsafe { address.cast::<u32>().write(u32::MAX) };

    let g = o.gpus[0];
    let code: &[u8] = if name(g, HSA_AGENT_INFO_NAME) == "gfx1250" {
        include_bytes!("../../data/gfx1250/basic.co")
    } else {
        include_bytes!("../../data/gfx950/basic.co")
    };
    let exe = executable_from(g, code);
    let (object, size_args) = kernel(exe, g, c"index_2d.kd");
    let args = alloc::<u8>(pool_with(o.cpu, HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_KERNARG_INIT), size_args as usize);
    unsafe {
        std::ptr::write_bytes(args, 0, size_args as usize);
        args.cast::<*mut c_void>().write(address);
        args.add(8).cast::<i32>().write(1);
    }
    let mut q = null_mut();
    ok!(h::hsa_queue_create(g, 64, HSA_QUEUE_TYPE_MULTI, None, null_mut(), u32::MAX, u32::MAX, &mut q));
    let done = signal(1);
    let packet = hsa_kernel_dispatch_packet_t {
        workgroup_size_x: 1,
        workgroup_size_y: 1,
        workgroup_size_z: 1,
        grid_size_x: 1,
        grid_size_y: 1,
        grid_size_z: 1,
        kernel_object: object,
        kernarg_address: args.cast(),
        completion_signal: done,
        ..Default::default()
    };
    let wait = || unsafe {
        h::hsa_signal_wait_scacquire(done, HSA_SIGNAL_CONDITION_LT, 1, 5 * freq(), HSA_WAIT_STATE_BLOCKED)
    };
    publish(q, packet, header(HSA_PACKET_TYPE_KERNEL_DISPATCH) | 1 << 16);
    assert_eq!(wait(), 0);
    assert_eq!(unsafe { address.cast::<u32>().read() }, 0);
    assert_eq!(unsafe { hipMemPrefetchAsync(address, size, 0, null_mut()) }, hipSuccess);
    assert_eq!(unsafe { hipStreamSynchronize(null_mut()) }, hipSuccess);
    let dependency = signal(1);
    unsafe { h::hsa_signal_store_screlease(done, 1) };
    ok!(hsa_amd_svm_discard_batch_async(&mut address, &mut size, 1, 1, &dependency, done));
    assert_eq!(unsafe { h::hsa_signal_load_scacquire(done) }, 1);
    unsafe { h::hsa_signal_store_screlease(dependency, 0) };
    assert_eq!(wait(), 0);

    ok!(h::hsa_signal_destroy(dependency));
    ok!(h::hsa_signal_destroy(done));
    ok!(h::hsa_queue_destroy(q));
    ok!(h::hsa_amd_memory_pool_free(args.cast()));
    ok!(h::hsa_executable_destroy(exe));
    ok!(h::hsa_amd_vmem_address_free(address, size));
}
