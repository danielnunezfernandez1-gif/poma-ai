# Changelog

## [0.2.0] — 2026-12-26
### Novedades
- **Poma Automations operativo**: crea, activa/pausa, elimina y ejecuta automatizaciones locales (manuales, periódicas cada 15/60 min o por umbral de CPU/RAM/disco) con acciones reales (`optimizer_scan`, limpieza segura de temporales, notificaciones nativas y prompts con Ollama) auditadas por Poma Guardian.
- **Poma Guardian renovado (antes «Archivos»)**: nuevo icono de escudo y panel interactivo de **Solicitudes de acceso del modelo**, permitiendo autorizar todas las carpetas, solo las seleccionadas mediante casillas o ninguna; el modelo recibe acceso real a las carpetas autorizadas y explica claramente si necesita las denegadas.
- **Chat con Proyectos y modelo independiente por chat**: agrupa conversaciones en carpetas (Proyectos), renombra chats y proyectos en línea, y elige un modelo de IA independiente por cada conversación que se conserva al cambiar entre chats.
- **Poma System avanzado**: gráficas desplegables independientes para % de uso y temperatura de CPU, RAM y GPU (incluyendo gráfica de % de VRAM), detección mejorada de sensores térmicos en Windows/Linux sin inventar métricas, avisos en la app con **luces rojas parpadeantes** en la pestaña Sistema y **notificaciones directas al ordenador**.
- **Modo segundo plano e inicio con Windows**: monitorización ligera en segundo plano en la bandeja del sistema, umbrales configurables y opción de arranque automático al encender el equipo desde Configuración.
- **Poma Optimizer con soluciones autorizadas**: botón **Autorizar y arreglar** en cada hallazgo accionable (limpieza segura de temporales, cierre protegido de procesos no críticos o accesos rápidos del sistema), siempre mediado por Poma Guardian.
- **Botón «Ejecutar Ollama»**: inicia el servicio local de Ollama directamente desde Inicio, Barra superior, Chat o Configuración cuando está desconectado.

### Correcciones
- Solucionado el error por el que el indicador «Poma AI está trabajando» desaparecía al salir y volver a la pestaña de Chat; ahora persiste globalmente e incluye un **temporizador en vivo** del tiempo de generación.
- La versión mostrada en la barra lateral ahora se lee dinámicamente desde el binario.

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
