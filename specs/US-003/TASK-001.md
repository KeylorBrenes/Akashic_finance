# US-003 / TASK-001 — Registrar y consultar cuentas por la API

- **Depends on:** none
- **Track:** T2
- **Nivel de modelo:** estándar
- **Production budget:** 300
- **Test budget:** 330
- **Datos del rol:** entidades, direcciones y dígitos sintéticos, en bases temporales.

El contrato completo está en `plan.md` («Contrato HTTP») y los mensajes en `US-003.md` («Mensajes»). Esta nota dice cómo se construye.

## Piezas

| Pieza | Nueva o existente | Responsabilidad |
|---|---|---|
| `migrations/<fecha y hora>_create_accounts.sql` | nueva (`sqlx migrate add`) | Tabla `accounts` y sus restricciones |
| `finanzas-contract/src/accounts.rs`: `Account`, `NewAccount` | nueva | Tipos JSON del contrato, con `ToSchema` detrás de `openapi` |
| `finanzas-store/src/accounts.rs`: `Account`, `NewAccount`, `CreateAccountError`, `Database::create_account`, `Database::list_accounts` | nueva | Escribir y leer cuentas |
| `finanzas-api/src/accounts.rs`: `list`, `create`, `validate` | nueva | Validar en el borde y traducir al contrato HTTP |
| `finanzas-api/src/entities.rs`: `normalize_address`, `unavailable` | existente | Pasan a `pub(super)` para reutilizarse. `unavailable` registra «No se pudo completar la operación con la base», sin nombrar entidades (hallazgo F-3); la respuesta no cambia |
| `finanzas-api/src/{lib,openapi}.rs` | existente | Registrar la ruta y publicarla |

**Tabla `accounts`:** `id` igual que en `entities`; `entity_id` con referencia a `entities`; `alias`; `alias_key`; `kind`; `currency`; `last4` y `mailbox` anulables. Con estas restricciones:
- `CHECK` de los cinco `kind` y de las dos `currency`;
- `CHECK` de que `last4` cumple `^[0-9]{4}$`, y de que solo falta si `kind = 'digital_wallet'`;
- `CONSTRAINT accounts_alias UNIQUE (entity_id, alias_key)`;
- `CONSTRAINT accounts_identity UNIQUE (entity_id, kind, currency, last4)`. Los nulos no chocan entre sí en Postgres: así se cumple D-08.

**Almacén.** `create_account` recibe un `NewAccount` ya validado (`entity_id: i64`) y hace un solo `INSERT … RETURNING id`, sin consulta previa. `alias_key` se calcula **ahí y solo ahí**, con `alias.to_lowercase()`: es la única función que decide si dos alias son iguales. `CreateAccountError` tiene `UnknownEntity`, `AliasTaken`, `AccountTaken` y `Database(DbError)`. Se decide por la clase del error (llave foránea o unicidad) y por el **nombre de la restricción** (`DatabaseError::constraint()`), nunca por el texto. `list_accounts` ordena por `id`.

**API.** `validate` es una función pura: `NewAccount` del contrato → `NewAccount` del almacén, o `ValidationError { field, detail }`.
- Recorta cada campo; vacío equivale a ausente.
- Valida en el orden del contrato y devuelve el primer error.
- `entity_id` presente que no sea un `i64` escrito solo con cifras se trata como entidad inexistente, pero después de validar los demás campos, igual que la llave foránea. Los dos casos dan la misma respuesta.
- Los caracteres de control del alias se buscan **después** de recortar.
- `last4`: cuatro bytes `is_ascii_digit`.
- Alias con número de cuenta (D-17): función pura que recorre los caracteres; una letra (`char::is_alphabetic`) reinicia la cuenta, una cifra (`char::is_numeric`) suma y cualquier otro carácter no la cambia. Con 9 se rechaza. Va después del largo y de los caracteres de control.

## Patrón

Ninguno: código directo, igual que entidades. La unicidad la resuelve la base, como en el catálogo («Unicidad de un valor normalizado por clave en la base»).

## Lo que no se hace

- No se crea un trait de repositorio ni una validación genérica para entidades y cuentas: dos usos con reglas distintas.
- No se crea `finanzas-domain`: no hay reglas de dinero todavía.
- `kind` y `currency` son `String` en el contrato: con un enum, un valor vacío o desconocido sería un 400 sin `field`, y el contrato pide 422.
- El `NewAccount` del almacén conserva `String` en `kind`, `currency` y `last4` (hallazgo F-4): lo construye solo `validate`, y la base lo respalda con sus `CHECK`. Se reconsidera si aparece un segundo lugar que escriba cuentas.
- No se consulta antes de insertar («¿existe la entidad?», «¿está repetida?»): dejaría una carrera.
- No cambian `GET`/`POST /api/entities`, su JSON ni sus mensajes.
- No se recorta ni se corrige `last4`, y no hay `GET /api/accounts/{id}`.
- Sin dependencias nuevas.

