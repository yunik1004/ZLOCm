use super::*;

#[test]
fn layer_masks_read_as_strtol_base_0() {
    assert_eq!(strtol("3"), 3);
    assert_eq!(strtol(" 0x11"), 17);
    assert_eq!(strtol("010"), 8);
    assert_eq!(strtol("5abc"), 5);
    assert_eq!(strtol("junk"), 0);
}

#[test]
fn doubles_print_as_percent_4g_with_a_point() {
    assert_eq!(double(1.0), "1.0");
    assert_eq!(double(0.5), "0.5");
    assert_eq!(double(1.0 / 3.0), "0.3333");
    assert_eq!(double(12345.0), "1.234e+04");
    assert_eq!(double(1e-5), "1e-05");
    assert_eq!(double(100.0), "100.0");
    assert_eq!(double(f64::NAN), "nan");
}

#[test]
fn pointers_and_arrays_print_as_cpp_streams_do() {
    assert_eq!(ptr(std::ptr::null::<u8>()), "0");
    assert_eq!(ptr(0x1000 as *const u8), "0x1000");
    assert_eq!(array([1usize, 2, 3].as_ptr(), 3), "[1,2,3]");
    assert_eq!(array(std::ptr::null(), 2), "[]");
}
