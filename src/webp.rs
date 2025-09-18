use image::{DynamicImage, load_from_memory};
use libwebp_sys::{
    WebPConfig, WebPEncode, WebPFree, WebPMemoryWrite, WebPMemoryWriterInit, WebPPictureFree,
    WebPPictureImportRGB, WebPPictureImportRGBA, WebPPictureInit, WebPValidateConfig,
};
use std::{borrow::Cow, ffi::c_void, slice::from_raw_parts};
use wasm_bindgen::prelude::*;

// ---------------------------------------------------------------------------------
// 1. Wasmに公開するAPI部分
//    JavaScriptとのやり取りは、wasm-bindgenが理解できるシンプルな型で行う
// ---------------------------------------------------------------------------------

/// (Wasm公開用) 画像ヒントのenum。
/// JavaScriptからは `WasmImageHint.Default` (数値の0) のようにアクセスできる。
#[wasm_bindgen]
#[derive(Copy, Clone)]
pub enum WasmImageHint {
    Default,
    Picture,
    Photo,
    Graph,
}

/// (Wasm公開用) WebPエンコードオプション
#[wasm_bindgen]
pub struct WasmWebpOptions {
    pub quality: f32,
    pub lossless: bool,
    pub method: u8,
    pub autofilter: bool,
    pub hint: WasmImageHint,
}

/// JavaScriptから呼び出すメインのエンコード関数
#[wasm_bindgen]
pub fn encode_webp(image_data: &[u8], options: &WasmWebpOptions) -> Result<Vec<u8>, JsValue> {
    // 1. バイト配列から画像をデコード
    let img = load_from_memory(image_data).map_err(|e| JsValue::from_str(&e.to_string()))?;

    // 2. Wasm用のオプションを、内部処理用のオプションに変換
    let internal_options = InternalWebpOptions {
        quality: options.quality,
        lossless: options.lossless,
        method: options.method,
        autofilter: options.autofilter,
    };

    // 3. 内部のエンコード処理を呼び出し
    encode_internal(&img, &internal_options).map_err(|e| JsValue::from_str(&e))
}

// ---------------------------------------------------------------------------------
// 2. Rustの内部処理部分
//    libwebp-sysを直接扱う、元のロジック
// ---------------------------------------------------------------------------------

/// (内部処理用) WebPエンコードオプション
struct InternalWebpOptions {
    pub quality: f32,
    pub lossless: bool,
    pub method: u8,
    pub autofilter: bool,
}

/// 内部のエンコード処理（元の`encode`関数）
fn encode_internal(img: &DynamicImage, options: &InternalWebpOptions) -> Result<Vec<u8>, String> {
    let width = img.width() as i32;
    let height = img.height() as i32;
    let (raw, is_rgba) = extract_pixel_data(img);

    unsafe {
        // WebPConfigInit must be called, but it's a macro in C.
        // libwebp-sys provides WebPConfigInit as a function.
        // However, it's safer to initialize it field by field if we know the defaults,
        // or replicate the macro's behavior.
        // For now, let's assume we need to initialize it before using.
        // A simple way is to get a default config.
        // The C function is `WebPConfigInit`. libwebp-sys might have a safe wrapper or we call it.
        // Let's assume we need to call an init function.
        // The `libwebp-sys` crate doesn't seem to export `WebPConfigInit` directly as a safe function.
        // It's a macro in the C library. Let's create a default config.
        let mut config: WebPConfig = std::mem::zeroed();
        // `WebPConfigInit` is the C way. In Rust with `libwebp-sys`, we can create a zeroed struct
        // and then set the fields. The `WebPConfig` struct is `#[repr(C)]` and can be zeroed.
        // A better approach might be to use a function if provided by the crate, but this is a common pattern.
        // Let's stick to initializing and then setting fields.
        // The original code was trying to use `MaybeUninit`, which is good practice, but it needs to be initialized.
        // Let's correct the `MaybeUninit` pattern.
        if libwebp_sys::WebPConfigInitInternal(
            &mut config,
            libwebp_sys::WebPPreset::WEBP_PRESET_DEFAULT,
            75.0,
            libwebp_sys::WebPGetDecoderVersion(),
        ) == 0
        {
            return Err("WebPConfig initialization failure.".into());
        }

        config.quality = options.quality;
        config.lossless = if options.lossless { 1 } else { 0 };
        config.method = options.method.clamp(0, 6) as i32;
        config.autofilter = if options.autofilter { 1 } else { 0 };

        if WebPValidateConfig(&config) == 0 {
            return Err("Invalid WebPConfig.".into());
        }

        let mut picture = std::mem::MaybeUninit::uninit();
        if !WebPPictureInit(picture.as_mut_ptr()) {
            return Err("WebPPicture initialization failure.".into());
        }
        let mut picture = picture.assume_init();
        picture.width = width;
        picture.height = height;

        let stride = if is_rgba { width * 4 } else { width * 3 };
        let import_ok = if is_rgba {
            WebPPictureImportRGBA(&mut picture, raw.as_ptr(), stride)
        } else {
            WebPPictureImportRGB(&mut picture, raw.as_ptr(), stride)
        };

        if import_ok == 0 {
            WebPPictureFree(&mut picture);
            return Err("Failed to import pixel data.".into());
        }

        let mut writer = std::mem::MaybeUninit::<libwebp_sys::WebPMemoryWriter>::uninit();
        WebPMemoryWriterInit(writer.as_mut_ptr());
        let mut writer = writer.assume_init();
        picture.writer = Some(std::mem::transmute(WebPMemoryWrite as usize));
        picture.custom_ptr = &mut writer as *mut _ as *mut c_void;

        let result = if WebPEncode(&config, &mut picture) == 1 {
            Ok(from_raw_parts(writer.mem, writer.size).to_vec())
        } else {
            Err("WebP encoding failure.".into())
        };

        WebPPictureFree(&mut picture);
        WebPFree(writer.mem as *mut c_void);

        result
    }
}

/// DynamicImageからピクセルデータを抽出するヘルパー関数 (変更なし)
fn extract_pixel_data(img: &DynamicImage) -> (Cow<'_, [u8]>, bool) {
    match img {
        DynamicImage::ImageRgba8(buffer) => (Cow::Borrowed(buffer.as_raw()), true),
        DynamicImage::ImageRgb8(buffer) => (Cow::Borrowed(buffer.as_raw()), false),
        _ => {
            let buffer = img.to_rgba8();
            (Cow::Owned(buffer.into_raw()), true)
        }
    }
}
