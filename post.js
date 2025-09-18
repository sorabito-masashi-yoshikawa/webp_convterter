// JavaScript wrapper for WebP encoder

// エクスポートされた関数のセットアップ
Module.encode = Module.cwrap("encode", "number", [
  "number",
  "number",
  "number",
  "number",
]);
Module.free_buffer = Module.cwrap("free_buffer", "void", ["number", "number"]);

// 高レベルなJavaScript API
Module.encodeWebP = function (imageData, options = {}) {
  // デフォルトオプション
  const defaultOptions = {
    quality: 80.0,
    lossless: false,
    method: 4,
    autofilter: true,
  };

  const finalOptions = Object.assign({}, defaultOptions, options);

  // 画像データをWASMメモリにコピー
  const imagePtr = Module._malloc(imageData.length);
  Module.HEAPU8.set(imageData, imagePtr);

  // オプション構造体をWASMメモリに作成
  const optionsPtr = Module._malloc(16); // 4 * 4 bytes (f32 + 3 * i32)
  Module.HEAPF32[optionsPtr / 4] = finalOptions.quality;
  Module.HEAP32[(optionsPtr + 4) / 4] = finalOptions.lossless ? 1 : 0;
  Module.HEAP32[(optionsPtr + 8) / 4] = finalOptions.method;
  Module.HEAP32[(optionsPtr + 12) / 4] = finalOptions.autofilter ? 1 : 0;

  // 出力サイズ用のポインタ
  const outputLenPtr = Module._malloc(4);

  try {
    // エンコード関数を呼び出し
    const resultPtr = Module.encode(
      imagePtr,
      imageData.length,
      optionsPtr,
      outputLenPtr
    );

    if (resultPtr === 0) {
      throw new Error("WebP encoding failed");
    }

    // 結果を取得
    const outputLen = Module.HEAP32[outputLenPtr / 4];
    const result = new Uint8Array(outputLen);
    result.set(Module.HEAPU8.subarray(resultPtr, resultPtr + outputLen));

    // WASMメモリを解放
    Module.free_buffer(resultPtr, outputLen);

    return result;
  } finally {
    // 一時的なメモリを解放
    Module._free(imagePtr);
    Module._free(optionsPtr);
    Module._free(outputLenPtr);
  }
};

// console.log の実装
Module.emscripten_console_log = function (ptr) {
  console.log(Module.UTF8ToString(ptr));
};
