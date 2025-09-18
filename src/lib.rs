mod webp;
use wasm_bindgen::prelude::*;

// 修正前と同じく、`webp.rs` からWasm公開用のオプション構造体をインポート
use crate::webp::WasmWebpOptions;

// console.log のための extern ブロック (変更なし)
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console)]
    fn log(s: &str);
}

// パニックフックの設定 (変更なし)
#[cfg(feature = "console_error_panic_hook")]
#[wasm_bindgen(start)]
pub fn set_panic_hook() {
    console_error_panic_hook::set_once();
}

#[wasm_bindgen]
// `WasmWebpOptions` を参照で受け取るように修正 (&)
pub fn encode(image_data: &[u8], options: &WasmWebpOptions) -> Result<Vec<u8>, JsValue> {
    log("Wasm: Encoding process started.");

    // 1. 画像データをデコードする
    let image = image::load_from_memory(image_data)
        .map_err(|e| JsValue::from_str(&format!("Image decoding failed: {}", e)))?;

    log(&format!(
        "Wasm: Image decoded successfully. Dimensions: {}x{}",
        image.width(),
        image.height()
    ));

    // 2. ★★★【重要】デコードした `image` オブジェクトをエンコード関数に渡す ★★★
    //    `webp.rs` の `encode_webp` 関数は `&image::DynamicImage` を引数に取るように修正が必要
    let encoded_data: Vec<u8> = webp::encode_webp(image_data, options)
        .map_err(|e| JsValue::from_str(&format!("WebP encoding failed: {:?}", e)))?;

    log(&format!(
        "Wasm: Encoded to WebP. Final size: {} bytes",
        encoded_data.len() // 修正: 正しい変数 `encoded_data` を使う
    ));

    // 3. 結果を返す
    //    `encoded_data` は既に `Vec<u8>` なので、`.to_vec()` は不要
    Ok(encoded_data)
}
