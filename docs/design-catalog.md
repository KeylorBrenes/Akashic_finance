# Catálogo de diseño — Akashic Finanzas

La memoria de diseño del proyecto (10 §6). El orquestador lo lee antes de cada nota de diseño y lo actualiza al cerrar cada ítem.

## Patrones en uso (nivel 2)
| Patrón | Dónde | Razón presente | Desde |
|---|---|---|---|
| Vivo y listo separados; el reintento con la base ocurre en cada consulta de listo (sin temporizador) | `finanzas-api` (`health.rs`), `finanzas-store::Database::check` | Cualquier orquestador (compose hoy, quizá k3s) distingue proceso vivo de servicio listo | EN-001 |
| Problem Details (RFC 9457) también en el fallback 404 y en el 405, con `title` en español | `finanzas-api::router`, `problem.rs` | El contrato exige un solo formato de error, también en lo que el framework decide por defecto | EN-001 |
| `utoipa::ToSchema` del contrato detrás de la feature `openapi` | `finanzas-contract` | El cliente comparte el contrato y no debe compilar utoipa | EN-001 |
| El estado de una pantalla es un tipo puro con su transición (`from_result`), separado de la vista | `finanzas-ui/src/inicio/state.rs` | Las vistas no tienen lógica (arquitectura); el estado se prueba sin ventana | EN-001 |
| Textos por pantalla (`<pantalla>/texts.rs`) | `finanzas-ui` | Evitar el archivo de traducciones compartido que choca entre ítems (aes-harness 14) | EN-001 |
| Driver de interfaz por pasos, con un mapa de pantallas (`match`) que crece con cada pantalla | `finanzas-ui-driver` | `AES_UI_DRIVER` (ADR-001): aceptación y prueba manual sin ventana | EN-001 |
| Imagen multi-etapa sin root, con la versión en una etiqueta y la configuración solo por entorno | `Dockerfile`, `compose.yaml` | Lista para cualquier orquestador (arquitectura, despliegue) | EN-001 |
| Autenticación por una capa sobre **todo** el router (`Router::layer` después de los fallbacks) con una lista explícita de rutas abiertas (`OPEN`, comparación exacta de la ruta, cualquier método); el consumidor viaja como extensión de la petición | `finanzas-api/src/auth.rs` | Toda ruta futura nace protegida (US-001 D-01); una ruta inexistente sin token da 401, no revela qué rutas existen | US-001 |
| Origen del token del cliente por trait (`TokenSource`): llavero en el escritorio, archivo en el driver de pruebas; se lee de nuevo en cada comprobación | `finanzas-ui/src/token.rs`, `akashic-desktop/src/keyring.rs`, `finanzas-ui-driver/src/file_token.rs` | Dos implementaciones reales (la CI de Linux no tiene llavero) y `finanzas-ui` no depende de `keyring` | US-001 |
| Un subcomando del escritorio es una función pura `run(entrada) -> (código, mensaje)`; la E/S de consola (sin eco) queda en `main` | `akashic-desktop/src/save_token.rs` | Probar el comando sin consola real (el llavero, con `keyring::mock` por `Entry::new_with_credential`) | US-001 |
| Unicidad de un valor normalizado por clave primaria en la base (`entity_senders.address`), con el alta completa en una transacción; la normalización ocurre antes de escribir | `migrations/20261220154106_create_entities.sql`, `finanzas-store/src/entities.rs` | Las altas simultáneas no pueden compartir un remitente ni dejar una entidad a medias (AC-03 y AC-04) | US-002 |
| Shell del escritorio: solo vive la pantalla visible, y la navegación mueve el foco a su ítem | `finanzas-ui/src/shell.rs` | Una consulta asíncrona de una pantalla oculta no puede mover el foco (TASK-002, F-11) | US-002 |
| Solo se aplica la respuesta de la consulta más reciente (contador de consultas en la vista) | `finanzas-ui/src/cuentas/view.rs` | Una respuesta vieja no pisa el listado después de un alta (TASK-003, F-6) | US-002 |
| Formulario accesible: conserva lo escrito ante cualquier error y enfoca el campo o la acción que debe corregirse | `finanzas-ui/src/cuentas/form.rs`, `cuentas/state.rs` | AC-02 a AC-04: corregir o reintentar sin reescribir | US-002 |
| Driver de interfaz: encuentra los controles en lo que la pantalla registra (un elemento con id y foco propio), por id o por su texto, y opera la misma raíz que la aplicación. Un control ausente u oculto da `FAIL` de inmediato; por texto solo se encuentran los controles cuyo texto se ve | `finanzas-ui-driver/src/runner.rs` | Un control nuevo se puede operar sin tocar el driver, y un error de prueba se distingue de un texto que no aparece | US-002, ST-001 |
| Un solo cliente HTTP por proceso (`api::client::client()`, un `OnceLock`); un fallo al construirlo no se guarda, y el token viaja en cada consulta, nunca en el cliente | `finanzas-ui/src/api/client.rs` | Reutilizar conexiones y no levantar un hilo por consulta; toda consulta nueva del escritorio lo usa | BUG-005 |
| Servidores falsos en las pruebas del cliente: responden `Connection: close` si atienden una consulta por conexión, y ninguna prueba suelta un puerto para usarlo después. Un servicio que rechaza la conexión es `http://127.0.0.1:1`; uno que se corta y vuelve conserva su `TcpListener` | `finanzas-ui-driver/src/runner/tests/`, `finanzas-ui/src/api/` (pruebas) | El cliente compartido reutiliza conexiones, y otra prueba puede recibir un puerto soltado: las dos cosas daban fallas intermitentes. `BUG-009.verify` rechaza la cabecera ausente y el puerto soltado en la misma instrucción | BUG-009, CH-023 |
| La ventana monta `gpui_kit::base::Root` con `shell::root`, igual en la aplicación y en el driver; la biblioteca se prepara una sola vez en `setup::init_once` | `finanzas-ui/src/shell.rs`, `finanzas-ui/src/setup.rs` | `Root` es quien asocia Tab y Mayús+Tab, también sin nada enfocado | ST-001 |
| Un formulario con campos de texto declara su contexto de teclado y sus acciones de campo siguiente y anterior | `finanzas-ui/src/cuentas/form.rs` | Los campos de la biblioteca usan Tab para la sangría y atraparían el foco | ST-001 |
| Las pruebas de teclado pulsan la tecla (`w.press`) sobre `shell::root`; `focus_next` solo sirve para colocar el foco | `finanzas-ui` (pruebas) | Mover el foco por código ocultó desde EN-001 que Tab no funcionaba | ST-001 |
| El 422 dice en `field` (dato opcional de Problem Details) qué campo de la petición corregir; los demás errores no lo llevan | `finanzas-contract/src/lib.rs`, `finanzas-api/src/problem.rs` | El cliente no interpreta el texto del mensaje | ST-001 |
| Las medidas del escritorio son constantes de `akashic-ui`; una prueba compara con el JSON aprobado las que tienen token | `akashic-ui/src/metrics.rs` | Un solo lugar para cada medida | ST-001 |
| Un solo corte de ancho, `NARROW_WINDOW` (760 px): el Shell lo lee al dibujar y cambia el contenedor del menú, no sus controles | `finanzas-ui/src/shell.rs` | El foco y el orden de Tab se conservan al cruzarlo | ST-001 |
| El driver abre las vistas en una ventana sin pantalla (`HeadlessWindow`, sobre `HeadlessAppContext`) con las fuentes del sistema y dibujo real, a escala 1. Sin dibujo, la ventana abre igual y solo falla `shot`, con su causa | `finanzas-ui-driver/src/window.rs` | `VisualTestContext` no admite un dibujo, y el verificador necesita ver la ventana | CH-020 |
| Las pruebas de una captura comparan zonas lisas con los tokens, y dos capturas de la misma pantalla entre sí; nunca con imágenes guardadas | `tests/acceptance/CH-020.spec.ts`, `support/png.ts` | Las fuentes cambian de una máquina a otra | CH-020 |
| Unicidad por restricción con nombre y columna normalizada (`accounts_alias` sobre `alias_key`, `accounts_identity`), y el error decidido por `constraint()`; `alias_key` se calcula en un solo lugar, al escribir | `migrations/20261224180249_create_accounts.sql`, `finanzas-store/src/accounts.rs` | Altas simultáneas sin consulta previa, y saber cuál de dos reglas chocó | US-003 |
| Un 409 lleva `field` si el conflicto puede venir de más de un campo (amplía la regla de ST-001) | `finanzas-api/src/accounts.rs` | El cliente enfoca sin interpretar el mensaje | US-003 |
| Todo campo de texto libre que pueda recibir un número de cuenta o tarjeta lo rechaza sin repetirlo ni registrarlo; el tipo de la petición no deriva `Debug` | `finanzas-api/src/accounts.rs`, `finanzas-contract/src/accounts.rs` | Un número completo no debe quedar guardado ni en un registro (D-17) | US-003 |
| Lista para elegir: `Selector` sobre `gpui_kit::base::Select`, con el foco siempre en el campo. **Sin `content_focus_handle`**: al confirmar, deja el teclado en una lista ya cerrada | `akashic-ui/src/selector.rs` | La usarán también el alta de movimientos, las categorías y la moneda | US-003 |
| El driver elige de una lista con `select <id> "<texto>"`, por los roles accesibles y no por ids internos | `finanzas-ui-driver/src/runner/controls.rs` | Dos listas o dos opciones homónimas se distinguen por el texto que muestran | US-003 |
| Lo que muestra una tabla lo decide una función pura (`rows`), con «—» para un dato ausente; la vista solo dibuja | `finanzas-ui/src/cuentas/state.rs`, `cuentas/table.rs` | Las vistas no tienen lógica | US-003 |
| Un solo formulario abierto a la vez (`enum Form`); los formularios comparten campo, columna, pie y envío (`form.rs`, `Submission::finish`) | `finanzas-ui/src/cuentas/` | Dos formularios con el mismo comportamiento de teclado y de error | US-003 |
| Una pantalla con varios formularios se parte por formulario: `view.rs` conserva el estado, el envío y el listado, y cada formulario tiene en `view/<formulario>.rs` cómo se abre, qué hace al guardar y sus pruebas, que van dentro del mismo archivo, tras `#[cfg(test)]` (`BUG-006.verify` y `BUG-007.verify` solo omiten eso) | `finanzas-ui/src/cuentas/view.rs`, `cuentas/view/` | Dos tareas de una misma pantalla se programan a la vez casi sin tocar los mismos archivos | CH-024 |
| Las pruebas del driver van por tema en `runner/tests/`, siempre bajo `runner::tests` (`BUG-009.verify` las busca por ese nombre y las repite sin dibujante). Una que captura la ventana lleva `captura` en el nombre, y así no se repite | `finanzas-ui-driver/src/runner/` | Lo mismo, y ninguna prueba sale en silencio de esa comprobación | CH-024, CH-023 |
| Un solo contenedor vertical (`scroll_area`), montado por el Shell, dueño del `ScrollHandle`. Una pantalla crece con su contenido (`min_h_full`, nunca `size_full`) y vuelve al comienzo al cambiar lo que muestra. Las barras comparten estilo y se ven solo si algo no cabe | `akashic-ui/src/scroll.rs`, `finanzas-ui/src/shell.rs` | Lo que no cabe se alcanza en toda pantalla nueva sin código propio | BUG-011 |
| Todo control con foco propio usa `reveal_on_focus`: pide verse al **recibir** el foco, nunca mientras lo tiene ni bajo el puntero de un clic. El contenedor lo atiende con `take_autoscroll` y mueve lo mínimo | `akashic-ui/src/scroll.rs`, `cuentas/form.rs`, `selector.rs` | Tab lleva a la vista sin impedir alejarse con la rueda ni perder un clic | BUG-011 |
| Todo contenedor que se desplaza declara `restrict_scroll_to_axis()`: sin eso, GPUI convierte un gesto en el otro eje | `akashic-ui/src/scroll.rs`, `cuentas/table.rs` | La tabla y la pantalla no se mueven a la vez | BUG-011 |
| Diálogo modal: `Dialog` sobre el de `gpui-base`. La pantalla decide si está abierto (lo dibuja o no) y qué hacer en `on_close`, que atiende la X y Escape; llama a `reset` al cambiar el contenido. Deja pasar Enter (la base se lo queda y los botones no responderían) y atiende las teclas de página para que no muevan lo de atrás | `akashic-ui/src/dialog.rs` | Lo usarán también editar y eliminar (US-004, US-005), aclarar y descartar pendientes | CH-022 |
| Lo que se despliega sobre un diálogo lleva `with_priority` mayor que la suya (10): si no, se dibuja debajo aunque reciba el clic. La lista de `Selector` usa 20 | `akashic-ui/src/selector.rs` | Una prueba que solo pulsa no lo nota: se comprueba el orden de pintado | CH-022 |
| Cerrar un formulario pasa por un solo camino (`ask_to_close`), con el estado `asking` en la vista y una función pura que dice si está intacto; la pregunta ocupa el mismo diálogo | `cuentas/view/discard.rs`, `cuentas/state.rs` | Ninguna forma de cerrar pierde datos sin preguntar | CH-022 |
| Un icono se incrusta con `svg().data(include_bytes!(…))`, desde `akashic-ui/assets/`, con `Licencias.txt` | `akashic-ui/src/dialog.rs` | El driver y la aplicación no necesitan un `AssetSource` | CH-022 |
| Teclas de página por `on_key_down` en el Shell, más `observe_keystrokes` para cuando no hay nada enfocado (GPUI despacha entonces por encima del Shell) | `finanzas-ui/src/shell.rs` | Funcionan siempre, y un campo de texto conserva las suyas | BUG-011 |

