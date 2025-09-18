# Wasm Webp Converter

## Build

```bash
CFLAGS='-fPIC' RUSTFLAGS='-C link-arg=-sSIDE_MODULE=1 -C link-arg=-O3' cargo build --target wasm32-unknown-emscripten --release
```
