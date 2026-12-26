# Guía de Desarrollo — Poma AI

## Requisitos

- Node.js 20+ y npm
- Rust 1.78+ (`rustup`, `cargo`)
- En **Windows**: Visual Studio Build Tools (C++), WebView2 Runtime (incluido en Windows 11).
- En **Linux**: `libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`, `libxdo-dev`, `libssl-dev`.

## Comandos principales

```bash
# Instalar dependencias JS
npm install

# Ejecutar en modo desarrollo (Tauri + Vite HMR)
npm run tauri:dev

# Comprobar tipos y compilar frontend
npm run build

# Ejecutar pruebas unitarias del backend Rust
cargo test --manifest-path src-tauri/Cargo.toml

# Compilar instalador de producción nativo (en Windows genera .exe NSIS)
npm run tauri:build
```

## Compilar en Windows con script rápido

Desde PowerShell o CMD en la raíz del proyecto:

```bat
scripts\build-windows.bat
```

## Regenerar iconos

```bash
python3 scripts/generate_icons.py
```

Genera `32x32.png`, `128x128.png`, `128x128@2x.png`, `icon.png` e `icon.ico` sin dependencias externas.
