use super::*;
use std::ptr::null_mut;

#[path = "../common/offload.rs"]
mod fixtures;

#[test]
fn loads_a_single_offload_record_through_module_and_library_apis() {
    let gfx950 = include_bytes!("../../data/gfx950/basic.co");
    let gfx1250 = include_bytes!("../../data/gfx1250/basic.co");
    let image = fixtures::pack(2, &[(1, gfx950), (1, gfx1250)]);
    let code = image.as_ptr().cast();
    let (mut module, mut function, mut library) = (null_mut(), null_mut(), null_mut());
    // SAFETY: the record is complete and remains live while the HIP calls read it. The handles are valid on success.
    unsafe {
        assert_eq!(crate::hipModuleLoadData(&mut module, code), hipSuccess);
        assert_eq!(crate::hipModuleGetFunction(&mut function, module, c"add_one".as_ptr()), hipSuccess);
        assert_eq!(crate::hipModuleUnload(module), hipSuccess);

        assert_eq!(crate::hipModuleLoadDataEx(&mut module, code, 0, null_mut(), null_mut()), hipSuccess);
        assert_eq!(crate::hipModuleGetFunction(&mut function, module, c"add_one".as_ptr()), hipSuccess);
        assert_eq!(crate::hipModuleUnload(module), hipSuccess);

        assert_eq!(
            crate::hipLibraryLoadData(&mut library, code, null_mut(), null_mut(), 0, null_mut(), null_mut(), 0),
            hipSuccess
        );
        let mut kernel = null_mut();
        assert_eq!(crate::hipLibraryGetKernel(&mut kernel, library, c"add_one".as_ptr()), hipSuccess);
        assert_eq!(crate::hipLibraryUnload(library), hipSuccess);
    }
}
