# Plan de pruebas de aceptación — US-002

- **Historia:** [US-002](US-002.md) · **Contrato:** [plan.md](plan.md)
- **Suite:** `tests/acceptance/US-002.spec.ts` (15 pruebas). No hay `.verify`: todos los criterios se comprueban con pruebas de aceptación.
- **Estado: RED confirmado** (15 de 15 fallan por el motivo esperado). La regresión de US-001, EN-001 y BUG-001 pasa.

## Qué cubre cada criterio

| Criterio | Cómo se comprueba |
|---|---|
| AC-01 | Alta desde el formulario con un remitente y reapertura del cliente; listado de una entidad sin cuentas con dos remitentes (sembrada por la API); alta desde el formulario con el mismo nombre que otra entidad (D-07) |
| AC-02 | En el formulario: nombre vacío, sin remitentes y dirección inválida, cada uno con su mensaje, sin entidad creada y corrigiendo solo el campo malo. En la API: 13 datos inválidos; en la dirección repetida, el mensaje la señala (D-05) |
| AC-03 | API: cuatro variantes de mayúsculas y espacios, con remitentes libres antes y después; 8 altas simultáneas. Formulario: mensaje, corrección y guardado sin volver a escribir el nombre |
| AC-04 | Falla provocada al escribir el segundo remitente: 503 genérico y nada guardado. En el formulario: mensaje, datos conservados y reintento sin volver a escribir |
| AC-05 | Registro y consulta con token; 401 sin token y con uno incorrecto; descripción OpenAPI con Bearer |

## Pruebas de caracterización
Ninguna. El 401 sin token ya existe por US-001. Por eso va en una prueba que antes registra una entidad, y esa parte no existe hoy.

## Casos negativos y de borde
- Nombre vacío o de solo espacios; lista vacía; remitente en blanco.
- Dirección sin arroba, sin buzón, sin dominio, con nombre descriptivo, con espacio interno, lista dentro de una dirección, no ASCII.
- Una válida junto a una inválida; la misma dirección dos veces en una solicitud.
- Conflicto con la dirección guardada con otras mayúsculas y espacios; concurrencia sobre un mismo remitente.
- Escritura que falla después de empezar (atomicidad). La integración del almacén sigue a cargo del programador.

## Cambios en soporte compartido
Son aditivos; la regresión de los ítems aceptados pasa con ellos.
- `support/database.ts`: `admin` acepta el nombre de la base; nuevo `fallarEscrituras(base, marca)`.
- `support/fixture.ts`: expone `base` y exporta el tipo `Servicio`.

No se modificó ninguna prueba de otro ítem.

## Correcciones a la suite en esta entrega
- **Tipos:** `tsc` rechazaba el `id` esperado (`expect.any` no era asignable a `Entidad.id`, 8 errores).
- **Posible fallo intermitente (AC-03 y AC-04 en el formulario):** tras guardar, el ancla antes de `absent Cancelar` era un texto que la prueba había escrito en el formulario, y podía cumplirse con el formulario todavía abierto. Ahora se espera primero el nombre de la otra entidad, que solo está en el listado.

## RED confirmado
Contra los binarios de la base, ejecutado con el código final de la suite:

```bash
AES_RED=1 AES_EXPECT_TIMEOUT=3000 PLAYWRIGHT_JSON_OUTPUT_NAME=/tmp/red-US-002.json bash .claude/scripts/aes-lock.sh servers -- npm --prefix tests/acceptance test -- --grep "@US-002(?![\w-])" --reporter=list,json
node ci/red-check.mjs /tmp/red-US-002.json US-002 0 specs/US-002/US-002.md
```

Salida textual de `red-check.mjs`:

