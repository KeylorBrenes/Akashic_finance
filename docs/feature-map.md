# Mapa de funcionalidades — Akashic Finanzas

Lo que el usuario puede hacer en el producto, **con sus palabras** (AES 03 §6). Es el vocabulario común de los agentes y el humano: una historia, una prueba manual o un defecto dice "la bandeja de pendientes" o "el detalle de un movimiento", y este mapa dice dónde vive y qué lo protege. El orquestador lo crea en la incepción y lo actualiza en cada cierre, desde los criterios del ítem.

| Funcionalidad (palabras del usuario) | Dónde (pantalla, ruta, comando) | Entregada por | Regresión (etiquetas o comprobaciones) | Notas |
|---|---|---|---|---|
| Abrir el cliente y ver que el servicio responde | Cliente de escritorio, pantalla `inicio` (tarjeta de estado) | EN-001 | `@EN-001-AC-05`, `@EN-001-AC-06` | Botón "Reintentar"; sin reintento automático |
| Saber si el servicio está vivo y listo | `GET /api/health`, `GET /api/ready` | EN-001 | `@EN-001-AC-01`, `@EN-001-AC-02`, `@EN-001-AC-03` | Sin base: vivo, no listo; se recupera solo |
| Saber en el registro por qué el servicio no llega a la base | Registro de `finanzas-server` ("Base de datos no disponible", campo `error`) | BUG-001 | `@BUG-001` | Nunca la contraseña; el 503 no cambia |
| Consultar el contrato de la API | `GET /api/openapi.json` | EN-001 | `@EN-001-AC-04` | OpenAPI 3.1 |
| Levantar el servicio con su base en Docker | `docker compose up -d --build --wait` | EN-001, BUG-003, BUG-004 | workflow `aes-image` (AC-07), `specs/BUG-003/BUG-003.verify`, `specs/BUG-004/BUG-004-AC-01.verify`, `specs/BUG-004/BUG-004-AC-02.verify` | Imagen sin root: usuario y grupo 10001; versión en etiqueta, obligatoria (sin `--build-arg VERSION` no construye); CI la toma de `[workspace.package]` |
| Que solo mi cliente pueda usar la API | Toda ruta salvo `GET /api/health` y `GET /api/ready` (cabecera `Authorization: Bearer`); `FINANZAS_DESKTOP_TOKEN` del servicio | US-001 | `@US-001-AC-01`, `@US-001-AC-02`, `@US-001-AC-03`, `@US-001-AC-05`; vivo y listo sin token: `@EN-001-AC-01`, `@EN-001-AC-02` | Sin token o con uno equivocado, el mismo 401; el registro anota la ruta, nunca el token; el servicio no arranca sin token o con menos de 32 caracteres |
| Saber de quién es un token | `GET /api/session` → `{"consumer":"escritorio"}` | US-001 | `@US-001-AC-03` | Un solo consumidor en REL-001 (el asistente llega con EN-002) |
| Ver si a mi cliente le falta el token o la API lo rechaza | Cliente de escritorio, pantalla `inicio` (tarjeta de estado): "Falta el token…", "La API rechazó el token…", "No pude leer el llavero del sistema" | US-001 | `@US-001-AC-07`, `@US-001-AC-08`; conectado con token: `@EN-001-AC-05` | Botón "Reintentar" en todo error; el cliente lee el token de nuevo en cada comprobación |
| Guardar el token del cliente en el llavero | `akashic-desktop guardar-token` (sin eco; Administrador de credenciales en Windows, servicio de secretos en Linux) | US-001 | pruebas técnicas de `akashic-desktop` (llavero simulado); prueba manual del verificador en Windows | Nunca un archivo plano; reemplaza al anterior; entrada vacía no guarda |
| Registrar una entidad con sus remitentes | Cliente de escritorio, «Cuentas y entidades» → «Agregar entidad» en un diálogo (Nombre, Remitentes, Guardar, Cancelar, X); `POST /api/entities` | US-002, ST-001, CH-022 | `@US-002-AC-01`, `@US-002-AC-02`, `@US-002-AC-03`, `@US-002-AC-04`, `@US-002-AC-05`, `@BUG-007` | Un remitente por línea; las líneas vacías se ignoran. Una dirección pertenece a una sola entidad: se compara recortada y sin distinguir mayúsculas. Ante un error se conserva lo escrito y el foco va al campo que la API señala en `field`. Sin registro parcial (503) |
| Ver mis entidades y sus remitentes | Cliente de escritorio, «Cuentas y entidades» (columnas Entidad y Remitentes de la tabla de cuentas); `GET /api/entities` | US-002, US-003 | `@US-002-AC-01`, `@US-002-AC-05` | Estados de carga, vacío y error con «Reintentar». Sin reintento automático |
| Moverme entre Inicio y Cuentas | Cliente de escritorio, menú («Inicio», «Cuentas»): barra lateral, o franja arriba con la ventana a 760 px o menos | US-002, ST-001 | `@BUG-006`, `@BUG-010`; pruebas GPUI de `finanzas-ui/src/shell.rs`; regresión de Inicio: `@EN-001-AC-05`, `@US-001-AC-07` | Solo vive la pantalla visible: volver a una pantalla la recarga, desde su comienzo |
| Ver lo que no cabe en la ventana | Todo el cliente de escritorio: rueda, barra visible, Re Pág, Av Pág, Inicio y Fin; en la tabla de cuentas angosta, también las flechas izquierda y derecha | BUG-011 | `@BUG-011-AC-01`, `@BUG-011-AC-02`, `@BUG-011-AC-03`; la rueda, en las pruebas GPUI de `shell.rs` y `cuentas/table.rs` | El menú queda fijo. La barra se ve solo mientras algo no cabe. Dentro de un campo de texto, esas teclas son del campo |
| Usar el escritorio con el teclado | Todo el cliente de escritorio: Tab y Mayús+Tab recorren los controles y los llevan a la vista; Enter y Espacio los activan | ST-001, BUG-011 | `@BUG-010`, `@BUG-011-AC-02`, `specs/ST-001/BUG-007.verify`; pruebas GPUI de `shell.rs` y `cuentas/view/` | En «Remitentes», Enter agrega una línea y Tab pasa a «Guardar» |
| Registrar una cuenta | Cliente de escritorio, «Cuentas y entidades» → «Agregar cuenta», en un diálogo (Entidad, Alias, Tipo, Moneda, Últimos 4, Buzón); `POST /api/accounts` | US-003, CH-022 | `@US-003-AC-01`, `@US-003-AC-02`, `@US-003-AC-03`, `@US-003-AC-04`, `@US-003-AC-05` | «Agregar cuenta» aparece con al menos una entidad. Solo últimos 4 dígitos, que únicamente faltan en una billetera digital; el alias no admite 9 o más cifras sin una letra en medio. Repetida: mismo alias (sin distinguir mayúsculas) o mismo tipo, moneda y últimos 4 en la entidad. Ante un error se conserva lo escrito y elegido, y el foco va al campo |
| Cerrar un alta sin perder lo escrito por error | Los diálogos «Nueva cuenta» y «Nueva entidad»: X, «Cancelar» o Escape | CH-022 | `@CH-022-AC-01`, `@CH-022-AC-02`, `@CH-022-AC-03`, `@CH-022-AC-04`, `@CH-022-AC-05`; pruebas GPUI de `cuentas/view/discard.rs` | Intacto se cierra de una vez; con algo escrito o elegido, aunque sea un espacio, pregunta antes de descartar. Con una lista desplegada, el primer Escape cierra solo la lista. No se cierra con un clic fuera ni mientras guarda. La tabla de atrás no se mueve, salvo al guardar |
| Ver mis cuentas | Cliente de escritorio, «Cuentas y entidades» (tabla de siete columnas); `GET /api/accounts` | US-003, BUG-011 | `@US-003-AC-01`, `@US-003-AC-05`, `@BUG-011-AC-03` | Una fila por cuenta; una entidad sin cuentas conserva la suya con «—». Si no cabe a lo ancho, la tabla tiene su barra al pie de la parte visible, recibe Tab y se mueve con las flechas |
| Editar una entidad o una cuenta | | US-004 | | |
| Eliminar una entidad o una cuenta | | US-005 | | |
| Registrar un gasto o ingreso manual | | US-006 | | |
| Elegir la categoría de un movimiento | | US-007 | | |
| Etiquetar un movimiento | | US-008 | | |
| Registrar un movimiento en dólares | | US-009 | | Tipo de cambio BCCR editable |
| Ver la quincena actual (Inicio) | | US-010 | | Cortes 1–15 y 16–fin |
| Ver una quincena anterior | | US-011 | | |
| Que los correos del banco entren sin perder ninguno | | US-012 | | Prueba pago + IVA en el mismo segundo |
| Que un cobro de Wink llegue como pendiente | | US-013 | | |
| Que un cobro del BCR llegue como pendiente | | US-014 | | |
| Enterarme de un correo no reconocido o fallido | | US-015 | | |
| Conteo de control de correos por entidad | | US-016 | | |
| Ver la bandeja de pendientes | | US-017 | | |
| Aclarar un pendiente | | US-018 | | |
| Descartar un pendiente | | US-019 | | |
| Editar un movimiento | | US-020 | | |
| Ver el historial de un movimiento | | US-021 | | |
| Anular un movimiento | | US-022 | | |
| Ligar y desligar movimientos | | US-023 | | |
| Dividir un movimiento en categorías | | US-024 | | |
| Traer mis datos de la versión anterior | | US-025 | | |

## Reglas
- Una fila por cosa que el usuario puede hacer, no por componente ni por endpoint.
- Una funcionalidad que un ítem cambia conserva su fila: se actualiza "Dónde", se agrega el ítem a "Entregada por" y se conserva su regresión.
- Una funcionalidad eliminada sale del mapa en el mismo cierre que la elimina.
- QA y el verificador parten de aquí para saber qué toca un ítem y qué podría romper.
