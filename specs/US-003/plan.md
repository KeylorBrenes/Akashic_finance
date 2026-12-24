# Plan técnico — US-003

- **Historia:** [US-003](US-003.md)
- **Contorno estructural:** API, almacén, contrato, cliente y driver en `origin/dev` (`08dac84`).
- **ADR aplicables:** [ADR-001](../../docs/adr/ADR-001-stack.md).

## Contrato HTTP

Las dos operaciones usan `/api/accounts` y la autenticación del router existente. `/api/entities` no cambia.

**Cuenta devuelta** (siempre con las siete claves): `id` (cadena estable), `entity_id` (cadena), `alias` (cadena), `kind`, `currency`, `last4` (cadena o `null`) y `mailbox` (cadena o `null`).

**Alta:** `entity_id`, `alias`, `kind` y `currency` son cadenas obligatorias en el JSON; `last4` y `mailbox` son cadenas, `null` o ausentes. Una cadena vacía o de solo espacios en cualquier campo significa «sin dato».

| `kind` | Texto | | `currency` | Texto |
|---|---|---|---|---|
| `savings` | Ahorro | | `CRC` | CRC |
| `checking` | Corriente | | `USD` | USD |
| `credit_card` | Crédito | | | |
| `debit_card` | Débito | | | |
| `digital_wallet` | Billetera digital | | | |

Los códigos se comparan exactos, tras quitar los espacios de los extremos. El alias se guarda sin espacios de los extremos y conserva su escritura. Se compara con `str::to_lowercase` de Rust (Unicode); las tildes sí distinguen. El buzón se guarda con la misma normalización que un remitente. `last4` se guarda sin espacios de los extremos y conserva los ceros a la izquierda.

| Operación o condición | Respuesta |
|---|---|
| `GET /api/accounts` | 200 con un arreglo de cuentas, vacío si no hay |
| `POST /api/accounts` válido | 201 con la cuenta registrada |
| Dato faltante o inválido | 422 Problem Details, `type` terminado en `/invalid-account`, `detail` de D-10 y `field` con el campo. Con varios errores, el primero en este orden: `entity_id`, `alias`, `kind`, `currency`, `last4`, `mailbox` |
| `entity_id` que no corresponde a una entidad (o no es un id) | 422, `field: "entity_id"`, «Esa entidad ya no existe. Elegí otra.». Se comprueba al escribir, después de los demás campos |
| Alias repetido en la entidad | 409, `type` terminado en `/alias-conflict`, `field: "alias"` |
| Mismo tipo, moneda y últimos 4 en la entidad | 409, `type` terminado en `/account-conflict`, `field: "last4"` |
| Coinciden las dos cosas | 409 con cualquiera de los dos `type` |
| JSON ilegible o de forma incorrecta | 400 Problem Details, sin repetir el cuerpo |
| Escritura o consulta indisponible | 503 Problem Details genérico |
| Sin token o con uno incorrecto | 401 de US-001 |
| Barra final o método no admitido, con token | 404 y 405 del router |

`last4` acepta exactamente cuatro cifras ASCII (`0`–`9`). **Lo escrito en `last4` nunca se repite** en `detail` ni en el registro del servicio. Un alias con caracteres de control (NUL, tabulación, salto de línea) se rechaza con «El alias tiene caracteres que no se pueden guardar.» (422, `field: "alias"`). El largo del alias se mide en caracteres Unicode (`chars`). Un alias con 9 o más cifras (`char::is_numeric`) sin ninguna letra (`char::is_alphabetic`) entre ellas se rechaza: espacios, signos y cualquier otro carácter entre las cifras no cuentan ni reinician. Responde con «El alias no puede llevar un número de cuenta o tarjeta.» (422, `field: "alias"`), sin repetirlo ni registrarlo (D-17). Dentro del alias, el orden es: vacío, largo, caracteres de control, cifras.

## Contrato de escritorio y driver