```
Item: @US-002 | tests found: 15 | run: 15
  - [failed] AC-01 Agrego una entidad en «Cuentas y entidades», aparece sin cuentas y sigue al volver a abrir el cliente  →  Error: goto cuentas
  - [failed] AC-01 En «Cuentas y entidades» veo una entidad sin cuentas con todos sus remitentes  →  Error: alta de Banco Varios a6ce103ad8
  - [failed] AC-01 Agrego una entidad con el mismo nombre que otra y veo las dos con sus remitentes  →  Error: alta de Banco Homonimo 5e596e4344
  - [failed] AC-02 Al guardar con el nombre vacío veo qué corregir, conservo lo escrito y no se crea la entidad  →  Error: goto cuentas
  - [failed] AC-02 Al guardar sin remitentes veo qué corregir, conservo lo escrito y no se crea la entidad  →  Error: goto cuentas
  - [failed] AC-02 Al guardar con una dirección inválida veo qué corregir, conservo lo escrito y no se crea la entidad  →  Error: goto cuentas
  - [failed] AC-02 La API rechaza un nombre vacío, una lista sin remitentes o una dirección inválida sin crear nada  →  Error: nombre vacío
  - [failed] AC-03 La API rechaza el alta completa si un remitente ya es de otra entidad, aun con otras mayúsculas o espacios  →  Error: alta de Banco Primero 46a708fcc6
  - [failed] AC-03 Con altas simultáneas del mismo remitente solo una entidad lo conserva y las demás no quedan a medias  →  Error: expect(received).toEqual(expected) // deep equality
  - [failed] AC-03 En el formulario veo el remitente en conflicto, corrijo y guardo sin volver a empezar  →  Error: alta de Banco Dueño 3189db7ad2
  - [failed] AC-04 Si la escritura falla a medias, la API muestra un error genérico y no queda un registro parcial  →  Error: alta de Banco Previo fd96b334f5
  - [failed] AC-04 Si el servicio no puede completar el alta veo el error, conservo los datos y reintento  →  Error: alta de Banco Previo 34002a578b
  - [failed] AC-05 Con un token válido registro una entidad por la API y la recupero con sus remitentes  →  Error: expect(received).toBe(expected) // Object.is equality
  - [failed] AC-05 Sin token o con uno incorrecto la API rechaza consultar y registrar entidades  →  Error: alta de Banco Protegido 5c3e991943
  - [failed] AC-05 El contrato de la API describe consultar y registrar entidades con token Bearer  →  Error: expect(received).toEqual(expected) // deep equality

| Criterion | Test | Result against the base | First line of the failure |
|---|---|---|---|
| AC-01 | AC-01 Agrego una entidad en «Cuentas y entidades», aparece sin cuentas y sigue al volver a abrir el cliente | failed | Error: goto cuentas |
| AC-01 | AC-01 En «Cuentas y entidades» veo una entidad sin cuentas con todos sus remitentes | failed | Error: alta de Banco Varios a6ce103ad8 |
| AC-01 | AC-01 Agrego una entidad con el mismo nombre que otra y veo las dos con sus remitentes | failed | Error: alta de Banco Homonimo 5e596e4344 |
| AC-02 | AC-02 Al guardar con el nombre vacío veo qué corregir, conservo lo escrito y no se crea la entidad | failed | Error: goto cuentas |
| AC-02 | AC-02 Al guardar sin remitentes veo qué corregir, conservo lo escrito y no se crea la entidad | failed | Error: goto cuentas |
| AC-02 | AC-02 Al guardar con una dirección inválida veo qué corregir, conservo lo escrito y no se crea la entidad | failed | Error: goto cuentas |
| AC-02 | AC-02 La API rechaza un nombre vacío, una lista sin remitentes o una dirección inválida sin crear nada | failed | Error: nombre vacío |
| AC-03 | AC-03 La API rechaza el alta completa si un remitente ya es de otra entidad, aun con otras mayúsculas o espacios | failed | Error: alta de Banco Primero 46a708fcc6 |
| AC-03 | AC-03 Con altas simultáneas del mismo remitente solo una entidad lo conserva y las demás no quedan a medias | failed | Error: expect(received).toEqual(expected) // deep equality |
| AC-03 | AC-03 En el formulario veo el remitente en conflicto, corrijo y guardo sin volver a empezar | failed | Error: alta de Banco Dueño 3189db7ad2 |
| AC-04 | AC-04 Si la escritura falla a medias, la API muestra un error genérico y no queda un registro parcial | failed | Error: alta de Banco Previo fd96b334f5 |
| AC-04 | AC-04 Si el servicio no puede completar el alta veo el error, conservo los datos y reintento | failed | Error: alta de Banco Previo 34002a578b |
| AC-05 | AC-05 Con un token válido registro una entidad por la API y la recupero con sus remitentes | failed | Error: expect(received).toBe(expected) // Object.is equality |
| AC-05 | AC-05 Sin token o con uno incorrecto la API rechaza consultar y registrar entidades | failed | Error: alta de Banco Protegido 5c3e991943 |
| AC-05 | AC-05 El contrato de la API describe consultar y registrar entidades con token Bearer | failed | Error: expect(received).toEqual(expected) // deep equality |

Traceability OK: 15 tests, all with a criterion from specs/US-002/US-002.md.
RED confirmed: the 15 tests of @US-002 ran and failed. Check above that each one fails for the expected reason.
```

Motivo de cada fallo, leído del informe JSON de la misma corrida:

