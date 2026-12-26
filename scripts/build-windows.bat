@echo off
setlocal
echo ============================================
echo  Poma AI v0.1.0 - Compilacion Windows (NSIS)
echo ============================================
where npm >nul 2>&1 || (echo [ERROR] npm no encontrado. Instala Node.js 20+ && exit /b 1)
where cargo >nul 2>&1 || (echo [ERROR] cargo no encontrado. Instala Rust desde https://rustup.rs && exit /b 1)

echo [1/4] Instalando dependencias frontend...
call npm install || exit /b 1

echo [2/4] Compilando y verificando frontend...
call npm run build || exit /b 1

echo [3/4] Ejecutando pruebas del backend Rust...
call cargo test --manifest-path src-tauri\Cargo.toml || exit /b 1

echo [4/4] Generando instalador NSIS (.exe)...
call npx tauri build --bundles nsis || exit /b 1

echo.
echo [OK] Instalador generado en: src-tauri\target\release\bundle\nsis\
pause
