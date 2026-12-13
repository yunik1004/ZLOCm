use super::*;
use std::fs::OpenOptions;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileExt, OpenOptionsExt};
use std::path::PathBuf;

#[test]
fn ais_transfers_gpu_buffers_and_reports_direct_io_status() {
    let Some(o) = open(true) else { return };
    const OFFSET: u64 = 4096;
    const SIZE: usize = 128 * 1024;
    let pool = pool_with(o.gpus[0], HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_COARSE_GRAINED);
    let before = alloc::<u8>(pool, SIZE + 4096);
    let device = before.wrapping_add(4096);
    let input: Vec<_> = (0..SIZE).map(|i| u8::try_from(i % 239).unwrap()).collect();
    ok!(h::hsa_memory_copy(device.cast(), input.as_ptr().cast(), SIZE));

    struct RemoveFile(PathBuf);
    impl Drop for RemoveFile {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let direct = std::env::var_os("ZLOCM_TEST_AIS_DIRECT_DIRECTORY").map(PathBuf::from);
    let directory = direct.clone().unwrap_or_else(std::env::temp_dir);
    let path = directory.join(format!("zlocm-ais-{}", std::process::id()));
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .custom_flags(if direct.is_some() { libc::O_DIRECT } else { 0 })
        .open(&path)
        .unwrap();
    let _remove_file = RemoveFile(path.clone());

    let handle = hsa_amd_ais_file_handle_t {
        __bindgen_anon_1: hsa_amd_ais_file_handle_s__bindgen_ty_1 { fd: file.as_raw_fd() },
    };
    let (mut count, mut status) = (u64::MAX, i32::MAX);
    assert_eq!(
        unsafe { h::hsa_amd_ais_file_write(handle, device.cast(), SIZE as u64 + 1, 0, &mut count, &mut status) },
        HSA_STATUS_ERROR_INVALID_ALLOCATION
    );
    assert_eq!((count, status), (u64::MAX, i32::MAX));

    let result = unsafe {
        h::hsa_amd_ais_file_write(handle, device.cast(), SIZE as u64, OFFSET as i64, &mut count, &mut status)
    };
    let strict = std::env::var_os("HIPFILE_ALLOW_COMPAT_MODE").is_some_and(|value| value == "false" || value == "0");
    if strict && (direct.is_none() || result == HSA_STATUS_ERROR) {
        assert_eq!(result, HSA_STATUS_ERROR);
        assert_eq!((count, status), (0, -libc::ENODEV));
        assert_eq!(file.metadata().unwrap().len(), 0);
        if direct.is_some() {
            eprintln!("cuFile could not register or transfer through this direct storage path");
        }
    } else {
        assert_eq!(result, HSA_STATUS_SUCCESS);
        assert_eq!((count, status), (SIZE as u64, 0));
        let mut written = vec![0; SIZE];
        let host = std::fs::File::open(&path).unwrap();
        host.read_exact_at(&mut written, OFFSET).unwrap();
        assert_eq!(written, input);

        // A buffered read can report EOF partway through its last staging chunk.
        if direct.is_none() {
            file.set_len(OFFSET + SIZE as u64 - 7).unwrap();
        }
        written.fill(0xff);
        ok!(h::hsa_memory_copy(device.cast(), written.as_ptr().cast(), SIZE));
        ok!(h::hsa_amd_ais_file_read(handle, device.cast(), SIZE as u64, OFFSET as i64, &mut count, &mut status));
        let expected = if direct.is_some() { SIZE } else { SIZE - 7 };
        assert_eq!((count, status), (expected as u64, 0));
        ok!(h::hsa_memory_copy(written.as_mut_ptr().cast(), device.cast(), SIZE));
        assert_eq!(&written[..expected], &input[..expected]);
        assert!(written[expected..].iter().all(|byte| *byte == 0xff));

        if direct.is_none() {
            let append = OpenOptions::new().append(true).open(&path).unwrap();
            let append_handle = hsa_amd_ais_file_handle_t {
                __bindgen_anon_1: hsa_amd_ais_file_handle_s__bindgen_ty_1 { fd: append.as_raw_fd() },
            };
            let length = file.metadata().unwrap().len();
            let mut page = [0; OFFSET as usize];
            let target = 2 * OFFSET;
            let result = unsafe {
                h::hsa_amd_ais_file_write(append_handle, device.cast(), OFFSET, target as i64, &mut count, &mut status)
            };
            assert_eq!(file.metadata().unwrap().len(), length, "AIS must preserve the explicit file offset");
            assert_ne!(unsafe { libc::fcntl(append.as_raw_fd(), libc::F_GETFL) } & libc::O_APPEND, 0);
            host.read_exact_at(&mut page, target).unwrap();
            if result == HSA_STATUS_SUCCESS {
                assert_eq!((count, status), (OFFSET, 0));
                assert_eq!(page, input[..OFFSET as usize]);
            } else {
                assert_eq!(result, HSA_STATUS_ERROR);
                assert_eq!(count, 0);
                assert!(matches!(-status, libc::ENOSYS | libc::EOPNOTSUPP | libc::EINVAL));
                assert_eq!(page, input[OFFSET as usize..target as usize]);
            }
        }
    }
    ok!(h::hsa_amd_memory_pool_free(before.cast()));
}
