# Backlog — Akashic Finanzas

Fuente única del backlog (AES 02 §11). Las vistas (tablero HTML) se generan desde aquí, en un solo sentido. Los cambios pasan por pull request.

**Visión:** que el dueño sepa en qué se le va el dinero y gaste con conciencia sin que registrar sea un segundo trabajo: los correos de sus bancos se convierten solos en pendientes que aclara en segundos, y las cifras las calcula el código, nunca la IA.
**Stack:** Rust 1.100.1 (workspace de Cargo) · API Axum + Tokio + SQLx + utoipa · PostgreSQL · worker IMAP (Proton Bridge) · cliente de escritorio GPUI + gpui-kit · Docker (ADR-001, aceptado).

## Releases
| Release | Objetivo (lo que el usuario ya puede hacer) | Estado |
|---|---|---|
| REL-001 | Tener sus cuentas, sus movimientos manuales y los correos de Wink y BCR convertidos en pendientes, aclararlos y corregir cualquier movimiento desde el cliente de escritorio, con su historial migrado y la quincena actual a la vista | In progress |
| REL-002 | Que el asistente (por MCP) registre y aclare por él, que las correcciones se vuelvan reglas, y guardar comprobantes con aviso de garantía | Planned |
| REL-003 | Gastar con conciencia: gasto sostenible, recurrentes, gastos hormiga, resumen semanal, conciliación con estados de cuenta y consultas | Planned |

Solo el release en curso es compromiso; los siguientes son una previsión (AES 02 §12).

