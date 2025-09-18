mod webp;

use std::ffi::CString;
use std::os::raw::{c_char, c_int};
use std::slice;

unsafe extern "C" {
    fn emscripten_console_log(ptr: *const c_char);
}

fn log(message: &str) {
    let c_message = CString::new(message).unwrap();
    unsafe {
        emscripten_console_log(c_message.as_ptr());
    }
}

#[repr(C)]
pub struct CWebpOptions {
    pub quality: f32,
    pub lossless: c_int,
    pub method: c_int,
    pub autofilter: c_int,
}

#[unsafe(no_mangle)]
pub extern "C" fn encode(
    image_data_ptr: *const u8,
    image_data_len: usize,
    options: *const CWebpOptions,
    output_len: *mut usize,
) -> *mut u8 {
    log("Wasm: Encoding process started.");

    if image_data_ptr.is_null() || options.is_null() || output_len.is_null() {
        log("Error: Null pointer passed to encode function");
        return std::ptr::null_mut();
    }

    let image_data = unsafe { slice::from_raw_parts(image_data_ptr, image_data_len) };
    let options = unsafe { &*options };

    let image = match image::load_from_memory(image_data) {
        Ok(img) => img,
        Err(e) => {
            log(&format!("Image decoding failed: {}", e));
            return std::ptr::null_mut();
        }
    };

    log(&format!(
        "Wasm: Image decoded successfully. Dimensions: {}x{}",
        image.width(),
        image.height()
    ));

    let webp_options = webp::WebpOptions {
        quality: options.quality,
        lossless: options.lossless != 0,
        method: options.method as u8,
        autofilter: options.autofilter != 0,
    };

    let encoded_data = match webp::encode_webp(&image, &webp_options) {
        Ok(data) => data,
        Err(e) => {
            log(&format!("WebP encoding failed: {:?}", e));
            return std::ptr::null_mut();
        }
    };

    log(&format!(
        "Wasm: Encoded to WebP. Final size: {} bytes",
        encoded_data.len()
    ));

    unsafe {
        *output_len = encoded_data.len();
    }

    let boxed_data = encoded_data.into_boxed_slice();
    Box::into_raw(boxed_data) as *mut u8
}

#[unsafe(no_mangle)]
pub extern "C" fn free_buffer(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        unsafe {
            let _ = Box::from_raw(slice::from_raw_parts_mut(ptr, len));
        }
    }
}
