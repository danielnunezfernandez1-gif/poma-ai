# Arquitectura de Poma AI (v0.1.0)

## Principios

1. **Separación estricta Frontend / Backend**: la UI React nunca accede directamente al sistema de archivos, procesos ni SQLite; todo pasa por comandos IPC tipados de Tauri 2.
2. **Ligereza por diseño**:
   - Rust nativo para I/O, SQLite, red, seguridad y monitorización.
   - `opt-level = "s"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true` en release.
   - Frontend sin librerías pesadas de gráficos ni Markdown: sparklines SVG nativas y parser JSX seguro.
   - Vistas cargadas bajo demanda con `React.lazy` y monitorización pausada fuera de la vista `Sistema` o con ventana oculta.
3. **Zero-trust hacia el modelo**: el modelo de IA nunca ejecuta acciones ni escribe archivos por sí mismo.

## Módulos del Backend (`src-tauri/src/`)

| Módulo | Responsabilidad |
|---|---|
| `error.rs` | Error unificado serializable (`PomaError`) con códigos estables para IPC. |
| `db.rs` | SQLite en modo `WAL`, migraciones automáticas, `PRAGMA foreign_keys = ON`, exportación JSON y borrado total. |
| `guardian/` | Motor central de seguridad: `path_guard.rs` (canonicalización y bloqueo de traversal/rutas críticas), `policy.rs` (riesgo, hash SHA-256, detección heurística de prompt-injection) y `mod.rs` (autorizaciones únicas con TTL, auditoría, backups y restauración verificada). |
| `providers/` | Trait común `AIProvider`, implementación real `OllamaProvider` (API oficial + streaming NDJSON + cancelación vía `watch::channel`) y `ProviderRegistry` con adaptadores externos preparados (`openai-compatible`, `anthropic`). |
| `chat/` | Ciclo de vida de conversaciones y mensajes, streaming vía eventos Tauri (`poma://chat-chunk`), cancelación, regeneración y cambio de modelo sin pérdida de historial. |
| `files/` | Exploración, búsqueda, lectura segura, análisis de proyectos, diffs unificados (`similar`) y escritura/borrado estrictamente tras `GuardianEngine::consume_authorization`. |
| `system/` | Lectura bajo demanda de CPU, memoria, discos, procesos (`sysinfo`), GPU NVIDIA (`nvidia-smi` opcional) y software/inicio del SO. |
| `optimizer/` | Evaluador basado en evidencia (`confirmed`, `possible`, `general`) sin aplicación automática. |
| `automations/` | Interfaces `AutomationRunner` y tabla `automation_definitions` listas para v0.2.0 (ejecución deshabilitada). |
| `commands.rs` | Capa delgada de comandos Tauri IPC. |

## Flujo de autorización (Poma Guardian)

1. El usuario o herramienta solicita una acción (`request_write_file` / `request_delete_file`).
2. `PathGuard` canonicaliza la ruta y valida que pertenece a una carpeta autorizada y no es ruta crítica del SO.
3. `GuardianEngine` calcula `SHA-256(tool || action || canonical_path || params_json)`, genera el diff y devuelve `PendingAuthorization` con TTL (120 s por defecto).
4. La UI muestra `GuardianModal` con ruta exacta, diff, consecuencias y confirmación reforzada si el riesgo es `high`/`critical`.
5. Solo tras aprobación explícita del usuario con el hash exacto, `execute_*` consume la autorización una sola vez, crea un backup SHA-256 previo y ejecuta la operación registrándola en `audit_log`.
