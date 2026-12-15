# TASK-002 — El cliente de escritorio abre una ventana con la tarjeta de estado de la API

- **Enabler:** EN-001
- **Track:** T2
- **Estado:** Ready
- **Agente asignado:** programador
- **Nivel de modelo:** estándar
- **Datos que ve el rol:** solo código
- **Depende de:** TASK-001 (necesita el workspace y `finanzas-contract`)
- **Riesgo:** Alto (GPUI y gpui-kit antes de la 1.0; su plataforma de prueba)
- **Ciclos FAIL acumulados:** 0

## Objetivo y resultado esperado
`akashic-desktop` abre una ventana de 1280 × 800 con la pantalla `inicio` de `finanzas-ui`: la tarjeta de estado de `plan.md` (conectando, conectado con versión, error con Reintentar), con su modelo de estado probado sin ventana.

## Alcance
- `akashic-ui`: la paleta Rosa de té y las medidas de los tokens que usa la tarjeta.
- `finanzas-ui`: el cliente HTTP de salud, el modelo de estado de la conexión, los textos de `inicio` y la vista `inicio`.
- `akashic-desktop`: el binario que abre la ventana.
- Las líneas de estas crates en el `Cargo.toml` raíz y `Cargo.lock`.

## Fuera de alcance
- El driver `finanzas-ui-driver` y la imagen Docker (TASK-003).
- Velada, fondos, fuentes, Aki y ornamentos (US-035 y la historia que los usa).
- Navegación, barra lateral u otras pantallas.
- Reintento automático (D-02). Token y llavero (US-001).
- Las crates del servidor (TASK-001).

## Criterios que pone en verde
`none` (`TASK-002.criteria`): pone en verde sus pruebas técnicas; AC-05 y AC-06 los pone en verde TASK-003 con el driver.

## Contexto técnico
- ADR-001 (GPUI + gpui-kit a versión fija: `gpui-kit = "=0.13.0"`), `docs/design/GUIA-GPUI.md`, `docs/design/tokens/akashic-tokens.json` (los tokens rigen los valores), D-01, D-02, D-06.
- Regla de arquitectura: el cliente solo depende de `finanzas-contract` entre las crates del proyecto (`ci/client-deps.sh` lo comprueba).

## Superficie de cambio
`specs/EN-001/TASK-002.scope`.

## Restricciones y permisos
Dependencias autorizadas: `gpui-kit` (=0.13.0, con la feature de pruebas solo en `dev-dependencies`), `reqwest` (rustls, json; sin `native-tls`), `serde_json`, `url`, `proptest` (dev). Ninguna otra sin preguntar.

## Nota de diseño

### Piezas
| Pieza | Nueva o existente | Responsabilidad (una) |
|---|---|---|
| `akashic-ui/src/theme.rs` → `RosaDeTe` | Nueva | Los 14 colores de Rosa de té tal cual `akashic-tokens.json` (en `Hsla`/`Rgba` de GPUI) |
| `akashic-ui/src/metrics.rs` | Nueva | Radios (`card` 16, `button` 10) y la escala de espaciado de los tokens |
| `finanzas-ui/src/api/health.rs` → `fetch_health(base_url)` | Nueva | Hacer `GET {base}/api/health` y devolver `HealthResponse` o `HealthError` (red, estado ≠ 200, cuerpo inesperado o `status` ≠ `"ok"`) |
| `finanzas-ui/src/inicio/state.rs` → `Connection` | Nueva | El estado: `Checking`, `Connected { version }`, `Failed { url }`, y la función pura `Connection::from_result(url, result)` |
| `finanzas-ui/src/inicio/texts.rs` | Nueva | Los textos de `inicio` en español de Costa Rica (regla 14: textos por pantalla) |
| `finanzas-ui/src/inicio/view.rs` → `InicioView` | Nueva | Pintar la tarjeta según `Connection` con los ids `app-title`, `api-status`, `retry`, y lanzar la consulta al montarse y al pulsar Reintentar |
| `finanzas-ui/src/config.rs` → `api_url_from(lookup)` | Nueva | Elegir la dirección: `FINANZAS_API_URL`, si no `AES_RUN_API`, si no `http://localhost:5080`; sin barra final |
| `akashic-desktop/src/main.rs` | Nueva | Abrir la ventana con `InicioView` y la dirección del entorno |

### Patrón (nivel 2)
- **Ninguno.** Un solo módulo y una sola pantalla: el shell no tiene registro de módulos todavía (llega con la segunda pantalla o con CH-001).

