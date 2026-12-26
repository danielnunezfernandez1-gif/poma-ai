# Changelog

## [0.1.0] — 2026-12-25
### Añadido
- Estructura modular completa con Tauri 2, Rust, Tokio, SQLite (`rusqlite` bundled), React 18, TypeScript, Vite, Tailwind CSS y Lucide.
- Identidad visual de Poma AI (esmeralda, bosque, negro verdoso y neutros suaves) con 8 secciones de navegación lateral.
- Detección automática de Ollama (`/api/version`, `/api/tags`, `/api/ps`, `/api/show`), selector visual buscable de modelos y configuración de URL alternativa.
- Contrato `AIProvider` desacoplado con adaptadores externos documentados.
- Chat local persistente con streaming NDJSON, cancelación, regeneración, copia y renderer Markdown XSS-safe.
- **Poma Files**: carpetas autorizadas, protección `PathGuard`, búsqueda, lectura con alerta heurística de inyección, análisis de proyectos, diff unificado y escritura/borrado con backup automático SHA-256.
- **Poma System**: lectura real bajo demanda de CPU, RAM, discos, procesos, software/inicio y GPU NVIDIA (`nvidia-smi` opcional).
- **Poma Optimizer**: diagnóstico categorizado (`confirmed`, `possible`, `general`) basado en evidencia real.
- **Poma Guardian**: autorizaciones únicas con hash SHA-256, confirmación reforzada, políticas por herramienta, auditoría y restauración verificada.
- **Poma Automations**: interfaces y esquema SQLite listos para v0.2.0 (sin ejecución simulada).
- Pruebas unitarias Rust (13/13) para base de datos, Ollama (mock HTTP local), Guardian, PathGuard, Files, System y Optimizer.
- Compilación de producción Windows (`Poma AI_0.1.0_x64-setup.exe`, 2.57 MiB; `poma-ai.exe`, 6.0 MB) y Linux (`Poma AI_0.1.0_amd64.deb`, 3.59 MiB) con script de medición reproducible (`scripts/measure_linux.sh`).
- Corrección de contraste en controles `<select>` nativos bajo modo oscuro (`color-scheme: dark`).