- **Tabla:** columnas Entidad, Alias, Tipo, Moneda, Últimos 4, Buzón y Remitentes. Una fila por cuenta, agrupadas en el orden de las entidades y luego en el orden de alta. Una entidad sin cuentas tiene una fila con «—» en los cinco datos de cuenta. Un dato opcional ausente también muestra «—». Si la tabla no cabe a lo ancho, se desplaza ella, no la página (`docs/design/pantallas/04-cuentas.md`).
- **Botones:** sin entidades, solo «Agregar entidad» (principal). Con alguna, «Agregar cuenta» (principal) y «Agregar entidad» (secundario). Con el listado en error, ninguno, como en US-002.
- **Formulario «Nueva cuenta»** (D-02 y D-11): Entidad, Alias, la fila Tipo · Moneda · Últimos 4, y «Buzón (opcional)». Las listas muestran «Elegí» mientras no haya elección. En la de entidad, cada opción muestra el nombre y, debajo, sus remitentes (D-09). «Cancelar» vuelve al listado.
- **Error al cargar las cuentas:** «No pude cargar las cuentas. Intentá de nuevo.» y «Reintentar».
- **Controles** (ids): `agregar-cuenta`, `cuenta-entidad`, `cuenta-alias`, `cuenta-tipo`, `cuenta-moneda`, `cuenta-ultimos4`, `cuenta-buzon`, `guardar-cuenta`, `cancelar-cuenta`.
- **Driver:** `select <id de la lista> "<texto>"` abre la lista y elige la primera opción que muestre exactamente ese texto; falla si el control no está o si ninguna opción lo muestra. Por el nombre o por el texto de remitentes de la opción (varios se muestran unidos por «, »). `press` admite además `up` y `down`. Lo demás no cambia: `goto cuentas`, `click`, `fill`, `expect`, `absent`.
- **Referencias visuales** (ruta absoluta, no están en los worktrees): `/run/media/phaethon/ADATA/Proyectos/Akashic/Akashic_finance/context/akashic-design-system/pantallas/capturas/cuentas-rosa.png` y `cuenta-nueva-rosa.png`. D-02, D-06 y D-11 dicen en qué se aparta la historia.

## Corte vertical

1. Migración, almacén, contrato y API de cuentas.
2. Consulta de cuentas en el cliente, tabla de siete columnas y lista para elegir, con el paso `select` del driver.
3. Formulario y alta en el escritorio.

## Tareas

| ID | Resultado | Criterios | Depende de | Presupuesto de producción |
|---|---|---|---|---|
| [TASK-001](TASK-001.md) | Registrar y consultar cuentas por la API | AC-05 | ninguna | 300 |
| [TASK-002](TASK-002.md) | Ver las cuentas en «Cuentas y entidades», y la lista para elegir con su paso del driver | `none` (pruebas técnicas) | TASK-001 | 300 |
| [TASK-003](TASK-003.md) | Registrar una cuenta desde el escritorio | AC-01 a AC-04 | TASK-002 | 300 |

## Riesgo y comprobaciones independientes (05 §3.1)

- **Invariantes:**
  1. Una cuenta aceptada se recupera igual que como la devolvió el alta.
  2. Un alta rechazada (4xx o 5xx) deja el listado como estaba.
  3. En una entidad no hay dos cuentas con el mismo alias en minúsculas, ni dos con el mismo tipo, moneda y últimos 4 dígitos no vacíos.
  4. `last4` es nulo o son cuatro cifras ASCII; nulo solo en `digital_wallet`.
  5. Ningún alias guardado tiene 9 o más cifras sin una letra entre ellas (D-17).
- **Dominio generado:** secuencias de altas sobre dos entidades, con pocos alias (variantes de mayúsculas, tildes y espacios), los cinco tipos, las dos monedas y pocos dígitos (incluido «sin dígitos»).
- **Oráculo independiente:** un modelo en memoria, una lista de cuentas aceptadas que se recorre completa en cada alta. No usa la normalización ni las restricciones de producción.
- **Contraejemplo mínimo:** `Débito` y luego `DÉBITO ` en la misma entidad: la segunda se rechaza. Las mismas en dos entidades distintas: las dos se aceptan.
- **Pasadas adversariales** (`claude-sonnet-5-6`, esfuerzo medium, tres sesiones sin herramientas, 74 s en total): 13 + 9 + 11 propuestas, sin expectativas en conflicto. QA integra las válidas. Descartadas por el orquestador: las de «ß» y sigma final, porque fijarían particularidades de Unicode que la historia no pide.
- **Concurrencia:** altas simultáneas de la misma cuenta dejan una sola.
- **No aplica:** dinero (no hay montos), reintentos automáticos (no existen) y fuzzing P3 (no hay decodificador propio: el JSON lo lee `serde` y las reglas son predicados cortos cubiertos con `proptest`).

## Riesgos técnicos

- `Select` de `gpui-base` devuelve el foco a la lista después de confirmar si se le pasa `content_focus_handle`: el teclado queda atrapado. Está probado en un prototipo; la nota de TASK-003 fija la alternativa.
- El 409 de cuentas lleva `field`, y el de entidades no (ST-001). Hace falta porque aquí el conflicto puede venir de dos campos.

## Para consolidar al cierre

- Catálogo: la lista para elegir, el paso `select` del driver, el `field` en un 409 con más de un origen y la unicidad por columna normalizada.
