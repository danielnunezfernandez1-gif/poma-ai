# Política y Arquitectura de Seguridad — Poma AI

## Modelo de amenazas y controles en v0.1.0

1. **Sin escalada de privilegios ni ejecución arbitraria**:
   - Instalador NSIS configurado en modo `currentUser` (sin exigir administrador permanentemente).
   - No existe ningún comando IPC para ejecutar shell arbitrario proveniente de un modelo de IA.
2. **Poma Guardian obligatorio**:
   - Todas las modificaciones de archivos requieren un token de autorización de un solo uso vinculado mediante SHA-256 a `(herramienta, acción, ruta canónica, parámetros exactos)`.
   - Cualquier cambio en contenido, ruta o parámetros invalida la autorización.
   - Las operaciones destructivas (`files.delete`) exigen confirmación reforzada en la interfaz y crean copia de seguridad recuperable verificada con SHA-256.
3. **Protección de rutas (`PathGuard`)**:
   - Rechazo de rutas relativas y segmentos `..`.
   - Canonicalización de ruta (o ancestro existente para archivos nuevos) para impedir fugas por enlaces simbólicos.
   - Bloqueo explícito de directorios críticos de Windows (`Windows`, `Program Files`, `Program Files (x86)`, `ProgramData\Microsoft`, `$Recycle.Bin`) y Linux (`/etc`, `/bin`, `/sbin`, `/usr/bin`, `/boot`, `/proc`, `/sys`, `/dev`).
   - Carpetas autorizadas en modo solo lectura impiden cualquier operación de escritura.
4. **Defensa contra prompt-injection y XSS**:
   - El contenido leído de archivos externos nunca se interpreta como autorización.
   - `policy::detect_injection_signals` alerta al usuario sobre patrones sospechosos.
   - El renderizador Markdown (`MarkdownView.tsx`) construye nodos React puros sin `dangerouslySetInnerHTML`.
   - CSP estricta en `tauri.conf.json`: `default-src 'self'; script-src 'self'; connect-src 'self' http://localhost:* http://127.0.0.1:*; object-src 'none'`.
5. **Privacidad y secretos**:
   - v0.1.0 no almacena claves API en texto plano. Los proveedores externos futuros usarán el almacén seguro del SO (Windows Credential Manager).
   - El usuario puede exportar o borrar completamente sus datos locales SQLite desde Configuración.
   - Sin telemetría externa ni descargas automáticas de modelos.
