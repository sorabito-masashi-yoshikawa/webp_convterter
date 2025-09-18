use image::DynamicImage;
use libwebp_sys::{
    WebPConfig, WebPConfigInitInternal, WebPEncode, WebPGetEncoderVersion, WebPMemoryWrite,
    WebPMemoryWriterInit, WebPPicture, WebPPictureFree, WebPPictureImportRGB,
    WebPPictureImportRGBA, WebPPictureInit, WebPPreset, WebPValidateConfig,
};
use std::{borrow::Cow, ffi::c_void, slice::from_raw_parts};

#[derive(Clone)]
pub struct WebpOptions {
    pub quality: f32,
    pub lossless: bool,
    pub method: u8,
    pub autofilter: bool,
}

pub fn encode_webp(img: &DynamicImage, options: &WebpOptions) -> Result<Vec<u8>, String> {
    let width = img.width() as i32;
    let height = img.height() as i32;
    let (raw_pixels, is_rgba) = extract_pixel_data(img);

    unsafe {
        let mut config = std::mem::MaybeUninit::<WebPConfig>::uninit();

        if WebPConfigInitInternal(
            config.as_mut_ptr(),
            WebPPreset::WEBP_PRESET_DEFAULT,
            options.quality,
            WebPGetEncoderVersion(),
        ) == 0
        {
            return Err("WebPConfig initialization failed".into());
        }
        let mut config = config.assume_init();

        config.lossless = if options.lossless { 1 } else { 0 };
        config.method = options.method.clamp(0, 6) as i32;
        config.autofilter = if options.autofilter { 1 } else { 0 };

        if WebPValidateConfig(&config) == 0 {
            return Err("Invalid WebPConfig".into());
        }

        let mut picture: WebPPicture = std::mem::zeroed();
        if WebPPictureInit(&mut picture) == false {
            return Err("WebPPicture initialization failed".into());
        }
        picture.width = width;
        picture.height = height;

        let stride = if is_rgba { width * 4 } else { width * 3 };
        if (if is_rgba {
            WebPPictureImportRGBA(&mut picture, raw_pixels.as_ptr(), stride)
        } else {
            WebPPictureImportRGB(&mut picture, raw_pixels.as_ptr(), stride)
        }) == 0
        {
            WebPPictureFree(&mut picture);
            return Err("Failed to import pixel data".into());
        }

        let mut writer: libwebp_sys::WebPMemoryWriter = std::mem::zeroed();
        WebPMemoryWriterInit(&mut writer);
        picture.writer = Some(WebPMemoryWrite);
        picture.custom_ptr = &mut writer as *mut _ as *mut c_void;

        let result = if WebPEncode(&config, &mut picture) == 1 {
            Ok(from_raw_parts(writer.mem, writer.size).to_vec())
        } else {
            Err("WebP encoding failure".into())
        };

        WebPPictureFree(&mut picture);
        result
    }
}

fn extract_pixel_data(img: &DynamicImage) -> (Cow<'_, [u8]>, bool) {
    match img {
        DynamicImage::ImageRgba8(buffer) => (Cow::Borrowed(buffer.as_raw()), true),
        DynamicImage::ImageRgb8(buffer) => (Cow::Borrowed(buffer.as_raw()), false),
        _ => (Cow::Owned(img.to_rgba8().into_raw()), true),
    }
}
