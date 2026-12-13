use super::*;
use std::mem::{offset_of, size_of};

#[test]
fn pid_grouped_process_layout_matches_amd_smi_26_5() {
    assert_eq!(size_of::<amdsmi_proc_gpu_entry_t>(), 192);
    assert_eq!(offset_of!(amdsmi_proc_info_by_pid_t, gpus), 520);
    assert_eq!(size_of::<amdsmi_proc_info_by_pid_t>(), 6664);
}

#[test]
fn fabric_names_do_not_depend_on_smi_initialization() {
    for (id, expected) in
        [(1, c"IFOE_SDP_TX_PACK_WR_REQ"), (4097, c"IFOE_WENG_BSTATE_FREE_BLK_DELAY_REQ"), (u64::MAX, c"UNKNOWN")]
    {
        // SAFETY: the entry point returns a static C string.
        let actual = unsafe { CStr::from_ptr(amdsmi_fabric_telem_id_to_string(id)) };
        assert_eq!(actual, expected);
    }
}