### Qué no se hace
- No se crea un trait de cliente HTTP: `fetch_health` se prueba contra un servidor HTTP de prueba local (`std::net::TcpListener` en un hilo), no con un doble.
- No se crea un sistema de temas ni Velada: solo las constantes de Rosa de té.
- No se cargan fuentes: la fuente del sistema hasta la historia que traiga las de los tokens.
- No hay temporizador de reintento (D-02) ni caché de la última versión.
- La vista no decide nada: lee `Connection` y llama a `fetch_health` en un ejecutor de fondo de GPUI; toda la lógica vive en `state.rs`, `health.rs` y `config.rs`.
- `akashic-desktop` no conoce HTTP ni `finanzas-contract`: solo monta la vista.

### Comportamiento dinámico de la interfaz
| Transición (qué la causa) | A dónde va el foco | Qué se anuncia | Anillo de foco |
|---|---|---|---|
| Carga inicial → `Checking` | No se mueve (ventana) | `api-status` con "Conectando con la API…" | No: elemento de estado |
| Respuesta válida → `Connected` | No se mueve | `api-status`: "Conectado a la API · versión X"; desaparece `retry` | No |
| Cualquier fallo → `Failed` | Al botón `retry` | `api-status`: "No pude conectar con la API en <url>" | Sí en `retry`, con teclado y ratón, color `RosaDeTe.wine` |
| Clic o Enter/Espacio en `retry` → `Checking` | Se queda en la tarjeta (el botón desaparece, el foco vuelve a la ventana) | "Conectando con la API…" | — |

- `retry` se activa con clic, Enter y Espacio. Mientras está en `Checking`, otro clic no lanza una segunda consulta (el botón no existe en ese estado).
- **Respuestas que cubren las pruebas técnicas:** 200 válido; 500; conexión rechazada; 200 con cuerpo que no es JSON; 200 con JSON sin `version`; 200 con `status` distinto de `"ok"`.

### Nivel 1 donde no es obvio
- La E/S es `fetch_health` (bloqueante con `reqwest::blocking`, lanzada desde el ejecutor de fondo de GPUI, tiempo máximo 3 s). Su resultado entra por `Connection::from_result`, que es pura.
- La dirección se lee una vez en `main` (y en el driver) con `api_url_from(|k| std::env::var(k).ok())`.

### Pruebas técnicas (presupuesto ≈ 200 líneas)
- `state.rs`: una prueba por cada respuesta de la lista anterior. **Propiedad:** `from_result` nunca entra en pánico y, si devuelve `Connected`, la versión es exactamente la del cuerpo.
- `view.rs` (D-10): en `Failed`, sin pulsar Reintentar y tras correr el ejecutor de la plataforma de prueba hasta quedar en reposo (avanzando su reloj 60 s), no se hace ninguna consulta nueva: el servidor de prueba local cuenta una sola petición.
- `config.rs`: precedencia de las tres fuentes; barra final quitada. **Propiedad:** el resultado nunca termina en `/`.
- `health.rs`: contra el servidor de prueba local, los seis casos.
- `view.rs` con la plataforma de prueba de gpui-kit (`TestAppContext`/`VisualTestContext`): el texto de `api-status` en cada estado y que `retry` solo existe en `Failed`. **Si la plataforma de prueba no permite montar la vista o leer sus elementos, la tarea termina BLOCKED** con lo que se intentó (D-04).
- `theme.rs`: cada color coincide con `akashic-tokens.json` (la prueba lee el JSON con `include_str!("../../../docs/design/tokens/akashic-tokens.json")`).

### Plan de commits
1. `feat(EN-001): Rosa de té tokens in akashic-ui` + su prueba.
2. `feat(EN-001): health client and connection state` — `config.rs`, `health.rs`, `state.rs` y sus pruebas.
3. `feat(EN-001): inicio status card view` — `texts.rs`, `view.rs` y sus pruebas.
4. `feat(EN-001): desktop window` — `akashic-desktop`.

### ¿Cambia el catálogo de diseño?
Sí, al cierre: estado de pantalla en un tipo puro separado de la vista; textos por pantalla; cliente HTTP sin trait, probado contra un servidor local.

## Comandos de validación exactos
```
cargo test -p akashic-ui -p finanzas-ui --locked
cargo clippy --workspace --all-targets --locked -- -D warnings && cargo fmt --all --check
cargo build --workspace --locked
```
Prueba manual en Windows: `FINANZAS_API_URL=http://localhost:5080 target/debug/akashic-desktop` con y sin el servidor.

## Pruebas de regresión afectadas
| Archivo | ¿Cambia? | Por qué |
|---|---|---|
| Pruebas de TASK-001 | No | No toca las crates del servidor |

## Presupuesto
- **Presupuesto de producción:** 240
- **Presupuesto de pruebas:** 200

## Condición de cierre
`bash ci/validate.sh` en verde (incluida la regla de dependencias del cliente) y la ventana abre en Windows en los tres estados.
