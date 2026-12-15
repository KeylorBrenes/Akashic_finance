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

## Decidido no usar
| Patrón o abstracción | Razón | Señal que haría reconsiderarlo | Desde |
|---|---|---|---|
| Trait sobre `Database` o repositorio genérico | Una sola base y una sola implementación | Un segundo almacén de datos real | EN-001 |
| Trait de cliente HTTP en el cliente de escritorio | Se prueba contra un servidor HTTP local real | Un segundo origen de datos para la misma pantalla | EN-001 |
| Trait de "backend de UI" en el driver | Una sola plataforma (la de prueba de GPUI) | Necesitar el driver sobre la accesibilidad de la plataforma (alternativa del ADR-001) | EN-001 |
| Reintento automático en el cliente | D-02 de EN-001 (botón Reintentar) | El dueño lo pide | EN-001 |
| Registro de módulos en el shell de escritorio | Hay una sola pantalla | La segunda pantalla o CH-001 | EN-001 |
| `HEALTHCHECK` en la imagen | La imagen final no trae curl; el orquestador consulta `/api/ready` | Un orquestador que solo lea el estado de Docker | EN-001 |

## Cómo se aplica el nivel 1 en este proyecto
- **Configuración:** solo por variables de entorno, leídas con una función pura de búsqueda (`Config::from_lookup`, `api_url_from`), sin `std::env` dentro de la lógica.
- **Datos:** el único acceso a la base es `finanzas-store`; las migraciones corren al estar listo el servicio, nunca en la imagen.
- **E/S en el cliente:** la llamada HTTP (`fetch_health`) se lanza en el ejecutor de fondo de GPUI; su resultado entra por una función pura.
- **Versión:** la pone el binario (`env!("CARGO_PKG_VERSION")`) en el estado; la API no la conoce.
- **Errores que envuelven otro error:** su `Display` incluye la causa (`#[error("…: {0}")]`); la causa va al registro (`%error`), nunca al cuerpo HTTP, que sigue siendo el Problem Details estático (BUG-001).
- **Pruebas con base real:** un Postgres compartido en `127.0.0.1:55432` (contenedor `akashic-finanzas-acceptance-pg`) y una base de nombre único por prueba; nadie lo detiene al terminar.

## Reglas de nivel 1 que cubre la CI
| Regla | Herramienta y configuración |
|---|---|
| El cliente solo depende de `finanzas-contract` entre las crates del servidor | `ci/client-deps.sh` en `stack_validate` |
| Formato y ancho 100 (código y comentarios) | `cargo fmt`, `ci/aes-comment-width.sh 100`, prettier (`tests/acceptance/.prettierrc`) |
| Sin advertencias | `cargo clippy -D warnings` |
| Finales de línea LF en todas las máquinas | `.gitattributes` (CH-006) |
| Alertas de dependencias solo de lo que se compila | `cargo_audit` en `ci/stack.sh` (D-11) |
