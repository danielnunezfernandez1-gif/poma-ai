# Guía de Instalación — Poma AI v0.1.0

## Windows 10 / 11 (x64)

1. Descarga `Poma AI_0.1.0_x64-setup.exe`.
2. Ejecuta el instalador. Se instala en modo **usuario actual** (`currentUser`), por lo que no requiere permisos de administrador permanentes.
3. Si tu sistema no dispone de Microsoft Edge WebView2 Runtime, el instalador descargará el bootstrapper oficial de forma automática.
4. Abre **Poma AI** desde el menú Inicio o el acceso directo del escritorio.

## Uso con Ollama (opcional, recomendado)

Poma AI funciona incluso sin Ollama conectado (puedes consultar historial, métricas del sistema y Poma Files). Para habilitar el chat con modelos locales:

1. Instala Ollama desde https://ollama.com/download.
2. Inicia el servicio de Ollama y descarga un modelo manualmente (por ejemplo: `ollama pull llama3.2:3b`).
3. En Poma AI, pulsa el icono de actualizar junto al selector de modelos o ve a **Configuración → Proveedor local: Ollama**.

## Desinstalación

Desde **Configuración de Windows → Aplicaciones → Poma AI → Desinstalar**.
Los datos locales se almacenan en `%APPDATA%\com.pomaai.desktop\`.
