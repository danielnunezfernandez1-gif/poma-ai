# Changelog

## [0.5.0] — 2026-12-26
### Investigación web, navegadores bajo permiso, Poma Vigilance avanzado y mejoras clave
- **Investigación en Internet desde el Chat (`web_search` y `web_fetch`)**: la IA puede buscar información actual y leer páginas públicas HTTP/HTTPS con protección SSRF (bloqueo de redes locales/IPs privadas), etiquetado anti-*prompt injection* y control total desde Poma Guardian.
- **Permisos y control de navegadores (`Poma Guardian → Navegadores y perfiles`)**: descubre perfiles de Chrome, Edge, Brave y Firefox (solo metadatos, sin leer cookies ni contraseñas), permite conceder permisos granulares por perfil (`Leer`, `Interactuar / Publicar`, `Extensiones`, `Optimizar`) y exige **vista previa con captura de pantalla** antes de ejecutar acciones interactivas. Incluye extensión puente opcional MV3 (`extensions/poma-browser-bridge`) con token de emparejamiento local.
- **Gestión y optimización de extensiones y cachés de navegador**: lista extensiones instaladas y su tamaño, analiza cachés seguras recuperables sin tocar contraseñas ni sesiones, permite limpiarlas bajo permiso, genera plantillas de extensiones MV3 en carpetas autorizadas y enlaza búsquedas seguras en tiendas oficiales.
- **Actividad por chat e historial global**: nuevo panel desplegable **Actividad** en cada chat y pestaña **Historial → Actividad e investigaciones** con registro de búsquedas, páginas visitadas, acciones de navegador, extensiones y confirmaciones de Poma Guardian.
- **Nueva pestaña dinámica «Poma Vigilance» (icono de ojo)**: aparece automáticamente debajo de **Poma Guardian** cuando Poma Vigilance está activado. Incluye historial compacto de picos (Top 5 procesos solo durante el pico), gráficos de tendencia y diagnóstico automático de patrones recurrentes.
- **Poma Auto con días específicos y atajos globales**: programa reglas en varios días de la semana a una hora exacta (`L M X J V S D`) y asigna combinaciones globales de teclado con **aviso no bloqueante** si entran en conflicto con otra regla o atajo del sistema. El planificador de Poma Auto funciona aunque Poma Vigilance esté desactivado.
- **Chat corregido — respuesta diferida, scroll libre y parada real**:
  - La respuesta solo se muestra al finalizar (sin texto parcial parpadeando); los procesos e investigaciones se registran en **Actividad** e **Historial**.
  - Arreglado el bloqueo de scroll mientras la IA trabaja y añadido botón flotante **Ir abajo**.
  - Arreglado el botón **Detener** con cancelación inmediata de HTTP/stream en Ollama y aislamiento por `turn_id` para evitar que la generación se reinicie.
- **Catálogo de modelos ampliado y renombrado a «Modelos»**: la pestaña *Proveedor local* pasa a llamarse **Modelos**, incluye toda la familia **Qwen 3** (`0.6b`, `1.7b`, `4b`, `8b`, `14b`, `30b`, `32b`, `235b`, `coder`, `vl`), Gemma 3, Llama 3.x/4, DeepSeek-R1, Phi-4, Mistral, Codestral, Devstral, GPT-OSS, Granite y modelos de embeddings; buscador tolerante (`"Qwen 3:4b"` encuentra `qwen3:4b`) y botón para buscar en la biblioteca online de Ollama.
- **LibreHardwareMonitor y temperaturas RAM/CPU mejoradas**: lectura progresiva rápida al iniciar LHM (1 s – 10 s), detección ampliada de sensores térmicos de memoria (`DIMM`/`DDR`/`DRAM`/`SPD`/`TS0`/`TS1` incluso bajo SuperIO/placa base), sin caché negativa prolongada y panel desplegable de sensores reales detectados en **Sistema**.
- **Instancia única y cierre completo de procesos**: abrir Poma AI de nuevo reutiliza y enfoca la misma ventana sin duplicar procesos. Nueva opción en **Configuración** (*«Al pulsar X, cerrar todos los procesos asociados»*) para cerrar también Ollama y LibreHardwareMonitor, manteniendo solo Poma Vigilance activo en segundo plano cuando está habilitado.

