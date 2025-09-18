use image::DynamicImage;
use libwebp_sys::{
    // WebPConfigInitInternal と WebPGetEncoderVersion を追加
    WebPConfig,
    WebPConfigInitInternal,
    WebPEncode,
    WebPGetEncoderVersion,
    WebPMemoryWrite,
    WebPMemoryWriterInit,
    WebPPicture,
    WebPPictureFree,
    WebPPictureImportRGB,
    WebPPictureImportRGBA,
    WebPPictureInit,
    WebPPreset,
    WebPValidateConfig,
};
use std::{borrow::Cow, ffi::c_void, slice::from_raw_parts};
use wasm_bindgen::prelude::*;

/// (Wasm公開用) WebPエンコードオプション
#[wasm_bindgen]
pub struct WasmWebpOptions {
    pub quality: f32,
    pub lossless: bool,
    pub method: u8,
    pub autofilter: bool,
}

/// 画像データをWebP形式にエンコードするメイン関数
pub fn encode_webp(img: &DynamicImage, options: &WasmWebpOptions) -> Result<Vec<u8>, String> {
    let width = img.width() as i32;
    let height = img.height() as i32;
    let (raw_pixels, is_rgba) = extract_pixel_data(img);

    unsafe {
        // --- 1. WebPConfigの初期化 ---
        // MaybeUninitで未初期化のメモリを確保
        let mut config = std::mem::MaybeUninit::<WebPConfig>::uninit();

        // Cのマクロが展開する内部関数を直接呼び出す
        if WebPConfigInitInternal(
            config.as_mut_ptr(),
            WebPPreset::WEBP_PRESET_DEFAULT, // デフォルトのプリセット
            options.quality,                 // 品質をここで設定
            WebPGetEncoderVersion(),         // ライブラリのバージョン番号
        ) == 0
        {
            return Err("WebPConfig initialization failed (version mismatch?).".into());
        }
        // 初期化が成功したので、安全に値として扱う
        let mut config = config.assume_init();

        // --- 2. オプションを上書き設定 ---
        config.lossless = if options.lossless { 1 } else { 0 };
        config.method = options.method.clamp(0, 6) as i32;
        config.autofilter = if options.autofilter { 1 } else { 0 };

        if WebPValidateConfig(&config) == 0 {
            return Err("Invalid WebPConfig.".into());
        }

        // --- 3. WebPPictureの準備 ---
        let mut picture: WebPPicture = std::mem::zeroed();
        if WebPPictureInit(&mut picture) == false {
            return Err("WebPPicture initialization failed.".into());
        }
        picture.width = width;
        picture.height = height;

        // --- 4. 画像データのインポート ---
        let stride = if is_rgba { width * 4 } else { width * 3 };
        if (if is_rgba {
            WebPPictureImportRGBA(&mut picture, raw_pixels.as_ptr(), stride)
        } else {
            WebPPictureImportRGB(&mut picture, raw_pixels.as_ptr(), stride)
        }) == 0
        {
            WebPPictureFree(&mut picture);
            return Err("Failed to import pixel data.".into());
        }

        // --- 5. 出力先の設定とエンコード実行 ---
        let mut writer: libwebp_sys::WebPMemoryWriter = std::mem::zeroed();
        WebPMemoryWriterInit(&mut writer);
        picture.writer = Some(WebPMemoryWrite);
        picture.custom_ptr = &mut writer as *mut _ as *mut c_void;

        let result = if WebPEncode(&config, &mut picture) == 1 {
            Ok(from_raw_parts(writer.mem, writer.size).to_vec())
        } else {
            Err("WebP encoding failure.".into())
        };

        // --- 6. メモリ解放 ---
        WebPPictureFree(&mut picture);

        result
    }
}

/// DynamicImageからピクセルデータを抽出するヘルパー関数
fn extract_pixel_data(img: &DynamicImage) -> (Cow<'_, [u8]>, bool) {
    match img {
        DynamicImage::ImageRgba8(buffer) => (Cow::Borrowed(buffer.as_raw()), true),
        DynamicImage::ImageRgb8(buffer) => (Cow::Borrowed(buffer.as_raw()), false),
        _ => (Cow::Owned(img.to_rgba8().into_raw()), true),
    }
}
