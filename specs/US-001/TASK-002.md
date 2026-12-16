# TASK-002 — El cliente comprueba su token del llavero y lo guarda con `guardar-token`

- **Historia:** US-001
- **Track:** T3
- **Estado:** Ready
- **Agente asignado:** programador
- **Nivel de modelo:** estándar
- **Datos que ve el rol:** solo código
- **Depende de:** TASK-001
- **Riesgo:** Alto (llavero en dos sistemas; la CI de Linux no tiene llavero)
- **Ciclos FAIL acumulados:** 0
- **Presupuesto de producción:** 240
- **Presupuesto de pruebas:** 330 (estimado)
- **Dependencias nuevas autorizadas:** `keyring` 3 con `features = ["windows-native", "async-secret-service", "tokio", "crypto-rust"]` (servicio de secretos por zbus, en Rust puro: no pide `libdbus` en la CI) y `rpassword` 7, solo en `akashic-desktop`

## Objetivo y resultado esperado
Al abrir y en cada "Reintentar", el cliente consulta la salud de la API y luego `/api/session` con su token, y la tarjeta de estado muestra uno de los textos de `plan.md`. El token sale del llavero del sistema en `akashic-desktop` y de un archivo en el driver de pruebas. `akashic-desktop guardar-token` lo guarda en el llavero sin eco.

## Alcance
- `finanzas-contract`: ninguno (usa `SessionResponse` y `Problem` de TASK-001).
- `finanzas-ui`: el trait de origen del token, la consulta de sesión, los estados y textos nuevos, la vista.
- `finanzas-ui-driver`: el origen por archivo (`FINANZAS_UI_TOKEN_FILE`).
- `akashic-desktop`: el origen por llavero, el subcomando `guardar-token` y `main`.

## Fuera de alcance
- El servidor (TASK-001). Borrar el token. Una pantalla para escribirlo. Velada, Aki, fuentes.

## Piezas
| Pieza | Nueva o existente | Responsabilidad (una) |
|---|---|---|
| `finanzas-ui/src/token.rs` `pub trait TokenSource: Send + Sync { fn read(&self) -> Result<Option<String>, TokenUnavailable>; }` y `pub struct TokenUnavailable` | nueva | Dar el token del cliente, o ninguno, o decir que no hay llavero |
| `finanzas-ui/src/api/session.rs` `fetch_session(base_url, token) -> Result<SessionResponse, SessionError>`; `SessionError { Network, Rejected, Http, Body }` | nueva | Consultar `/api/session` con `Authorization: Bearer` |
| `finanzas-ui/src/inicio/state.rs` `Connection` | existente | Estados: `Checking`, `Connected{version}`, `Failed{url}`, `MissingToken`, `Rejected`, `KeyringUnavailable`; `is_error()` |
| `finanzas-ui/src/inicio/check.rs` `check(url, &dyn TokenSource) -> Connection` | nueva | Encadenar salud → token → sesión (corre en el ejecutor de fondo) |
| `finanzas-ui/src/inicio/texts.rs` | existente | Los textos nuevos de `plan.md` |
| `finanzas-ui/src/inicio/view.rs` `InicioView::new(url, token: Arc<dyn TokenSource>, window, cx)` | existente | Lanzar `check` y mostrar el estado; "Reintentar" en todo estado de error |
| `finanzas-ui-driver` `FileToken { path: Option<PathBuf> }` (en `runner.rs` o un módulo propio) y `main.rs` | existente | Leer el token del archivo en cada `read` |
| `akashic-desktop/src/keyring.rs` `KeyringToken { entry }`, `pub fn entry() -> keyring::Result<Entry>` (servicio `akashic-finanzas`, usuario `escritorio`), `save(&Entry, &str)` | nueva | Leer y escribir el token en el llavero |
| `akashic-desktop/src/save_token.rs` `run(entry, input: io::Result<String>) -> (ExitCode, &'static str)` | nueva | El subcomando `guardar-token`, sin E/S de consola dentro |
| `akashic-desktop/src/main.rs` | existente | Despachar: sin argumentos abre la ventana; `guardar-token` pide el token con `rpassword::prompt_password("Token: ")` y llama a `save_token::run`; otro argumento → `Uso: akashic-desktop [guardar-token]`, código 2 |

