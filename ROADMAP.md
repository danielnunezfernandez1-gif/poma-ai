# Hoja de Ruta — Poma AI

## v0.1.0 (Actual)
- Núcleo Tauri 2 + Rust + SQLite (WAL) + React + TypeScript + Tailwind CSS.
- Detección automática de Ollama y selector visual de modelos con capacidades.
- Chat local persistente con streaming, cancelación, regeneración y resaltado de código.
- Poma Files (carpetas autorizadas, búsqueda, análisis de proyectos, diffs y backups).
- Poma System (CPU, RAM, discos, procesos, software/inicio y GPU NVIDIA opcional).
- Poma Optimizer (diagnóstico basado en evidencia sin auto-aplicación).
- Poma Guardian (permisos, SHA-256 por operación, auditoría y restauración).
- Interfaces arquitectónicas para proveedores externos y automatizaciones.

## v0.2.0 (Planificada)
- Motor real de **Poma Automations** supervisado paso a paso por Poma Guardian.
- Herramientas de **copia, movimiento, renombrado y comparación de versiones** en Poma Files.
- Integración de **tool calling estructurado** para modelos Ollama que declaren capacidad `tools`.
- Almacén seguro de credenciales (Windows Credential Manager) y adaptador **OpenAI-compatible** (LM Studio, vLLM, OpenRouter).
- Selector nativo de carpetas (diálogo del sistema).

## v0.3.0 (Planificada)
- Adaptador **Anthropic Claude**.
- Telemetría de GPU AMD/Intel mediante APIs documentadas (DXGI/ADLX/IGCL).
- Acciones guiadas de optimización Windows con puntos de restauración verificados.
- Modo bandeja del sistema (system tray) ultra-ligero y atajo global configurable.
- Auto-actualizaciones firmadas criptográficamente.
