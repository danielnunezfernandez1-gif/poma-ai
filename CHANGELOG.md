# Changelog

## [0.1.0] — 2026-12-26
### Novedades
- **Núcleo de escritorio ligero** con Tauri 2, Rust, Tokio, SQLite (`rusqlite` en modo WAL), React 18, TypeScript y Tailwind CSS.
- **Detección automática de Ollama**: descubre el servicio local (`/api/version`, `/api/tags`, `/api/ps`, `/api/show`), muestra tamaños/capacidades y ofrece selector visual buscable con URL configurable.
- **Chat local con streaming**: conversaciones persistentes, cancelación, regeneración, copia, cambio de modelo sin perder historial y renderizado Markdown XSS-safe.
- **Poma Files & Poma Guardian**: acceso restringido a carpetas autorizadas (`PathGuard`), autorizaciones de un solo uso vinculadas a hash SHA-256, confirmación reforzada, diff previo, backups verificados y auditoría.
- **Poma System & Poma Optimizer**: telemetría real bajo demanda (CPU, RAM, discos, procesos, software/inicio y GPU NVIDIA opcional) y diagnóstico basado en evidencia sin aplicar cambios automáticos.
- **Pestaña Versión y actualizaciones integradas**: comprobación de nuevas versiones, notas de cambios, descarga verificada con firma Minisign y reinicio automático in-app sin reinstalación manual.
- **Poma Automations (base v0.2.0)**: interfaces y esquema SQLite preparados sin ejecución simulada.

### Correcciones y mejoras
- Corrección de contraste en controles `<select>` nativos bajo modo oscuro (`color-scheme: dark`).
- Protección de archivos sensibles en `.gitignore` y validación automática de `latest.json` en el flujo de publicación.
- Cobertura inicial de 18 pruebas unitarias Rust (BD, Ollama mock, Guardian, PathGuard, Files, System, Optimizer y Updater).