## Patrón (nivel 2)
- **Usado:** trait `TokenSource`. Razón presente: dos implementaciones reales (llavero en el escritorio, archivo en el driver de pruebas: la CI de Linux no tiene llavero) y `finanzas-ui` no puede depender de `keyring` (lo dejaría en el driver y en las pruebas).

## Lo que no se hace
- No se agrega ningún paso nuevo al driver (`Step`): el token "se guarda" en las pruebas escribiendo el archivo.
- `akashic-desktop` no lee el token de variables de entorno ni de archivos, nunca (D-02). `FileToken` vive solo en el driver.
- No se cae a un archivo plano si el llavero falla.
- No se guarda el token en memoria entre comprobaciones: cada `check` lo lee de nuevo (así "Reintentar" ve el token recién guardado).
- No se crea un trait de cliente HTTP (catálogo: decidido no usar).
- No se agrega reintento automático (EN-001 D-02).
- No se recorta el token salvo el fin de línea que deja la consola (`trim_end_matches(['\r', '\n'])`).

## Nivel 1 donde no es obvio
- `check` (orden fijo): 1) `fetch_health`; error → `Failed{url}`. 2) `token.read()`: `Err` → `KeyringUnavailable`; `Ok(None)` o cadena vacía → `MissingToken` (no se llama a `/api/session`). 3) `fetch_session`: `Rejected` → `Rejected`; `Network`/`Http`/`Body` → `Failed{url}`; `Ok` → `Connected{version}` con la versión de la salud. La transición pura de cada paso vive en `Connection` (funciones `from_*`, como `from_result`) y se prueba sin red.
- `fetch_session`: mismo cliente que `fetch_health` (timeout 3 s, sin redirecciones). 401 → `Rejected`; otro ≠ 200 → `Http`; cuerpo que no es `SessionResponse` → `Body`.
- `KeyringToken::read`: `get_password()`; `Err(NoEntry)` → `Ok(None)`; cualquier otro error → `Err(TokenUnavailable)`. `save`: `set_password` (reemplaza). Las pruebas usan `keyring::mock` creando el `Entry` con `Entry::new_with_credential`, **nunca** `set_default_credential_builder` (estado global entre pruebas en paralelo).
- `save_token::run`: entrada `Err` o vacía tras quitar el fin de línea → `El token está vacío; no se guardó` (código 1, sin tocar el llavero); `entry`/`save` con error → `No encontré el llavero del sistema; el token no se guardó` (código 1); éxito → `Token guardado en el llavero del sistema` (código 0). `main` imprime el mensaje (error por `stderr`) y nunca imprime el token.
- `FileToken::read`: `path` `None` o archivo inexistente → `Ok(None)`; contenido con el fin de línea quitado; vacío → `Ok(None)`; otro error de E/S → `Err(TokenUnavailable)`. El driver toma la ruta de `FINANZAS_UI_TOKEN_FILE` en `main` con la búsqueda por función que ya usa para la URL.

## Comportamiento dinámico de la interfaz
| Transición (qué la causa) | Adónde va el foco | Qué se anuncia y en qué región | Anillo de foco |
|---|---|---|---|
| Carga inicial | no se mueve | `Conectando con la API…` en `api-status` (`Role::Status`, montada desde el inicio, como EN-001) | — |
| Comprobación termina en `Connected` | no se mueve; "Reintentar" no existe | `Conectado a la API · versión X` en `api-status` | — |
| Comprobación termina en cualquier error (`Failed`, `MissingToken`, `Rejected`, `KeyringUnavailable`) | a "Reintentar" (como EN-001) | su texto en `api-status` | sí, el borde `Tea::WINE` de EN-001 |
| Clic, Enter o Espacio en "Reintentar" | se suelta (`blur`); "Reintentar" desaparece mientras comprueba | `Conectando con la API…` | — |