## [0.4.3] — 2026-12-26
### Optimización de rendimiento de herramientas, Ollama y Poma Guardian
- **Operaciones agrupadas atómicas (`move_files` y `copy_files`)**: mueve o copia 1 o varios archivos (y crea la carpeta destino con `create_destination_dir`) en una sola llamada, una sola validación de seguridad y un único modal de Poma Guardian.
- **Agrupación automática (*coalescing*)**: si el modelo emite `create_directory` junto a varios `move_file` o `copy_file` hacia la misma carpeta destino en una ronda, Poma AI los agrupa automáticamente en un único lote (multiplataforma `\` y `/`).
- **Permisos temporales acotados por carpeta (15 min)**: nueva casilla opcional en Poma Guardian para recordar autorizaciones no destructivas (`files.move`, `files.write`) en esa carpeta sin repetir preguntas por archivo. Se revocan al quitar la carpeta o cambiar el permiso, y **nunca** aplican a eliminaciones (`files.delete`).
- **Pensamiento extendido desactivado por defecto (`think: false`)**: los modelos de razonamiento como `qwen3:8b`, `deepseek-r1`, `qwq` o `gpt-oss` ya no consumen minutos en razonamiento oculto durante llamadas de herramientas; incluye interruptor opcional *Modo pensamiento profundo* en **Proveedor local**, *fallback* HTTP 400 automático y limpieza de etiquetas vacías `<think></think>`.
- **Caché de Ollama y conservación de KV-Cache**: reutilización del pool HTTP keep-alive, caché de `/api/show` (TTL 5 min), `keep_alive: "10m"`, `read_timeout: 120s`, conservación de `tools` entre rondas y eliminación de la ronda final redundante cuando la operación ya terminó o quedó enviada a Poma Guardian.
- **Prompts y esquemas compactos**: `-53%` en `DEFAULT_SYSTEM_PROMPT`, `-21%` en esquemas `tools` (añadiendo además `move_files` y `copy_files`) e historial acotado a los últimos 20 mensajes.
- **Diagnósticos de rendimiento internos**: nueva pestaña **Historial → Diagnósticos de rendimiento** con desglose por etapa (`LLM llamada`, `Autorización`, `Ejecución disco`, `Retorno / final`, `Llamadas / Reintentos`, `Archivos / Prompt` y confirmaciones pendientes) sin ensuciar el chat.

## [0.4.2] — 2026-12-26
### Correcciones críticas de Poma Guardian y herramientas de archivo
- **Tool Calling nativo en Ollama (`/api/chat` `tools` y `tool_calls`)**: Poma AI ahora envía herramientas reales (`list_directory`, `read_file`, `write_file`, `create_directory`, `move_file`, `delete_file` y `request_folder_access`) a los modelos compatibles, con bucle agéntico de hasta 5 rondas y *fallback* automático transparente (HTTP 400) para modelos pequeños sin soporte nativo de herramientas.
- **System prompt corregido en conversaciones nuevas y existentes**: `create_conversation` enviaba un `system_prompt` vacío; ahora todas las conversaciones reciben instrucciones claras indicando que Poma AI SÍ puede crear, editar, mover y eliminar archivos mediante Poma Guardian, sin pedir confirmación ni motivo por el chat cuando una carpeta ya está autorizada.
- **Limpieza del prefijo `\\?\` de Windows**: las rutas almacenadas en SQLite y enviadas al modelo ahora se normalizan (`C:\...` en vez de `\\?\C:\...`) con migración automática en bases de datos existentes y comprobación insensible a mayúsculas/subcarpetas.
- **Nuevas operaciones reales desde el Chat**: además de crear/editar/eliminar archivos, el modelo ya puede crear carpetas (`create_directory`) y mover/renombrar archivos (`move_file`) bajo autorización y copias de seguridad SHA-256 de Poma Guardian.
- **Cola FIFO en ventana de Poma Guardian**: cuando el modelo propone múltiples operaciones en un mismo turno, ahora se muestran en cola secuencial sin perder ninguna.
- **Permisos visibles y upsert de carpetas**: las etiquetas de Poma Guardian indican claramente `Lectura/Escritura` o `Solo lectura`, y aprobar escritura sobre una carpeta previamente de solo lectura actualiza su permiso correctamente.
- **Enlace del banner de Ollama actualizado**: el botón *Configurar* del chat cuando Ollama está desconectado ahora abre directamente la nueva pestaña **Proveedor local**.

## [0.4.1] — 2026-12-26
### Novedades y correcciones
- **Nueva pestaña «Proveedor local» debajo de Sistema**: toda la gestión de Ollama (estado, URL, Ejecutar/Cerrar, recomendador por hardware, catálogo por categorías, descargas con pausa/reanudar y borrado de modelos) pasa de Configuración a su propia pestaña dedicada en la barra lateral.
- **LibreHardwareMonitor en segundo plano**: al iniciar LibreHardwareMonitor desde Poma AI se configura automáticamente `LibreHardwareMonitor.config` (`startMinMenuItem`, `minTrayMenuItem` y servidor JSON local en el puerto `8085`) para abrirse oculto en segundo plano sin ventana en pantalla.
- **Lectura real de temperaturas de CPU y RAM corregida**: ahora lee instantáneamente desde el servidor JSON local de LibreHardwareMonitor (`127.0.0.1:8085/data.json`) con respaldo dual WMI (`Get-CimInstance` y `Get-WmiObject` sobre `root\LibreHardwareMonitor`) e invalida la caché al pulsar *Actualizar*.
- **Cierre real de LibreHardwareMonitor corregido**: al ejecutarse como Administrador en Windows, el cierre ahora eleva `taskkill` automáticamente si es necesario para terminar el proceso limpiamente.

## [0.4.0] — 2026-12-26
### Novedades
- **Gestor completo de modelos de Ollama dentro de Poma AI**:
  - Instala cualquier modelo oficial de Ollama directamente desde Configuración (catálogo por categorías: *Ligero / Rápido*, *Conversación*, *Programación*, *Razonamiento* y *Visión*, ordenados de menor a mayor exigencia y capacidad, más buscador por nombre para instalar cualquier etiqueta de Ollama).
  - **Recomendador automático según tu hardware** (RAM y VRAM reales detectadas), tamaño en disco de cada modelo y **aviso detallado antes de instalar un modelo demasiado exigente** explicando exactamente qué se queda corto en tu ordenador.
  - **Barra de progreso en vivo** con botones de **Pausar**, **Reanudar** (retomando capas en caché) y **Cancelar**, además de botón para **eliminar modelos instalados** y espacio total ocupado.
- **Cerrar Ollama**: nuevo botón para detener el servicio local de Ollama desde la barra superior, Inicio o Configuración (además de ejecutarlo en segundo plano).
- **Poma Guardian con explorador de carpetas nativo**: nuevo botón **Examinar...** para elegir carpetas visualmente desde Windows, conservando la opción de escribir la ruta manualmente.
- **Sonidos de notificación personalizables**: tono predeterminado integrado, opción de silenciar o subir tu propio archivo `.mp3` con botón de prueba, configurable **por separado** para **Poma Vigilance** y para cada regla de notificación de **Poma Auto**.
- **Carpetas de conversaciones dentro de Proyectos (Chat)**: crea, renombra y elimina subcarpetas dentro de cualquier proyecto y asigna o mueve chats a carpetas específicas.
- **Control de LibreHardwareMonitor en Poma System**: aviso interactivo cuando no está instalado (al tocarlo abre la página oficial de descarga, más botón para ubicar su `.exe`) y botones directos para **Ejecutar** y **Cerrar** LibreHardwareMonitor.

## [0.3.3] — 2026-12-26
### Novedades y correcciones
- **Informes de novedades desplegables por versión**: la pestaña **Versión** ahora integra directamente el historial completo de informes (`v0.1.0` hasta la versión actual y futuras versiones detectadas) con paneles desplegables interactivos para consultar en cualquier momento las novedades y correcciones de cada versión, incluso sin conexión o cuando Poma AI ya está al día.

## [0.3.2] — 2026-12-26
### Correcciones
- **Ollama 100% en segundo plano al iniciarlo desde Poma AI**: al pulsar *Ejecutar Ollama* (o desde Poma Auto), ahora arranca directamente el demonio local `ollama.exe serve` con `CREATE_NO_WINDOW` y entrada/salida nula, evitando que se abra tanto la ventana de Ollama Desktop como cualquier consola CMD en pantalla.

## [0.3.1] — 2026-12-26
### Correcciones
- **Falso positivo de arranque en Poma Optimizer corregido**: en Windows, las aplicaciones deshabilitadas desde el Administrador de tareas permanecen en `HKCU\...\Run` pero marcadas como desactivadas en `Explorer\StartupApproved\Run` y `StartupFolder`. Ahora se cruza dicha clave para contar únicamente las aplicaciones de inicio realmente **activas** y mostrar sus nombres exactos en la evidencia.
- **Pestaña Versión persistente y más limpia**: el informe de última versión y el progreso de actualización ahora se conservan en el estado global al cambiar de pestaña y volver, y se han retirado los paneles innecesarios de *Origen de actualizaciones* y *Arquitectura de actualizaciones*.
- **Temperatura de CPU en Windows (fin del valor fijo `27.9 °C`)**: prioriza sensores reales de `LibreHardwareMonitor` / `OpenHardwareMonitor` (WMI) cuando están disponibles, filtra el valor ficticio estático de zonas ACPI de Windows (`301 K` = `27.9 °C`) para no mostrar lecturas falsas congeladas y reduce la caché térmica a 6 segundos para refresco en vivo.

## [0.3.0] — 2026-12-26
### Novedades
- **Nuevo logo e icono oficial de Poma AI**: aplicado en la interfaz interna, favicon, icono de ventana, instalador de Windows y acceso directo de escritorio.
- **Creación y edición real de archivos desde el Chat con Poma Guardian**: el modelo ya puede crear y modificar archivos dentro de carpetas autorizadas (mediante bloques `[POMA_WRITE_FILE]`). En modo *Preguntar siempre* aparece la ventana de confirmación de Poma Guardian con diff previo y copia de seguridad; en modo *No preguntar (no recomendado)* guarda directamente dejando registro en Auditoría y backup SHA-256.
- **Poma Auto (antes «Automatizaciones»)**: nuevo constructor de disparadores totalmente personalizables (manual, cada X minutos, diario a una hora HH:MM o por umbral exacto de CPU, temperatura CPU, RAM, GPU, VRAM, temperatura GPU o disco) y nuevas acciones (`start_ollama`, `save_system_report`, `open_url` además de notificación nativa, diagnóstico, limpieza segura y prompt IA).
- **Poma Vigilance**: configuración de segundo plano simplificada en un único interruptor (*«Al iniciar el equipo, se ejecuta en segundo plano con bajo consumo y manda un aviso directo al ordenador cuando alguno de los umbrales de alerta se supera»*). La frecuencia en segundo plano solo se despliega al activarlo, mientras los umbrales de alerta permanecen siempre visibles para avisos dentro de la app.
- **Permisos por herramienta (Poma Guardian)**: todas las herramientas pasan a *Preguntar siempre* por defecto y se añade la opción **No preguntar (no recomendado)**.
- **Nueva organización de la barra lateral**: Inicio, Chat, Poma Guardian, Poma Optimizer, Poma Auto, Sistema e Historial.

### Correcciones
- **Cero ventanas CMD emergentes en Windows**: al iniciar Ollama (priorizando la app GUI `ollama app.exe` y sin `DETACHED_PROCESS`), al enviar el primer prompt y durante el reposo/monitorización.
- **Poma System sin congelaciones**: la lectura de métricas de hardware y el análisis de Poma Optimizer se ejecutan ahora de forma asíncrona en segundo plano (`spawn_blocking`) con caché térmica para mantener la interfaz siempre fluida.
- **Notificaciones reales al equipo en Poma Auto**: la acción de notificación ahora envía una notificación nativa de Windows además del registro interno.
- **Eliminación de falsos positivos en Poma Optimizer**: el conteo de aplicaciones de inicio se limita a programas de arranque del usuario (`HKCU\...\Run` y carpeta `Startup`) y la limpieza de temporales solo se sugiere si realmente existen archivos antiguos (>24 h) pendientes de limpiar.
- **Versión superior izquierda corregida**: el indicador bajo el logo lee ahora la versión real compilada del binario en lugar de quedar fijado en `0.1.0`.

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
