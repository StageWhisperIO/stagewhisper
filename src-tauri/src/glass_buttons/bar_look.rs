#[cfg(all(target_os = "macos", has_swift_glass))]
pub fn scale_bar(scale: f64) {
    extern "C" {
        fn sw_glass_set_scale(scale: f64);
    }

    unsafe {
        sw_glass_set_scale(scale);
    }
}

#[cfg(not(all(target_os = "macos", has_swift_glass)))]
pub fn scale_bar(_scale: f64) {}