- Una sola región de estado (`api-status`); el botón vive fuera de ella (como EN-001).
- Sin espacio reservado: igual que EN-001.
- **Respuestas que cubren las pruebas técnicas:** sesión 200 válida, 200 con cuerpo inesperado, 401, 500, red caída; salud caída con token (no se llama a la sesión); sin token (no se llama a la sesión); llavero no disponible.

## Pruebas que la tarea obliga a cambiar
| Prueba | Por qué cambia | En la superficie |
|---|---|---|
| `finanzas-ui/src/api/health.rs` ayudante `tests::server` | afirma que la única consulta es `GET /api/health`; debe aceptar la ruta esperada por respuesta y devolver la cabecera `Authorization` recibida | sí |
| `finanzas-ui/src/inicio/view.rs` (pruebas) | `InicioView::new` recibe el origen del token; el servidor falso responde también `/api/session` | sí |
| `finanzas-ui/src/inicio/state.rs` (pruebas) | estados nuevos | sí |
| `finanzas-ui-driver/src/runner.rs` (pruebas con `Runner::new`) | `Runner::new` recibe la ruta del archivo | sí |
| `tests/acceptance/support/fixture.ts` | el driver necesita `FINANZAS_UI_TOKEN_FILE` y el servidor `FINANZAS_DESKTOP_TOKEN`: lo cambia QA en el PR de la historia | no (QA) |

## Pruebas técnicas pedidas
- `session.rs`: 200 válido; 200 no JSON → `Body`; 401 → `Rejected`; 500 → `Http`; conexión rechazada → `Network`; la consulta lleva `Authorization: Bearer <token>`.
- `state.rs`/`check.rs`: una fila por rama del orden de `check` (7 casos), con un `TokenSource` de prueba; **propiedad**: para cualquier versión y URL, `Connected` conserva la versión y `Failed` la URL (amplía la existente).
- `texts.rs`: cada estado con su texto exacto.
- `view.rs`: sin token → texto y foco en "Reintentar"; rechazado → texto; guardar el token (el `TokenSource` de prueba cambia) y "Reintentar" → `Conectado…`.
- `keyring.rs`: con `mock`: leer sin entrada → `None`; guardar y leer → el mismo; guardar dos veces → el último; error de plataforma → `TokenUnavailable`.
- `save_token.rs`: éxito, entrada vacía, entrada `Err`, llavero con error; el mensaje nunca contiene el token. **Propiedad**: para cualquier token no vacío, `run` con el mock lo guarda tal cual tras quitar solo `\r\n`.
- `FileToken`: sin ruta, archivo ausente, archivo con `token\n`, archivo vacío.

## Plan de commits
1. `feat(US-001): el cliente comprueba su token antes de decir que está conectado` — `token.rs`, `session.rs`, `state.rs`, `check.rs`, `texts.rs`, `view.rs`, el driver con `FileToken` y `akashic-desktop/main.rs` con `KeyringToken` (`keyring.rs`, solo lectura), con sus pruebas (AC-06 a AC-08 y la parte del cliente de AC-10). Va en un solo commit porque cambiar la firma de `InicioView::new` obliga a cambiar a quienes la llaman.
2. `feat(US-001): guardar-token guarda el token en el llavero` — `save` en `keyring.rs`, `save_token.rs`, el despacho en `main.rs`, `rpassword`, con sus pruebas (AC-09 y la parte del comando de AC-10).

## ¿Cambia el catálogo de diseño?
Sí: "origen del token por trait (llavero en el escritorio, archivo en el driver)" y "el escritorio nunca lee el token de variables ni archivos".