## Privacidad

Lo escrito en `last4` no aparece en ningún `detail`, `Debug` ni registro. No se registra el cuerpo de la petición. `unavailable` ya registra solo la causa. Ojo: un error de Postgres por `CHECK` puede traer la fila completa en su detalle; `sqlx::Error` en `Display` no lo incluye, y no debe registrarse con `Debug`.

## Bordes de la API

| Ruta | Método no admitido | Desconocida o con barra final | Cuerpo | Qué lo cubre |
|---|---|---|---|---|
| `/api/accounts` | 405 con token | `/api/accounts/` → 404 con token | Problem Details | Fallbacks del router y la capa de US-001 |

JSON ilegible o de otra forma (falta una clave obligatoria, un número en lugar de una cadena): 400, `title` «Solicitud ilegible», `detail` «El cuerpo debe ser JSON con los datos de la cuenta.». Títulos: 422 «Cuenta no válida», 409 «Alias en uso» y «Cuenta repetida». Los `type` cuelgan de `https://akashic.local/problems/`.

## Pruebas técnicas

- **`finanzas-api/tests/routes.rs`** (se agregan, no se cambian las existentes):
  - tabla de validación sin base (`DOWN`): cada mensaje de D-10 con su `field`, y el orden cuando hay varios errores;
  - alta y consulta con base, 409 de cada tipo con su `field`, entidad inexistente (número libre y texto);
  - 400, 401, 404, 405 y 503;
  - un `last4` de 16 cifras no aparece en la respuesta ni en el registro capturado (hay un capturador en ese archivo).
- **`publica_ambas_consultas`:** extender la lista de rutas del documento con `/api/accounts`.
- **`finanzas-store/tests/accounts.rs`** (nuevo, usa `tests/common/mod.rs`):
  - 8 altas simultáneas de la misma cuenta dejan una;
  - **secuencias contra un modelo** (`proptest`, pocas decenas de casos): generar de 1 a 12 altas válidas sobre dos entidades, con alias de un grupo pequeño (`Débito`, `DÉBITO`, `débito`, `Debito`, `Otra`), los cinco tipos, las dos monedas y dígitos de `{0382, 9063, ninguno}`. El modelo es una lista de aceptadas que se recorre entera; compara el alias carácter por carácter con `char::to_lowercase`. Después de **cada** paso se comparan el resultado, la causa del rechazo y `list_accounts`. Si coinciden alias y datos, se admite cualquiera de las dos causas. Una sola base por ejecución de la propiedad y entidades nuevas en cada caso.
- **Casos fijos** (hallazgo F-2: las secuencias generadas no siempre los alcanzan):
  - en el almacén: misma tarjeta en la otra moneda aceptada, dos billeteras sin dígitos aceptadas, y una cuenta que no es billetera sin dígitos rechazada por la base;
  - en `validate`: billetera sin dígitos aceptada; alias de 60 caracteres no ASCII aceptado y de 61 rechazado; alias con 8 cifras aceptado y con 9 rechazado, seguidas y separadas por espacio, guion, `/`, `_`, raya y un emoji; 9 cifras partidas por una letra, aceptadas.
- **Propiedades de `validate`** (dentro de `accounts.rs`): nunca entra en pánico con texto arbitrario; `last4` se acepta si y solo si, recortado, son cuatro cifras ASCII; un resultado válido vuelve a validarse igual.

`finanzas-store` necesita `proptest.workspace = true` en `[dev-dependencies]`: **autorizada**. El `FAIL [dependencies]` del guard por ese motivo es esperado.

## Pruebas existentes

| Archivo | ¿Cambia? | Por qué |
|---|---|---|
| `finanzas-api/tests/routes.rs` | Sí | Se agregan casos; `publica_ambas_consultas` suma la ruta |
| `finanzas-store/tests/database.rs` | No | No cuenta tablas ni migraciones |
| `finanzas-contract/tests/json.rs` | Sí | Se agrega la forma JSON de `Account`, con `last4` y `mailbox` en `null` presentes |

## Plan de commits

1. `feat(US-003): guardar y listar cuentas` — migración, almacén y sus pruebas (≈ 120 de producción).
2. `feat(US-003): registrar y consultar cuentas por la API` — contrato, API y sus pruebas (≈ 180).

## Validación

```
cargo test -p finanzas-store -p finanzas-contract -p finanzas-api
bash .claude/scripts/aes-lock.sh servers -- npm --prefix tests/acceptance test -- --grep "@US-003-AC-05(?![\w-])"
bash ci/validate.sh
```

Condición de término: AC-05 en verde y, en AC-02 a AC-04, los casos que solo usan la API.