## Items
| ID | Tipo | Épica | Título | Requiere | Puntos | Prioridad | Release | Severidad | Estado |
|---|---|---|---|---|---|---|---|---|---|
| EN-001 | Enabler | — | Para que las historias se puedan probar de punta a punta, necesitamos el servicio (API + worker) en su imagen Docker con su Postgres y migraciones, el cliente de escritorio abriendo una ventana que consulta la salud de la API, y la CI en verde con una prueba de aceptación de API y una de interfaz | — | 5 | P0 | REL-001 | — | Accepted |
| SP-001 | Spike | Leer correos bancarios | Para diseñar el worker, necesitamos comprobar desde Rust la conexión a Proton Bridge por IMAP: listar por UID con UIDVALIDITY, leer dos correos que llegan en el mismo segundo y ver cómo Bridge presenta las conversaciones | EN-001 | 2 | P0 | REL-001 | — | Draft |
| US-001 | Story | Configurar entidades y cuentas | Como dueño, quiero que la API solo responda a mi cliente con su token, para que nadie más en la red lea mis finanzas | EN-001 | 3 | P0 | REL-001 | — | Draft |
| US-002 | Story | Configurar entidades y cuentas | Como dueño, quiero registrar una entidad con sus direcciones remitentes, para que el sistema sepa de quién son sus correos | US-001 | 3 | P1 | REL-001 | — | Draft |
| US-003 | Story | Configurar entidades y cuentas | Como dueño, quiero registrar una cuenta de una entidad (alias, tipo, moneda, últimos 4 dígitos, buzón receptor), para que cada movimiento quede en la cuenta correcta | US-002 | 3 | P1 | REL-001 | — | Draft |
| US-004 | Story | Configurar entidades y cuentas | Como dueño, quiero editar una entidad o una cuenta, para corregirla cuando cambian sus datos | US-003 | 2 | P2 | REL-001 | — | Draft |
| US-005 | Story | Configurar entidades y cuentas | Como dueño, quiero eliminar una cuenta o entidad que ya no uso, para que no aparezca al registrar | US-003 | 2 | P2 | REL-001 | — | Draft |
| US-006 | Story | Registrar movimientos | Como dueño, quiero registrar un gasto o ingreso manual en colones con comercio y notas, para anotar el efectivo y los SINPE | US-003 | 3 | P1 | REL-001 | — | Draft |
| US-007 | Story | Registrar movimientos | Como dueño, quiero elegir la categoría de un movimiento en un árbol de categorías, para saber en qué tipo de cosas gasto | US-006 | 3 | P1 | REL-001 | — | Draft |
| US-008 | Story | Registrar movimientos | Como dueño, quiero ponerle etiquetas a un movimiento, para agrupar gastos que cruzan categorías | US-006 | 2 | P3 | REL-001 | — | Draft |
| US-009 | Story | Registrar movimientos | Como dueño, quiero registrar un movimiento en dólares con el tipo de cambio del BCCR del día, editable, para ver su equivalente en colones | US-006 | 5 | P1 | REL-001 | — | Draft |
| US-010 | Story | Ver la quincena | Como dueño, quiero ver al abrir el cliente lo gastado en la quincena actual y sus movimientos, para saber cómo voy | US-007 | 3 | P1 | REL-001 | — | Draft |
| US-011 | Story | Ver la quincena | Como dueño, quiero cambiar a una quincena anterior, para comparar cómo me fue | US-010 | 2 | P3 | REL-001 | — | Draft |
| US-012 | Story | Leer correos bancarios | Como dueño, quiero que cada correo nuevo de mi buzón se guarde tal como llegó, sin saltarse ninguno aunque lleguen juntos, para que ningún cobro se pierda | SP-001, US-003 | 5 | P0 | REL-001 | — | Draft |
| US-013 | Story | Leer correos bancarios | Como dueño, quiero que un correo de cobro de Wink se convierta en un pendiente con comercio, monto, moneda, fecha y cuenta, para no tener que escribirlo | US-012 | 5 | P0 | REL-001 | — | Draft |
| US-014 | Story | Leer correos bancarios | Como dueño, quiero que un correo de cobro del BCR se convierta en un pendiente, para cubrir mi segunda entidad | US-013 | 3 | P1 | REL-001 | — | Draft |
| US-015 | Story | Leer correos bancarios | Como dueño, quiero enterarme cuando un correo de un banco no se reconoce o falla, para que nada se pierda en silencio | US-013 | 3 | P1 | REL-001 | — | Draft |
| US-016 | Story | Leer correos bancarios | Como dueño, quiero que se compare cuántos correos llegaron de cada entidad contra cuántos pendientes se crearon, para detectar cobros perdidos | US-015 | 3 | P2 | REL-001 | — | Draft |
| US-017 | Story | Aclarar pendientes | Como dueño, quiero ver la bandeja de pendientes abiertos con su pregunta sugerida, para saber qué cobros me falta aclarar | US-013 | 3 | P0 | REL-001 | — | Draft |
| US-018 | Story | Aclarar pendientes | Como dueño, quiero aclarar un pendiente completando lo que falta, para que se convierta en movimiento en un solo paso | US-017, US-007 | 3 | P0 | REL-001 | — | Draft |
| US-019 | Story | Aclarar pendientes | Como dueño, quiero descartar un pendiente con confirmación, para quitar lo que no es un movimiento sin perder su rastro | US-017 | 2 | P1 | REL-001 | — | Draft |
| US-020 | Story | Corregir y relacionar movimientos | Como dueño, quiero editar cualquier campo de un movimiento, para corregir lo que entró mal | US-006 | 3 | P1 | REL-001 | — | Draft |
| US-021 | Story | Corregir y relacionar movimientos | Como dueño, quiero ver el historial de cambios de un movimiento (qué, cuándo y quién), para confiar en las cifras | US-020 | 2 | P2 | REL-001 | — | Draft |
| US-022 | Story | Corregir y relacionar movimientos | Como dueño, quiero anular un movimiento sin borrarlo, para corregir un error y conservar el rastro | US-020 | 2 | P2 | REL-001 | — | Draft |
| US-023 | Story | Corregir y relacionar movimientos | Como dueño, quiero ligar y desligar movimientos relacionados (pago e IVA, compra y reembolso, transferencia entre mis cuentas), para que los totales no cuenten doble ni pierdan el IVA | US-020 | 3 | P1 | REL-001 | — | Draft |
| US-024 | Story | Corregir y relacionar movimientos | Como dueño, quiero dividir un movimiento en varias categorías, para reflejar una compra mixta | US-020, US-007 | 5 | P2 | REL-001 | — | Draft |
| SP-002 | Spike | Traer mi historial | Para planificar la migración, necesitamos conocer el esquema y la calidad de los datos de la versión anterior y mapearlos al esquema nuevo | US-007 | 2 | P1 | REL-001 | — | Draft |
| US-025 | Story | Traer mi historial | Como dueño, quiero que mis movimientos, cuentas y categorías de la versión anterior pasen al sistema nuevo, para empezar con mi historial completo | SP-002, US-024 | 5 | P1 | REL-001 | — | Draft |
| EN-002 | Enabler | Que el asistente me ayude | Para que el asistente opere Finanzas sin tocar cuentas, necesitamos el servidor MCP con tokens y permisos por consumidor | US-018 | 5 | P1 | REL-002 | — | Draft |
| US-026 | Story | Que el asistente me ayude | Como dueño, quiero que el asistente liste mis pendientes abiertos y los aclare por mí, para resolverlos conversando | EN-002 | 3 | P1 | REL-002 | — | Draft |
| US-027 | Story | Registrar movimientos | Como dueño, quiero registrar escribiendo en texto libre ("almuerzo 8500 soda", "SINPE 15 mil a Juan"), para anotar rápido | EN-002 | 5 | P1 | REL-002 | — | Draft |
| US-028 | Story | Leer correos bancarios | Como dueño, quiero que un correo que las reglas no reconocen se extraiga con el LLM, para no aclararlo a mano | EN-002 | 5 | P2 | REL-002 | — | Draft |
| US-029 | Story | Corregir y relacionar movimientos | Como dueño, quiero que un cargo de IVA cercano a otro cargo del mismo comercio se me proponga ligado, para confirmarlo con un clic | US-023 | 3 | P2 | REL-002 | — | Draft |
| US-030 | Story | Categorizar y aprender | Como dueño, quiero que mis correcciones de categoría se vuelvan una regla por comercio sin duplicados, para no corregir lo mismo dos veces | US-018 | 5 | P1 | REL-002 | — | Draft |
| US-031 | Story | Categorizar y aprender | Como dueño, quiero que el LLM proponga una categoría nueva y una validación decida si se crea, para que el árbol crezca sin desorden | US-030 | 3 | P3 | REL-002 | — | Draft |
| US-032 | Story | Guardar comprobantes | Como dueño, quiero adjuntar fotos, PDF o XML a un movimiento, para tener el comprobante a mano | US-020 | 5 | P1 | REL-002 | — | Draft |
| US-033 | Story | Guardar comprobantes | Como dueño, quiero registrar la fecha de vencimiento de la garantía de una compra y que se me avise antes, para reclamarla a tiempo | US-032 | 3 | P2 | REL-002 | — | Draft |
| US-034 | Story | Guardar comprobantes | Como dueño, quiero buscar los movimientos que tienen comprobante, para encontrarlo cuando lo necesite | US-032 | 2 | P3 | REL-002 | — | Draft |
| US-035 | Story | Personalizar el cliente | Como dueño, quiero elegir el tema (Rosa de té o Velada) y el fondo (Papel ilustrado, Papel o Liso), para trabajar a gusto de día y de noche | EN-001 | 3 | P3 | REL-002 | — | Draft |
| US-036 | Story | Personalizar el cliente | Como dueño, quiero ampliar el retrato de Aki y cambiar su expresión con flechas o clic, para disfrutar la ilustración | US-035 | 2 | P3 | REL-002 | — | Draft |
| EN-003 | Enabler | — | Para usar Finanzas desde el teléfono vía el asistente, necesitamos desplegar la imagen y su Postgres en el VPS, alcanzables solo por Tailscale, con respaldo de base y adjuntos | US-025 | 3 | P2 | REL-002 | — | Draft |
| US-037 | Story | Ver la quincena | Como dueño, quiero ver mi gasto sostenible de la quincena como rango junto al gasto real, para saber si voy bien | US-010 | 5 | P1 | REL-003 | — | Draft |
| US-038 | Story | Ver la quincena | Como dueño, quiero que se detecten mis pagos recurrentes y se me avise antes del cobro o del fin de una prueba gratis, para cancelar a tiempo | US-018 | 5 | P2 | REL-003 | — | Draft |
| US-039 | Story | Ver la quincena | Como dueño, quiero que se me señalen los gastos hormiga, para ver lo que se va sin notarlo | US-010 | 3 | P3 | REL-003 | — | Draft |
| US-040 | Story | Ver la quincena | Como dueño, quiero un resumen semanal que explique mis gastos sin regañar, para entender la semana de un vistazo | US-037 | 3 | P2 | REL-003 | — | Draft |
| US-041 | Story | Conciliar con el banco | Como dueño, quiero importar un estado de cuenta, para que sus movimientos entren como pendientes sin duplicar los que ya tengo | US-018 | 5 | P2 | REL-003 | — | Draft |
| US-042 | Story | Conciliar con el banco | Como dueño, quiero conciliar el saldo de una cuenta contra su estado de cuenta, para confirmar que no falta nada | US-041 | 3 | P2 | REL-003 | — | Draft |
| US-043 | Story | Que el asistente me ayude | Como dueño, quiero preguntar en lenguaje natural por mis gastos con respuestas calculadas por el código, para consultar sin armar filtros | EN-002 | 5 | P3 | REL-003 | — | Draft |
| US-044 | Story | Que el asistente me ayude | Como dueño, quiero conversar con el asistente desde el panel de chat del cliente, para no cambiar de aplicación | EN-002 | 5 | P3 | REL-003 | — | Draft |
| CH-001 | Chore | — | Para que Finanzas, Salud y Notas compartan una sola aplicación, necesitamos mover toda la interfaz (shell, sistema de diseño, pantallas de Finanzas y su driver de pruebas) a su propio repositorio, y que este quede solo con el servicio | — | 8 | P2 | — | — | Draft |
| CH-005 | Chore | — | Para que los roles en Codex puedan instalar dependencias (npm, cargo), necesitamos correr Codex con `AES_CODEX_SANDBOX=danger-full-access` (el sandbox `workspace-write` denegó la caché de npm a QA en EN-001) | — | 1 | P1 | — | — | Accepted |
| CH-006 | Chore | — | Para que el formato pase igual en Windows y en la CI, necesitamos que git saque todos los archivos de texto con LF (`.gitattributes`): con `core.autocrlf=true`, prettier rechazó la suite de aceptación en EN-001/TASK-001 | — | 1 | P0 | — | — | Accepted |
| CH-007 | Chore | — | Para que el diseño aprobado no se pierda entre sesiones ni en otra máquina, necesitamos que `CLAUDE.md` diga que `context/` es el diseño hecho y aprobado (pantallas, Aki), que no se sube a git y cómo llega a los roles | — | 1 | P1 | — | — | Accepted |
| CH-008 | Chore | — | Para que la demo y la prueba manual del verificador funcionen sin preparar nada a mano, necesitamos que cada arranque de los servidores cree su propia base y la alcance por `127.0.0.1` (hoy `{db}` se reemplaza por una ruta de archivo, la base no existe y la API responde 503; sqlx no llega a `localhost` en Windows). Unifica CH-016 | — | 1 | P2 | — | — | Draft |
| CH-009 | Chore | — | Para que la prueba manual de interfaz del verificador no pase en falso, necesitamos que `finanzas-ui-driver` salga con un código distinto de 0 si un paso falla (con `AES_UI_DRIVER`, `aes-probe.sh ui` le pasa el control con `exec` y devuelve su código: dio 0 con un paso en FAIL en EN-001) | — | 1 | P2 | — | — | Accepted |
| BUG-001 | Defect | — | Cuando la base falla, el registro del servicio solo dice "Falló la conexión o la consulta", sin la causa de SQLx: un error de contraseña o de host no se puede diagnosticar (EN-001/TASK-001, F-1) | — | 1 | P2 | REL-001 | Minor | Accepted |
| BUG-002 | Defect | — | Dos pruebas técnicas de `finanzas-ui` (`no_es_json` y `sin_version` en `inicio/state.rs`) son idénticas y no distinguen casos (EN-001/TASK-002, F-1) | — | 1 | P3 | REL-001 | Minor | Accepted |
| BUG-003 | Defect | — | El proceso de la imagen Docker corre con el usuario 10001 pero con el grupo de root (`gid=0`); `USER` no declara grupo (EN-001/TASK-003, F-1) | — | 1 | P2 | REL-001 | Minor | Accepted |
| BUG-004 | Defect | — | `ARG VERSION` del `Dockerfile` no tiene valor por defecto: un `docker build` sin `--build-arg` deja vacía la etiqueta de versión de la imagen (EN-001/TASK-003, F-2); también el workflow de la imagen la etiqueta `0.0.0` (D-02) | — | 1 | P3 | REL-001 | Minor | Accepted |
| CH-010 | Chore | — | Para seguir al día con el método, necesitamos actualizar AES a 2.18.2 con `aes-update.sh` | — | 1 | P2 | — | — | Accepted |
| CH-011 | Chore | — | Para seguir al día con el método, necesitamos actualizar AES a 2.19.0 con `aes-update.sh` | — | 1 | P2 | — | — | Accepted |
| CH-012 | Chore | — | Para seguir al día con el método, necesitamos actualizar AES a 2.19.1 con `aes-update.sh` | — | 1 | P2 | — | — | Accepted |
| CH-013 | Chore | — | Para que la CI no se caiga cuando Docker Hub rechaza una descarga anónima (`authentication required` en `listo_con_base`), necesitamos bajar las imágenes oficiales (`postgres`, `rust`, `debian`) desde su espejo público `public.ecr.aws/docker/library/` | — | 1 | P2 | — | — | Accepted |
| CH-014 | Chore | — | Para que ninguna descarga de Docker Hub vuelva a tumbar la CI, necesitamos que las pruebas de aceptación también bajen Postgres del espejo público de ECR y que la CI rechace cualquier imagen que venga de Docker Hub | — | 1 | P2 | — | — | Accepted |
| CH-015 | Chore | — | Configurar Claude Sonnet para programación y QA, y Codex Sol con esfuerzo bajo para verificación (T0) | — | 1 | P2 | — | — | Accepted |
| BUG-005 | Defect | — | El cliente de escritorio crea un `reqwest::blocking::Client` nuevo en cada llamada (`api/entities.rs`, `health.rs`, `session.rs`): cada consulta y cada reintento levantan su propio hilo y no reutilizan conexiones. `entities::create` conserva un `#[allow(dead_code)]` obsoleto (US-002, F-13) | — | 1 | P3 | REL-001 | Minor | Draft |
| BUG-006 | Defect | — | Medidas del escritorio escritas como literales en lugar de tokens de `akashic-ui`: barra lateral 216, columna 220 y tamaños de texto 24, 27 y 17. Además, por debajo de unos 500 px la barra lateral fija deja el contenido sin ancho; falta decidir el comportamiento por debajo del mínimo de 760 px de los tokens (US-002, F-7 y O-1) | — | 2 | P3 | REL-001 | Minor | Accepted |
| BUG-007 | Defect | — | Foco de teclado: «Reintentar» de Inicio no es parada de Tab (`inicio/view.rs`), y ante un 422 el formulario de entidades decide qué campo enfocar comparando el texto exacto del `detail` (US-002, F-15 preexistente y F-3) | — | 1 | P3 | REL-001 | Minor | Accepted |
| BUG-008 | Defect | — | El driver de interfaz repite en `CONTROLS` los ids de control que ya define `finanzas-ui`; un id nuevo que no se agregue ahí no se puede operar (US-002, R-6) | — | 1 | P3 | REL-001 | Minor | Accepted |
| BUG-009 | Defect | — | Las pruebas de `finanzas-ui-driver` fallan de forma intermitente con «se agotó la espera» y ponen en rojo PR que no tocan código (#79). El servidor falso de `runner.rs` cierra cada conexión sin avisar (`Connection: close`) y el cliente HTTP compartido de BUG-005 a veces reutiliza una ya cerrada. Bajo carga: 27 de 147 corridas en rojo; con la cabecera, 0 de 148 | — | 1 | P0 | REL-001 | High | Draft |
| CH-017 | Chore | — | Configurar Codex Terra con esfuerzo medio para QA, programación y mecánica (Sol en las tareas difíciles), y Claude Sonnet para verificación; poner al día el perfil (T0) | — | 1 | P2 | — | — | Accepted |
| CH-018 | Chore | — | Para que cada commit se sostenga por sí solo, necesitamos que la revisión por commit (`stack_quick` en `ci/stack.sh`) también corra Clippy: hoy solo mira formato y tipos, y en BUG-005 dos commits que no pasaban Clippy se dieron por buenos (FL-BUG-005-5) | — | 1 | P3 | — | — | Draft |
| CH-019 | Chore | — | Para que la CI no se caiga cuando un registro rechaza una descarga anónima, necesitamos que baje todas sus imágenes (`postgres`, `rust`, `debian` y BuildKit) con sesión iniciada, desde copias propias en `ghcr.io` que un trabajo programado mantiene al día; si no se pueden actualizar, sigue sirviendo la copia anterior. En #78, `public.ecr.aws` respondió `Data limit exceeded` y tumbó `listo_con_base` y `registra_y_lista_entidades` | — | 2 | P1 | — | — | Draft |
| ST-001 | Stabilization | — | Lote de estabilización después de US-002: corregir juntos BUG-006 (medidas y ventanas estrechas), BUG-007 (foco de teclado), BUG-008 (ids repetidos en el driver de interfaz) y BUG-010 (la tecla Tab) | — | 3 | P3 | REL-001 | — | Draft |
| BUG-010 | Defect | — | En el escritorio, la tecla Tab no mueve el foco en ninguna pantalla: el cliente no monta la raíz de ventana (`Root`) de la biblioteca, que es la que asocia Tab y Mayús+Tab. Las pruebas no lo ven porque mueven el foco por código (EN-001 y US-002; verificación de ST-001/TASK-002, F-1) | — | 2 | P2 | REL-001 | Medium | Accepted |
| BUG-011 | Defect | — | Las pantallas del escritorio no se desplazan: lo que pasa del borde inferior de la ventana no se puede ver. En una ventana estrecha puede ocurrir con una sola entidad de textos largos; a tamaño normal, desde 4 o 5 entidades de dos remitentes. Desde US-003 también: a 360 px, un error de dos líneas en «Nueva cuenta» deja «Guardar» y «Cancelar» bajo el borde; dos remitentes largos dejan fuera la quinta cuenta a 1280 × 800; y la tabla de cuentas, en ventanas angostas, solo se desplaza con rueda o panel táctil, sin barra visible ni teclado (US-002 y US-003; medido en ST-001/TASK-003, US-003/TASK-002 y TASK-003) | — | 3 | P2 | REL-001 | Medium | Draft |
| CH-020 | Chore | — | Para que el verificador pueda comparar la interfaz con las capturas aprobadas, necesitamos que el paso `shot` del driver guarde una imagen de la ventana: hoy solo vuelca texto, y eso bloqueó la verificación en US-002 y en ST-001 (FL-ST-001-8) | — | 3 | P2 | — | — | Draft |
| CH-021 | Chore | — | Configurar Claude Sonnet para todos los roles, incluidas las pruebas adversariales de AES 2.24.0, con el orquestador en Opus: no hay cuota semanal de ChatGPT (T0) | — | 1 | P1 | — | — | Accepted |
| CH-022 | Chore | — | Para seguir el diseño aprobado, necesitamos que «Nueva cuenta» y «Nueva entidad» se abran en un diálogo sobre la tabla, con el foco dentro, Escape para cerrar y confirmación antes de descartar (US-003, D-02) | BUG-011 | 3 | P3 | REL-001 | — | Draft |
| CH-023 | Chore | — | Para que la CI de una tarea vuelva a tardar menos de 5 minutos, necesitamos abaratar los comandos de verificación: tardaron hasta 109 s en US-003, sobre todo `BUG-009.verify` (78 a 98 s, sobre un aviso de 60) | — | 1 | P2 | — | — | Draft |
| CH-024 | Chore | — | Para programar a la vez tareas de una misma pantalla, necesitamos partir los archivos que casi todas tocan: `cuentas/view.rs` (con sus pruebas) y el `runner.rs` del driver (6 de los últimos 11 PR de tarea cada uno) (T0) | — | 2 | P3 | — | — | Accepted |
| BUG-012 | Defect | — | En Inicio, a 360 px de ancho, un mensaje largo («No pude conectar con la API en http://localhost:5080») ensancha la tarjeta y el texto se corta por los dos lados; a 600 px se ve bien (EN-001; verificación de BUG-011/TASK-001, F-5) | — | 1 | P3 | REL-001 | Minor | Draft |
| BUG-013 | Defect | — | Al enfocar un campo de texto, su borde pasa de 1 a 2 px y el campo crece: en un formulario que cabe justo (visto a 360 × 800 en «Nueva cuenta»), aparece una barra de desplazamiento casi completa. El foco no debe cambiar el alto de un campo; `Selector` ya lo compensa (US-002; verificación de BUG-011/TASK-001, F-6) | — | 1 | P3 | REL-001 | Minor | Draft |
| BUG-014 | Defect | — | Una lista desplegable que no cabe hacia abajo se sale de la ventana: a 300 px de alto, la tercera opción queda fuera y no se puede pulsar. La lista debe quedar siempre entera dentro de la ventana (US-003, `Selector`; verificación de CH-022/TASK-001, F-2) | — | 1 | P3 | REL-001 | Minor | Draft |
| BUG-015 | Defect | — | En el driver de pruebas, con un diálogo abierto, `fill "Nombre" …` (por etiqueta y no por id) responde `ok` y escribe en otro campo: elige el contenedor del diálogo y pulsa su centro. Debe fallar si el texto no corresponde a un campo. No afecta a la aplicación (CH-022; verificación de TASK-002, F-3) | — | 1 | P3 | REL-001 | Minor | Draft |
| CH-025 | Chore | — | Quitar `FORM_WIDTH` de `akashic-ui/src/metrics.rs`, sin uso desde CH-022: el ancho lo da el diálogo (T0) | — | 1 | P3 | — | — | Draft |
| CH-026 | Chore | — | Para que la CI de una tarea vuelva a tardar menos de 5 minutos, necesitamos abaratar la suite de aceptación: en CH-022 llegó a 111 s, más 46 s de la evidencia del ítem, y el job a 5 min 59 s. Empezar por las pruebas del formulario que no cabe (BUG-011 AC-02 y CH-022 AC-05), de unos 24 s cada una | — | 1 | P2 | — | — | Draft |

## Epics
| Épica | Qué hace el usuario |
|---|---|
| Configurar entidades y cuentas | Da de alta sus bancos, billeteras y cuentas (solo desde el cliente y la API, nunca desde el asistente) |
| Registrar movimientos | Anota gastos e ingresos a mano, en colones o dólares, con categoría, etiquetas y notas |
| Leer correos bancarios | Deja que el worker lea los correos de sus bancos y los convierta en pendientes, sin perder ninguno |
| Aclarar pendientes | Revisa lo que entró solo, lo completa o lo descarta |
| Corregir y relacionar movimientos | Edita, anula, divide y liga movimientos, con historial de cada cambio |
| Ver la quincena | Mira cuánto lleva gastado en el período y cómo va respecto a lo sostenible |
| Traer mi historial | Migra sus datos de la versión anterior |
| Categorizar y aprender | Las correcciones se vuelven reglas y el árbol de categorías crece con orden |
| Guardar comprobantes | Adjunta recibos y facturas a sus movimientos y vigila garantías |
| Que el asistente me ayude | Registra, aclara y pregunta conversando, por MCP |
| Personalizar el cliente | Elige tema, fondo y disfruta a Aki |
| Conciliar con el banco | Importa estados de cuenta y cuadra saldos |

## Notes
- EN-001: incluye el adaptador de stack, el fixture de aceptación (API y driver de interfaz) y la imagen Docker. Riesgo: GPUI/gpui-kit antes de 1.0 en la CI de Linux sin pantalla.
- SP-001: riesgo n.º 1 del brief (IMAP en Rust + Proton Bridge, bug de correos simultáneos). Su resultado fija el diseño de US-012.
- US-012: incluye la prueba obligatoria del brief §6 (dos correos del mismo banco en el mismo segundo → dos registros).
- US-013/US-014: el dueño tiene un corpus amplio de correos reales de Wink y BCR; se anonimizan antes de entrar al repo. BAC queda para después (casi no se usa).
- US-015: en REL-001 sin LLM: un correo no reconocido entra como pendiente "sin extraer" y se avisa.
- US-009: depende del servicio web del BCCR (formato y disponibilidad por verificar en su refinamiento).
- US-010: quincenas fijas 1–15 y 16–fin de mes, configurables. "De pago a pago" queda para después.
- US-025: T3 (toca datos). Va después de que el modelo de movimientos esté completo (US-024).
- US-037: el método de gasto sostenible está por definir (brief §14) y se decide en su refinamiento.
- EN-003: empieza con un ADR que compara `docker compose` y k3s (Kubernetes ligero) para el VPS; el dueño quiere aprender Kubernetes y eso cuenta como criterio. Requiere confirmar la memoria del VPS.
- CH-001 (decisión del dueño, 2026-12-25; reemplaza "cuando empiece Salud" y "cada servicio aporta su módulo"):
  - **Qué:** todas las pantallas, las de cada servicio incluidas, viven en el repositorio de la aplicación. Cada servicio queda solo con su backend: API, workers y base.
  - **Cuándo:** cuando las pantallas de Finanzas estén terminadas y aceptadas y el backend de Salud esté listo; antes de la primera pantalla de Salud. Hasta entonces la interfaz de Finanzas sigue en este repositorio y Salud avanza en el suyo sin interfaz.
  - **Alcance conocido:** se mudan `akashic-ui`, `akashic-desktop`, `finanzas-ui`, `finanzas-ui-driver` y las pruebas de aceptación de interfaz. No es solo mover carpetas: la ventana y la navegación están hoy en `finanzas-ui/src/shell.rs` y `akashic-desktop` depende de `finanzas-ui`; primero se separan aquí (`struct:`, sin cambio de comportamiento) y después se mudan.
  - **Por decidir en su refinamiento:** cómo recibe la aplicación el contrato de cada API (`finanzas-contract` por git con versión fija, o cliente generado del OpenAPI) y cómo prueba contra cada servicio (su imagen Docker publicada).
  - **Riesgo:** es un cambio grande que puede romper pantallas y CI. Los 8 puntos son provisionales: se parte antes de Ready (AES 02).
