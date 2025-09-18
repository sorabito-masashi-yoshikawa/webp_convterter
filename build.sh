#!/bin/bash
set -e

CRATE_NAME="webp_converter"
OUTPUT_DIR="dist"

echo "--- Building with Emscripten target ---"
cargo build --target wasm32-unknown-emscripten --release

mkdir -p "./${OUTPUT_DIR}"
cp "./target/wasm32-unknown-emscripten/release/webp_converter.wasm" "./${OUTPUT_DIR}/"

echo "--- Creating JavaScript wrapper ---"
cat > "./${OUTPUT_DIR}/webp_converter.js" << 'JSEOF'
const wasmBinary = fetch('./webp_converter.wasm').then(response => response.arrayBuffer());

let wasmModule = null;

export async function init() {
    if (wasmModule) return wasmModule;
    
    try {
        const binary = await wasmBinary;
        wasmModule = await WebAssembly.instantiate(binary, {
            env: {
                emscripten_console_log: (ptr) => {
                    if (wasmModule && wasmModule.instance.exports.memory) {
                        const memory = new Uint8Array(wasmModule.instance.exports.memory.buffer);
                        let str = '';
                        for (let i = ptr; memory[i] !== 0; i++) {
                            str += String.fromCharCode(memory[i]);
                        }
                        console.log(str);
                    }
                },
                __assert_fail: () => { throw new Error('WASM assertion failed'); },
                abort: () => { throw new Error('WASM aborted'); }
            }
        });
        
        return wasmModule;
    } catch (error) {
        console.error('Failed to initialize WebAssembly module:', error);
        throw error;
    }
}

export async function encodeWebP(imageData, options = {}) {
    if (!wasmModule) {
        await init();
    }
    
    const exports = wasmModule.instance.exports;
    
    const defaultOptions = {
        quality: 80.0,
        lossless: false,
        method: 4,
        autofilter: true
    };
    
    const finalOptions = { ...defaultOptions, ...options };
    
    const imagePtr = exports.malloc(imageData.length);
    if (imagePtr === 0) {
        throw new Error('Failed to allocate memory for image data');
    }
    
    const imageView = new Uint8Array(exports.memory.buffer, imagePtr, imageData.length);
    imageView.set(imageData);
    
    const optionsPtr = exports.malloc(16);
    if (optionsPtr === 0) {
        exports.free(imagePtr);
        throw new Error('Failed to allocate memory for options');
    }
    
    const optionsView = new DataView(exports.memory.buffer, optionsPtr, 16);
    optionsView.setFloat32(0, finalOptions.quality, true);
    optionsView.setInt32(4, finalOptions.lossless ? 1 : 0, true);
    optionsView.setInt32(8, finalOptions.method, true);
    optionsView.setInt32(12, finalOptions.autofilter ? 1 : 0, true);
    
    const outputLenPtr = exports.malloc(4);
    if (outputLenPtr === 0) {
        exports.free(imagePtr);
        exports.free(optionsPtr);
        throw new Error('Failed to allocate memory for output length');
    }
    
    try {
        const resultPtr = exports.encode(imagePtr, imageData.length, optionsPtr, outputLenPtr);
        
        if (resultPtr === 0) {
            throw new Error('WebP encoding failed');
        }
        
        const outputLenView = new DataView(exports.memory.buffer, outputLenPtr, 4);
        const outputLen = outputLenView.getInt32(0, true);
        
        const result = new Uint8Array(outputLen);
        const resultView = new Uint8Array(exports.memory.buffer, resultPtr, outputLen);
        result.set(resultView);
        
        exports.free_buffer(resultPtr, outputLen);
        
        return result;
    } finally {
        exports.free(imagePtr);
        exports.free(optionsPtr);
        exports.free(outputLenPtr);
    }
}
JSEOF

echo "--- Build finished! ---"
echo "Output files created in ./${OUTPUT_DIR}/:"
ls -lh "./${OUTPUT_DIR}/"
echo ""
echo "Usage:"
echo "  import { init, encodeWebP } from './dist/webp_converter.js';"
echo "  await init();"
echo "  const webpData = await encodeWebP(imageData, { quality: 90 });"
