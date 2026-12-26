# Guía de actualizaciones automáticas — Poma AI (Código privado + Releases públicas)

Poma AI utiliza el sistema oficial de actualizaciones firmadas de **Tauri 2** (`tauri-plugin-updater` + `tauri-plugin-process`) con una arquitectura separada para proteger el código fuente:

- **Repositorio privado**: almacena el código fuente y ejecuta GitHub Actions (`.github/workflows/release.yml`).
- **Repositorio público de actualizaciones**: `https://github.com/danielnunezfernandez1-gif/poma-ai-updates` — aloja exclusivamente los artefactos firmados de cada release (`Poma_AI_<ver>_x64-setup.exe`, `.sig`, `latest.json` y `SHA256SUMS.txt`). Nunca recibe código fuente ni secretos.

---

## 1. Colocar la clave pública (Minisign)

Con el par de claves ya generado en tu PC, abre el archivo `.pub` (clave pública, NO la privada):

- **Opción recomendada (en `src-tauri/tauri.conf.json`):** sustituye `"REPLACE_WITH_TAURI_PUBLIC_KEY"` en `plugins.updater.pubkey` por el contenido exacto de tu clave pública.
- **Opción alternativa (por variable de CI):** déjalo como está o añade además la variable de repositorio `POMA_UPDATER_PUBKEY` en GitHub Actions. Si `POMA_UPDATER_PUBKEY` está definida, el workflow la valida y la inyecta automáticamente en compilación.

> **Seguridad:** la clave pública puede estar en `tauri.conf.json` sin riesgo (solo sirve para verificar firmas). **Nunca** subas la clave privada ni su contraseña al repositorio.

---

## 2. Configurar el token para publicar en el repositorio público (`UPDATES_REPO_TOKEN`)

El `GITHUB_TOKEN` automático de GitHub Actions solo tiene permisos en el repositorio privado donde corre el workflow; no puede crear releases en `danielnunezfernandez1-gif/poma-ai-updates`.

Crea un **Fine-Grained Personal Access Token** con permiso mínimo:
1. En GitHub: **Settings → Developer settings → Personal access tokens → Fine-grained tokens → Generate new token**.
2. **Repository access**: elige **Only select repositories** y marca únicamente `danielnunezfernandez1-gif/poma-ai-updates`.
3. **Repository permissions**:
   - **Contents**: `Read and write` (necesario para crear releases y subir assets).
   - **Metadata**: `Read-only` (se selecciona automáticamente).
   - Deja todo lo demás en `No access`.
4. Genera el token y cópialo una sola vez.

---

## 3. Configurar Secretos y Variables en el repositorio PRIVADO

En tu repositorio **privado** de Poma AI ve a **Settings → Secrets and variables → Actions**:

### Secrets (*Repository secrets*)
| Nombre | Valor |
| :--- | :--- |
| `TAURI_SIGNING_PRIVATE_KEY` | Contenido completo de tu archivo de clave privada `.key` |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Contraseña de tu clave privada (si la creaste sin contraseña, deja este secreto vacío o sin definir) |
| `UPDATES_REPO_TOKEN` | El Fine-Grained PAT creado en el paso 2 |

### Variables (*Repository variables*, opcional si ya pusiste la pubkey en `tauri.conf.json`)
| Nombre | Valor |
| :--- | :--- |
| `POMA_UPDATER_PUBKEY` | Contenido de tu archivo `.pub` (clave pública Minisign) |

---

## 4. Publicar la primera versión (`v0.1.0`)

Cuando hayas configurado los secretos y la clave pública:

```bash
git tag v0.1.0
git push origin v0.1.0
```

El workflow `.github/workflows/release.yml` hará automáticamente:
1. Compilar y ejecutar las pruebas Rust (`cargo test`).
2. Compilar el instalador Windows NSIS con `createUpdaterArtifacts: true` y firmarlo con tu clave privada.
3. Normalizar el nombre del instalador (`Poma_AI_0.1.0_x64-setup.exe`) y su firma (`.sig`).
4. Generar `latest.json` apuntando exclusivamente a `https://github.com/danielnunezfernandez1-gif/poma-ai-updates/releases/download/v0.1.0/Poma_AI_0.1.0_x64-setup.exe`.
5. Verificar que `latest.json` es JSON válido, que la firma no está vacía y que la URL pertenece al repositorio público.
6. Crear/actualizar la release `v0.1.0` en `danielnunezfernandez1-gif/poma-ai-updates` y subir solo los binarios firmados, `latest.json` y `SHA256SUMS.txt`.

---

## 5. Lanzar futuras actualizaciones (ej. `v0.1.1`)

1. Actualiza la versión en `package.json`, `src-tauri/Cargo.toml` y `src-tauri/tauri.conf.json`.
2. Haz commit y sube la nueva etiqueta (`git tag v0.1.1 && git push origin main && git push origin v0.1.1`).
3. En la app instalada (`v0.1.0`), abre **Versión → Buscar actualizaciones → Actualizar desde Poma AI → Reiniciar ahora**.

> **Compilación local sin clave privada:** como `createUpdaterArtifacts` está activo en `tauri.conf.json`, si alguna vez quieres compilar en tu PC sin definir `TAURI_SIGNING_PRIVATE_KEY`, ejecuta:
> `npx tauri build --bundles nsis --config '{"bundle":{"createUpdaterArtifacts":false}}'`
