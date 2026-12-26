# Poma AI — v0.1.0

Asistente inteligente de escritorio y centro de control para Windows diseñado con foco en **ligereza, eficiencia, seguridad y control local**.

Poma AI es completamente independiente de Google Antigravity y se ejecuta como una aplicación nativa compilada con **Tauri 2 + Rust + SQLite + React + TypeScript + Tailwind CSS**.

---

## Qué incluye v0.1.0

- **Detección automática de Ollama**: consulta la API oficial (`/api/version`, `/api/tags`, `/api/ps`, `/api/show`), detecta modelos instalados, tamaños, capacidades (`vision`, `tools`, `thinking`, longitud de contexto) y estado en memoria. Permite configurar una URL personalizada y recordar el último modelo elegido.
- **Arquitectura de proveedores desacoplada**: contrato común `AIProvider` listo para proveedores externos futuros (API compatible con OpenAI, Anthropic) sin vincular la app a Ollama.
- **Chat local con streaming**: conversaciones múltiples persistidas en SQLite, streaming en tiempo real, cancelación, regeneración, copia, bloques de código resaltados (renderer XSS-safe sin `dangerouslySetInnerHTML`) y cambio de modelo sin perder el historial.
- **Poma Files**: acceso estrictamente limitado a carpetas autorizadas por el usuario, búsqueda, lectura con aviso heurístico de prompt-injection, análisis de proyectos y operaciones de creación, edición y borrado mediadas por **Poma Guardian** con diff unificado y copias de seguridad automáticas SHA-256.
- **Poma System**: telemetría real bajo demanda para CPU, RAM, discos, procesos, software/inicio y GPU NVIDIA (`nvidia-smi` cuando está disponible). Nunca inventa métricas ausentes.
- **Poma Optimizer**: diagnóstico basado en evidencia que distingue entre problemas **confirmados**, **posibles** y **recomendaciones generales**, sin aplicar cambios automáticamente.
- **Poma Guardian**: sistema central de permisos por herramienta y carpeta, autorizaciones de un solo uso vinculadas a un hash SHA-256 exacto de `(herramienta, acción, ruta, parámetros)`, confirmación reforzada en operaciones destructivas, registro de auditoría y restauración verificada de backups.
- **Poma Automations (arquitectura v0.2.0)**: interfaces y tabla SQLite preparadas; la ejecución automática permanece deshabilitada honestamente hasta v0.2.0.

---

## Inicio rápido

### Windows (instalador)
Ejecuta el instalador `Poma AI_0.1.0_x64-setup.exe` (2.57 MiB, modo `currentUser`, sin permisos de administrador permanentes).
> **Nota de firma digital:** la compilación cruzada desde Linux no incluye firma Authenticode. Al ejecutar el instalador por primera vez, Windows SmartScreen puede mostrar un aviso (*Más información → Ejecutar de todas formas*). Si prefieres compilarlo de forma nativa en Windows, ejecuta `scripts\build-windows.bat`.

### Desarrollo local
Consulta [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) y [docs/INSTALLATION.md](docs/INSTALLATION.md).

```bash
npm install
npm run tauri:dev
```

## Mediciones reales (v0.1.0)

| Métrica | Valor medido | Entorno / Nota |
| :--- | :--- | :--- |
| Instalador Windows NSIS (`x64-setup.exe`) | **2.57 MiB** | Compilación cruzada `x86_64-pc-windows-msvc` (`cargo-xwin` + `makensis`) |
| Ejecutable Windows (`poma-ai.exe`) | **6.0 MB** | Perfil `release` (`opt-level = "s"`, `lto = true`, `strip = true`) |
| Paquete Linux Debian (`.deb`) | **3.59 MiB** | Ubuntu 24.04 `amd64` |
| Binario Linux (`poma-ai`) | **7.4 MB** | Perfil `release` |
| Frontend compilado (`dist/`) | **~308 KB** | React 18 + Tailwind + Lucide (vendor 43.2 kB gzip, CSS 6.0 kB gzip) |
| Tiempo hasta ventana visible (Linux) | **0.16 s – 0.50 s** | Medido bajo `Xvfb` con `scripts/measure_linux.sh` |
| CPU en reposo (Linux, 10–30 s) | **0.00 % – 0.03 %** | `pidstat` (sin polling innecesario fuera de Poma System) |
| Memoria en reposo (Linux WebKitGTK) | **191.7 MB PSS** (sin compositing) / **393.6 MB PSS** (por defecto) | En Linux WebKitGTK usa 3 procesos (`poma-ai` 75 MB PSS + `WebKitNetworkProcess` 19 MB + `WebKitWebProcess` 98 MB). **En Windows**, WebView2 comparte el motor del sistema; la medición real en Windows queda pendiente de ejecutar en un equipo Windows físico. |

## Estructura

- `src/` — Interfaz React + TypeScript + Tailwind CSS (vistas con carga diferida `React.lazy`, gráficos SVG sin librerías pesadas).
- `src-tauri/src/` — Backend Rust + Tauri 2 + Tokio + `rusqlite` (bundled) + `sysinfo` + `reqwest` (`rustls-tls`).
- `scripts/` — Generación de iconos, script de medición Linux (`measure_linux.sh`) y compilación nativa Windows (`build-windows.bat`).
- `docs/` — Guías de instalación y desarrollo.

## Documentación técnica

- [ARCHITECTURE.md](ARCHITECTURE.md)
- [SECURITY.md](SECURITY.md)
- [ROADMAP.md](ROADMAP.md)
- [CHANGELOG.md](CHANGELOG.md)
- [docs/INSTALLATION.md](docs/INSTALLATION.md)
- [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md)