| Pruebas | Motivo observado | ¿Esperado? |
|---|---|---|
| AC-01 alta desde el formulario; las tres de AC-02 en el formulario | `FAIL goto cuentas: pantalla desconocida` | Sí: la vista no existe |
| AC-01 listado y mismo nombre; AC-03 mayúsculas y espacios, y formulario; las dos de AC-04; AC-05 token | Alta previa: se esperaba 201 y llegó 404 | Sí: la ruta no existe |
| AC-02 API | «nombre vacío»: se esperaba 422 y llegó 404 | Sí |
| AC-03 altas simultáneas | Se esperaba un 201 y siete 409; llegaron ocho 404 | Sí |
| AC-05 registro y consulta | `GET /api/entities`: se esperaba 200 y llegó 404 | Sí |
| AC-05 descripción de la API | `/api/entities` no está en OpenAPI | Sí |

**Lo que el RED no llega a ejecutar:** los pasos del formulario posteriores a `goto cuentas` (`fill`, `click`, `expect`) y lo que sigue al primer 404. La inyección de fallas sí se comprobó aparte, con una prueba temporal ya borrada (solo falla la fila marcada, con el código `53100`, y se puede retirar): `1 passed (474ms)`.

## Otras comprobaciones

| Comando | Resultado |
|---|---|
| `bash .claude/scripts/aes-lock.sh servers -- npm --prefix tests/acceptance test -- --grep "@(US-001\|EN-001\|BUG-001)(?![\w-])"` | `15 passed (1.1s)` |
| `npm --prefix tests/acceptance exec -- tsc -p tests/acceptance` | Sin errores |
| `npm --prefix tests/acceptance exec -- prettier --check "tests/acceptance/*.{ts,json}" "tests/acceptance/support/*.ts"` | `All matched files use Prettier code style!` |
| `BASE_REF=origin/dev bash ci/aes-guard.sh --helpers` | `AES guard (tests): including uncommitted work.` / `AES guard (tests): OK` |

`prettier --check tests/acceptance` (la carpeta completa), después de una corrida, también señala `test-results/.last-run.json`, un artefacto de Playwright ignorado por git.

## Supuestos que requieren decisión

No queda ninguna decisión pendiente.

### Visibles (resueltos)
El dueño aprobó V-01 a V-05 el 2026-12-20. Quedaron en las decisiones de la historia.

| ID | Tema | Decisión | Cómo se prueba |
|---|---|---|---|
| V-01, V-02 | Textos de corrección y de conflicto | D-04 | Textos exactos en el formulario (AC-02 y AC-03) |
| V-03 | Dirección repetida en la misma alta | D-05: rechazar y señalarla | API (AC-02): 422 y la dirección en `detail`. En el formulario, ver I-03 |
| V-04 | Formato de remitente | D-06 | API (AC-02) |
| V-05 | Entidades con el mismo nombre | D-07: se admiten | AC-01 |

### Interacciones de la nota técnica (sin prueba de aceptación, por decisión del orquestador)
| ID | Interacción |
|---|---|
| P-01 | «Cancelar» vuelve al listado sin crear la entidad |
| P-02 | Si la consulta del listado falla, veo el error y «Reintentar» |
| P-03 | Mientras se guarda, un segundo envío no tiene efecto |

### Internos
| ID | Supuesto | Opción propuesta |
|---|---|---|
| I-01 | `expect` y `absent` distinguen mayúsculas, y encuentran cada nombre, remitente y mensaje | Cada uno es un texto propio en la vista |
| I-02 | `fill` reemplaza el contenido y conserva los espacios entre comillas | Mantenerlo así en el driver |
| I-03 | El driver recibe una orden por línea: **no se prueba escribir varios remitentes en el formulario**, ni repetirlos ahí | Resuelto por el orquestador: la prueba de varias líneas queda en la nota técnica del programador (incluir líneas vacías y la dirección repetida de D-05) |
| I-04 | «Conserva lo escrito» se observa corrigiendo o reintentando sin volver a escribir, no leyendo los campos | Se conserva (orquestador) |
| I-05 | La falla de escritura se provoca con disparadores en la base propia de la prueba, sin conocer el esquema (error `disk_full`). Exige que un error al escribir responda 503, como dice el contrato | Se conserva (orquestador) |
| I-06 | El formulario cerrado se reconoce porque ya no está «Cancelar»; el listado muestra «Agregar entidad» | Mantener |
| I-07 | La descripción OpenAPI se prueba dentro de AC-05; viene del contrato, no del texto del criterio | Se conserva en AC-05 (orquestador) |
