use super::*;
use std::mem::{offset_of, size_of};

#[test]
fn rocm_714_descriptor_layouts_follow_the_sdk_headers() {
    assert_eq!(
        (size_of::<CopyOperation>(), offset_of!(CopyOperation, wait), offset_of!(CopyOperation, signal)),
        (128, 64, 96)
    );
    assert_eq!(
        (
            size_of::<QueueDescriptor>(),
            offset_of!(QueueDescriptor, compute),
            offset_of!(QueueDescriptor, traffic_class)
        ),
        (96, 40, 72)
    );
    assert_eq!((size_of::<ImageDescriptorV2>(), offset_of!(ImageDescriptorV2, mipmap_levels)), (56, 48));
    assert_eq!((size_of::<ExternalSemaphore>(), size_of::<ExternalSemaphoreDescriptor>()), (8, 16));
    assert_eq!(size_of::<FabricHandle>(), 16);
}

#[test]
fn invalid_queue_descriptor_clears_its_output() {
    let mut desc = QueueDescriptor {
        version: 2,
        flags: 0,
        engine_type: 0,
        reserved_header: [0; 3],
        queue_size_bytes: 256,
        priority: HSA_AMD_QUEUE_PRIORITY_NORMAL,
        callback: None,
        callback_data: null_mut(),
        queue: std::ptr::dangling_mut(),
        compute: ComputeQueue {
            cu_mask: std::ptr::null(),
            queue_type: HSA_QUEUE_TYPE_MULTI,
            private_segment_size: 0,
            cu_mask_count: 0,
            reserved: [0; 3],
        },
        traffic_class: 0,
        reserved: [0; 20],
    };
    assert_eq!(create_queue(hsa_agent_t { handle: 0 }, &mut desc), HSA_STATUS_ERROR_INVALID_ARGUMENT);
    assert!(desc.queue.is_null());
    desc.version = 1;
    desc.engine_type = 1;
    assert_eq!(create_queue(hsa_agent_t { handle: 0 }, &mut desc), HSA_STATUS_ERROR_INVALID_QUEUE_CREATION);
}