## Decidido no usar
| Patrón o abstracción | Razón | Señal que haría reconsiderarlo | Desde |
|---|---|---|---|
| Trait sobre `Database` o repositorio genérico | Una sola base y una sola implementación | Un segundo almacén de datos real | EN-001 |
| Trait de cliente HTTP en el cliente de escritorio | Se prueba contra un servidor HTTP local real | Un segundo origen de datos para la misma pantalla | EN-001 |
| Trait de "backend de UI" en el driver | Una sola plataforma (la de prueba de GPUI) | Necesitar el driver sobre la accesibilidad de la plataforma (alternativa del ADR-001) | EN-001 |
| Reintento automático en el cliente | D-02 de EN-001 (botón Reintentar) | El dueño lo pide | EN-001 |
| Registro de módulos en el shell de escritorio | Hay una sola pantalla | La segunda pantalla o CH-001 | EN-001 |
| `route_layer` para la autenticación | Deja sin proteger el fallback (404 sin token revela rutas) | — | US-001 |
| Tabla o lista de consumidores con permisos | Un solo consumidor (`escritorio`) en REL-001 | EN-002 (el asistente) | US-001 |
| Que el escritorio lea su token de variables de entorno o de archivos | D-02 de US-001: solo el llavero del sistema; sin llavero, el cliente lo dice | El dueño lo pide | US-001 |
| `keyring::set_default_credential_builder` en pruebas | Estado global entre pruebas en paralelo | — | US-001 |
| `HEALTHCHECK` en la imagen | La imagen final no trae curl; el orquestador consulta `/api/ready` | Un orquestador que solo lea el estado de Docker | EN-001 |
| Lista o constantes compartidas con los ids de los controles | Alguien tendría que ampliarla con cada control; la pantalla ya los registra | — | ST-001 |
| Manejador propio de Tab en el Shell | `Root` de la biblioteca ya lo resuelve, también sin nada enfocado | — | ST-001 |
| Preparar el dibujo del driver solo si hay un `shot` | Con `--interactive` no se sabe antes, y cuesta décimas de segundo por arranque | La suite de aceptación se acerca a su presupuesto | CH-020 |
| Enum en el contrato para tipo y moneda de una cuenta | Un valor vacío o desconocido sería un 400 sin `field`, y el formulario necesita saber qué campo corregir | Un consumidor de la API que no sea el formulario | US-003 |
| Validar o limitar lo que se escribe en el cliente | La API es la única autoridad; dos validaciones se separan con el tiempo | El dueño pide aviso mientras escribe | US-003 |
| Formulario genérico por configuración | Dos formularios con campos distintos; lo común ya son funciones | Un tercero con la misma forma | US-003 |
| `AlertDialog`, `DialogHandle` o un diálogo encima de otro para confirmar | La pregunta es otro contenido del mismo diálogo, y la pantalla ya sabe si está abierto | Una confirmación que deba verse sobre el formulario | CH-022 |
| `Scrollable` de `gpui-component`, o una entidad propia para el contenedor | La barra de `gpui-base` alcanza, y el único estado es el `ScrollHandle` | Un segundo contenedor vertical con estado propio | BUG-011 |

## Cómo se aplica el nivel 1 en este proyecto
- **Configuración:** solo por variables de entorno, leídas con una función pura de búsqueda (`Config::from_lookup`, `api_url_from`), sin `std::env` dentro de la lógica.
- **Datos:** el único acceso a la base es `finanzas-store`; las migraciones corren al estar listo el servicio, nunca en la imagen.
- **E/S en el cliente:** la llamada HTTP (`fetch_health`) se lanza en el ejecutor de fondo de GPUI; su resultado entra por una función pura.
- **Versión:** la pone el binario (`env!("CARGO_PKG_VERSION")`) en el estado; la API no la conoce.
- **Errores que envuelven otro error:** su `Display` incluye la causa (`#[error("…: {0}")]`); la causa va al registro (`%error`), nunca al cuerpo HTTP, que sigue siendo el Problem Details estático (BUG-001).
- **Secretos:** el token se compara en tiempo constante (`subtle::ConstantTimeEq`), byte a byte y sin normalizar; nunca aparece en el registro ni en el `Display` de un error; el registro del rechazo lleva solo la ruta (US-001).
- **Dependencias de una tarea:** las dev-dependencias que ya están en `[workspace.dependencies]` y que la nota pide para sus pruebas (`proptest`, `tracing-subscriber`) cuentan como autorizadas; toda dependencia directa nueva en un `Cargo.toml` se lista en la nota, aunque ya esté en `Cargo.lock` como transitiva (US-001, D-08 y D-09).
- **Pruebas con base real:** un Postgres compartido en `127.0.0.1:55432` (contenedor `akashic-finanzas-acceptance-pg`) y una base de nombre único por prueba; nadie lo detiene al terminar. La demo y la prueba manual usan el mismo Postgres: `ci/manual-server.mjs` (`AES_API_CMD`) crea una base `manual_<momento>_<pid>` por arranque y la borra al detenerse (CH-008).

## Reglas de nivel 1 que cubre la CI
| Regla | Herramienta y configuración |
|---|---|
| El cliente solo depende de `finanzas-contract` entre las crates del servidor | `ci/client-deps.sh` en `stack_validate` |
| Formato y ancho 100 (código y comentarios) | `cargo fmt`, `ci/aes-comment-width.sh 100`, prettier (`tests/acceptance/.prettierrc`) |
| Sin advertencias | `cargo clippy -D warnings`, en la CI y en cada commit (`stack_quick`, CH-018) |
| Finales de línea LF en todas las máquinas | `.gitattributes` (CH-006) |
| Alertas de dependencias solo de lo que se compila | `cargo_audit` en `ci/stack.sh` (D-11) |
| Toda imagen que baja la CI tiene su copia propia en `ghcr.io` | `ci/ci-images.txt` y `ci/ci-images.sh`; lo comprueba `CH-019-AC-04.verify` (CH-019) |
| Ninguna vista escribe medidas en píxeles a mano | `specs/ST-001/BUG-006.verify` (ST-001) |
| Todo foco propio es parada de Tab, y el formulario no compara el texto de un error | `specs/ST-001/BUG-007.verify` (ST-001) |
