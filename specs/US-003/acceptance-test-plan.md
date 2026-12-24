# Plan de pruebas de aceptación — US-003

Pruebas en `tests/acceptance/US-003.spec.ts`: 31, todas con `@US-003` y la etiqueta de su criterio. No hay `.verify`: los cinco criterios se comprueban con pruebas de aceptación.

## Cambios en pruebas de otros ítems

- Nuevo módulo compartido `tests/acceptance/support/entidades.ts` (`marca`, `normalizada`, `iniciar`, `alta`, `registrar`, tipo `Entidad`).
- `US-002.spec.ts` los importa en lugar de definirlos. Ninguna aserción cambió; `@US-002` sigue en verde (15 de 15). Va en un commit `struct:` aparte.
- Corrección D-17: `marca()` devuelve ahora solo letras (10, mismas cifras hexadecimales pasadas a `a`–`p`), para que ningún alias de la suite llegue por azar a 9 cifras. `@US-002` sigue en verde (15 de 15).

## Pruebas de caracterización

Ninguna. Las 31 fallan contra el código actual. Las reglas de remitentes de US-002 solo se prueban aplicadas al buzón de una cuenta, que es comportamiento nuevo.

## Casos negativos y de borde

- Últimos 4: 3, 5 y 16 cifras, letras, cifras no ASCII, signos, espacio interno, ceros a la izquierda; ausente, `null`, vacío y espacios según el tipo.
- Alias: vacío, 1, 60 y 61 caracteres (con `ñ`, emojis y acentos combinados), tabulación, salto de línea, NUL, DEL y un control C1.
- Alias con número (D-17): 16 cifras juntas y 9 separadas por espacio, guion, punto, `/`, `_`, raya (—) o una mezcla de signos se rechazan sin repetirlas ni anotarlas, ni como se escribieron ni con las cifras juntas (se quita todo lo que no sea cifra); solo una letra corta la cuenta: «SINPE 8888-7777», «Visa 4821» y cifras cortadas por una letra se admiten. Solo por API: el ciclo de corrección del formulario ya está cubierto.
- Orden de los errores; entidad inexistente, `abc`, número fuera de rango y vacía.
- Buzón: las formas inválidas de US-002; compartido entre cuentas.
- Cuerpo mal formado con un número de tarjeta: ni en la respuesta ni en el registro.
- Repetidos: mayúsculas, espacios, tildes, otra entidad, otra moneda, otro tipo, billeteras con y sin dígitos, ocho altas simultáneas por cada regla.
- Fallo de escritura (503) y respuesta perdida después de escribir.

## Propuestas adversariales

### Integradas

| Propuesta | Prueba que la recoge |
|---|---|
| Cuatro cifras exactas, ceros, sin repetir lo escrito | AC-02 «unos últimos 4 que no son exactamente cuatro cifras» |
| Solo la billetera puede no tener dígitos | AC-02 «exige los últimos 4» |
| Largo del alias en `chars`, emojis, acentos combinados, controles C0, DEL y C1, 61 letras desde el escritorio | AC-02 «un alias de 1 a 60» y «con un alias de 61 letras» |
| Orden de los errores, con datos en blanco y con datos inválidos; entidad al final; id que no es un id | AC-02 «informa lo que falta en orden» y «un dato inválido por vez» |
| JSON de forma incorrecta | AC-02 «un cuerpo mal formado» |
| Buzón inválido, opcional y compartido | AC-02 «aplica al buzón las reglas» |
| Listas sin preselección; rechazo que conserva lo escrito y elegido | AC-02 «Sin elegir nada» y los seis casos «Al guardar…» |
| Alias repetido, tildes, otra entidad; datos repetidos; billeteras con y sin dígitos | las tres pruebas de API de AC-03 correspondientes |
| Validación antes de repeticiones | AC-03 «revisa todos los datos» |
| Concurrencia por alias y por datos | AC-03 «altas simultáneas» (ocho solicitudes a la vez) |
| Corregir y guardar en el mismo formulario | AC-03 «En el formulario veo en qué coincide» |
| Fallo de escritura sin filtrar los dígitos; reintento | las dos primeras de AC-04 |
| Respuesta perdida sin duplicar | AC-04 «Si se pierde la respuesta» |
| Acceso sin token; siete claves normalizadas, id estable | las dos de AC-05 |
| Orden de filas y «—»; entidades homónimas; cinco tipos y dos monedas; botones y «Cancelar» | las cinco de AC-01 |

### A las pruebas técnicas, o fuera

| Propuesta | Motivo |
|---|---|
| Reiniciar el servicio y comprobar persistencia y repetidos | El fixture no reinicia el servicio; lo cubre la prueba del almacén contra Postgres |
| Once cuentas para detectar el orden por id como texto | Depende de cómo se generan los id y de que once filas quepan en la ventana (BUG-011). La aceptación prueba el orden de alta contra el alfabético |
| Fallo al consultar las cuentas («No pude cargar las cuentas» y «Reintentar») | Ningún criterio lo cubre (ver supuesto V2) y no se puede provocar sin conocer el esquema |
| Fallo de la consulta previa al alta (503, nunca «ya no existe») | La inyección de fallos de aceptación solo afecta escrituras |
| Barrera antes de la escritura | No existe desde fuera; se usan ocho altas simultáneas |
| «ß» y sigma griega | Descartadas por el orquestador: fijarían particularidades de Unicode que la historia no pide |

Quedan también para las técnicas: los pasos `select` (fallos) y `press up|down` del driver, la barra final (404), el método no admitido (405) y que el campo conserve sin recortar un número demasiado largo (el driver no lee lo escrito en un campo; la aceptación comprueba que no se crea la cuenta y que el número no se muestra).

## Supuestos que necesitan decisión

Resueltos en `US-003.md`: V1 → D-12, V2 → D-14, V3 → D-13, V4 → D-15, I1 a I5 → D-16. Qué signos separan las cifras de un número en el alias → D-17: cualquiera; solo una letra corta la cuenta.

### Visibles

| ID | Supuesto | Propuesta |
|---|---|---|
| V1 | Si la cuenta se escribe pero la respuesta se pierde, el cliente muestra «No pude guardar la cuenta. Intentá de nuevo.» y el reintento, «Esa entidad ya tiene una cuenta con ese alias.» (la billetera de la prueba no tiene dígitos) | Aceptar: sale de D-10 y D-04 sin reglas nuevas |
| V2 | El error al cargar las cuentas está en el contrato del plan pero en ningún criterio, así que no tiene prueba de aceptación | Dejarlo en las pruebas técnicas de TASK-002, o agregar un criterio si el dueño lo quiere en la demo |
| V3 | Guardar bien devuelve al listado, como en US-002, y ahí se ve «Cuenta registrada: <alias>» | Aceptar (D-02: igual que el formulario de entidad) |
| V4 | Ningún criterio pide que `/api/openapi.json` describa `/api/accounts` (US-002 sí lo probaba en su AC-05) | No agregar criterio; que lo cubra una prueba técnica de TASK-001 |

### Internos

| ID | Supuesto | Propuesta |
|---|---|---|
| I1 | La tabla se lee del `.txt` que deja `shot`: un texto por celda, en orden de columnas y filas, y nada dibujado después de la tabla | Si el aviso o un pie van debajo de la tabla, QA ajusta la lectura |
| I2 | Las pruebas que leen la tabla necesitan que el driver pueda dibujar: valen en Linux (CI), no en Windows | Aceptar |
| I3 | Cada lista sin elección dibuja exactamente «Elegí»; las de tipo y moneda, ya elegidas, dibujan solo el texto de la opción | Aceptar |
| I4 | El formulario se reconoce por el título «Nueva cuenta» (contrato) | Aceptar |
| I5 | Al buscar los 4 dígitos en el registro se quitan las marcas de hora, para no coincidir por azar | Aceptar |

## RED confirmado

Binarios compilados desde este worktree en el `target/` compartido (`CARGO_TARGET_DIR`). La prueba de D-17 recibe `404` donde espera 422: en esta rama no existe `/api/accounts`, así que el RED no distingue la regla de las cifras del resto del alta. Cada prueba falla por lo esperado: las de API reciben `404` donde esperan 200, 201, 400, 422 o 503 (la de altas simultáneas, ocho respuestas distintas de un 201 y siete 409); las de escritorio fallan con «el control agregar-cuenta no está en la pantalla», y la de los botones con `expect "Agregar cuenta": se agotó la espera`.

Salida de `node ci/red-check.mjs red.json US-003 0 specs/US-003/US-003.md` (la corrida completa; en ella la prueba de D-17 lleva su título anterior, «…aunque haya espacios, guiones o puntos…»):

```text
Item: @US-003 | tests found: 31 | run: 31
  - [failed] AC-01 Agrego una cuenta desde el escritorio, veo su fila completa, la entidad sin cuentas conserva la suya y sigue al volver a abrir el cliente  →  Error: click agregar-cuenta
  - [failed] AC-01 Veo las filas agrupadas por entidad y en el orden de alta, con «—» en los datos que faltan  →  Error: alta de {"entity_id":"3","alias":"Zeta kapeamagnc","kind":"checking","currency":"USD","last4":"0001","mailbox":"comun-kapeamagnc@banco.example"}
  - [failed] AC-01 Registro una cuenta de cada tipo, en colones y en dólares, y cada fila muestra lo que elegí  →  Error: click agregar-cuenta
  - [failed] AC-01 Entre dos entidades con el mismo nombre elijo por sus remitentes y la cuenta queda en la elegida  →  Error: click agregar-cuenta
  - [failed] AC-01 «Agregar cuenta» aparece cuando ya hay una entidad y «Cancelar» vuelve al listado sin crear nada  →  Error: expect "Agregar cuenta"
  - [failed] AC-02 Sin elegir nada veo «Elegí» en las tres listas, se me pide entidad, tipo y moneda en orden y conservo lo escrito  →  Error: click agregar-cuenta
  - [failed] AC-02 Al guardar sin alias veo qué corregir, conservo lo escrito y elegido y no se crea la cuenta  →  Error: click agregar-cuenta
  - [failed] AC-02 Al guardar con un alias de 61 letras veo qué corregir, conservo lo escrito y elegido y no se crea la cuenta  →  Error: click agregar-cuenta
  - [failed] AC-02 Al guardar sin los últimos 4 dígitos veo qué corregir, conservo lo escrito y elegido y no se crea la cuenta  →  Error: click agregar-cuenta
  - [failed] AC-02 Al guardar con un número completo de tarjeta veo qué corregir, conservo lo escrito y elegido y no se crea la cuenta  →  Error: click agregar-cuenta
  - [failed] AC-02 Al guardar con letras entre los dígitos veo qué corregir, conservo lo escrito y elegido y no se crea la cuenta  →  Error: click agregar-cuenta
  - [failed] AC-02 Al guardar con un buzón inválido veo qué corregir, conservo lo escrito y elegido y no se crea la cuenta  →  Error: click agregar-cuenta
  - [failed] AC-02 La API rechaza unos últimos 4 que no son exactamente cuatro cifras, sin repetirlos ni anotarlos, y conserva los ceros  →  Error: 123
  - [failed] AC-02 La API exige los últimos 4 en todos los tipos menos en una billetera digital  →  Error: credit_card
  - [failed] AC-02 La API admite un alias de 1 a 60 caracteres sin contar los extremos y rechaza los de control  →  Error: vacío
  - [failed] AC-02 La API rechaza un alias con 9 o más cifras seguidas, aunque haya espacios, guiones o puntos, sin repetirlo ni anotarlo, y admite los demás  →  Error: Cuenta 4111111111111111
  - [failed] AC-02 La API informa lo que falta en orden: entidad, alias, tipo y moneda  →  Error: entity_id
  - [failed] AC-02 La API señala un dato inválido por vez y comprueba al final que la entidad exista  →  Error: kind
  - [failed] AC-02 La API aplica al buzón las reglas de los remitentes y deja que varias cuentas lo compartan  →  Error: sin-arroba
  - [failed] AC-02 La API rechaza un cuerpo mal formado sin repetirlo ni anotar el número que traía  →  Error: {"entity_id":"1","alias":"Rota aekicmjfnb","kind":"savings","currency":"CRC","last4":4111111111111111}
  - [failed] AC-03 La API rechaza el mismo alias en la entidad aunque cambien las mayúsculas o los espacios; las tildes y otra entidad no chocan  →  Error: alta de {"entity_id":"1","kind":"savings","currency":"CRC","alias":"Ahorro Ñandú mdfncklgnk","last4":"0001"}
  - [failed] AC-03 La API rechaza el mismo tipo, moneda y últimos 4 en la entidad, también en una billetera, y admite la otra moneda  →  Error: alta de {"entity_id":"1","kind":"credit_card","currency":"CRC","last4":"0042","alias":"Tarjeta iakoblknco"}
  - [failed] AC-03 Dos billeteras sin dígitos del mismo tipo y moneda se admiten si el alias es distinto  →  Error: alta de {"entity_id":"1","kind":"digital_wallet","currency":"CRC","alias":"Uno holojpnigl"}
  - [failed] AC-03 La API revisa todos los datos antes de avisar que la cuenta está repetida  →  Error: alta de {"entity_id":"1","alias":"Visa bmfipbmcdf","kind":"credit_card","currency":"CRC","last4":"0042"}
  - [failed] AC-03 Con altas simultáneas de la misma cuenta solo una queda, tanto por alias como por datos  →  Error: expect(received).toEqual(expected) // deep equality
  - [failed] AC-03 En el formulario veo en qué coincide, corrijo y guardo sin volver a empezar, y la otra moneda sí se registra  →  Error: alta de {"entity_id":"1","alias":"Visa ipofnpbjki","kind":"credit_card","currency":"CRC","last4":"0042"}
  - [failed] AC-04 Si la escritura falla, la API responde un error genérico, no anota los dígitos y no queda la cuenta  →  Error: escritura que falla
  - [failed] AC-04 Si el servicio no puede completar el alta veo el error, conservo los datos, no se da por guardada y reintento  →  Error: click agregar-cuenta
  - [failed] AC-04 Si se pierde la respuesta del alta no se da por guardada y al reintentar no se duplica  →  Error: click agregar-cuenta
  - [failed] AC-05 Con un token válido registro cuentas por la API y las recupero con sus siete datos  →  Error: expect(received).toBe(expected) // Object.is equality
  - [failed] AC-05 Sin token o con uno incorrecto la API rechaza consultar y registrar cuentas  →  Error: alta de {"entity_id":"1","kind":"savings","currency":"CRC","alias":"Protegida mcabghghhf","last4":"4321"}

| Criterion | Test | Result against the base | First line of the failure |
|---|---|---|---|
| AC-01 | AC-01 Agrego una cuenta desde el escritorio, veo su fila completa, la entidad sin cuentas conserva la suya y sigue al volver a abrir el cliente | failed | Error: click agregar-cuenta |
| AC-01 | AC-01 Veo las filas agrupadas por entidad y en el orden de alta, con «—» en los datos que faltan | failed | Error: alta de {"entity_id":"3","alias":"Zeta kapeamagnc","kind":"checking","currency":"USD","last4":"0001","mailbox":"c |
| AC-01 | AC-01 Registro una cuenta de cada tipo, en colones y en dólares, y cada fila muestra lo que elegí | failed | Error: click agregar-cuenta |
| AC-01 | AC-01 Entre dos entidades con el mismo nombre elijo por sus remitentes y la cuenta queda en la elegida | failed | Error: click agregar-cuenta |
| AC-01 | AC-01 «Agregar cuenta» aparece cuando ya hay una entidad y «Cancelar» vuelve al listado sin crear nada | failed | Error: expect "Agregar cuenta" |
| AC-02 | AC-02 Sin elegir nada veo «Elegí» en las tres listas, se me pide entidad, tipo y moneda en orden y conservo lo escrito | failed | Error: click agregar-cuenta |
| AC-02 | AC-02 Al guardar sin alias veo qué corregir, conservo lo escrito y elegido y no se crea la cuenta | failed | Error: click agregar-cuenta |
| AC-02 | AC-02 Al guardar con un alias de 61 letras veo qué corregir, conservo lo escrito y elegido y no se crea la cuenta | failed | Error: click agregar-cuenta |
| AC-02 | AC-02 Al guardar sin los últimos 4 dígitos veo qué corregir, conservo lo escrito y elegido y no se crea la cuenta | failed | Error: click agregar-cuenta |
| AC-02 | AC-02 Al guardar con un número completo de tarjeta veo qué corregir, conservo lo escrito y elegido y no se crea la cuenta | failed | Error: click agregar-cuenta |
| AC-02 | AC-02 Al guardar con letras entre los dígitos veo qué corregir, conservo lo escrito y elegido y no se crea la cuenta | failed | Error: click agregar-cuenta |
| AC-02 | AC-02 Al guardar con un buzón inválido veo qué corregir, conservo lo escrito y elegido y no se crea la cuenta | failed | Error: click agregar-cuenta |
| AC-02 | AC-02 La API rechaza unos últimos 4 que no son exactamente cuatro cifras, sin repetirlos ni anotarlos, y conserva los ceros | failed | Error: 123 |
| AC-02 | AC-02 La API exige los últimos 4 en todos los tipos menos en una billetera digital | failed | Error: credit_card |
| AC-02 | AC-02 La API admite un alias de 1 a 60 caracteres sin contar los extremos y rechaza los de control | failed | Error: vacío |
| AC-02 | AC-02 La API rechaza un alias con 9 o más cifras seguidas, aunque haya espacios, guiones o puntos, sin repetirlo ni anotarlo, y admite los demás | failed | Error: Cuenta 4111111111111111 |
| AC-02 | AC-02 La API informa lo que falta en orden: entidad, alias, tipo y moneda | failed | Error: entity_id |
| AC-02 | AC-02 La API señala un dato inválido por vez y comprueba al final que la entidad exista | failed | Error: kind |
| AC-02 | AC-02 La API aplica al buzón las reglas de los remitentes y deja que varias cuentas lo compartan | failed | Error: sin-arroba |
| AC-02 | AC-02 La API rechaza un cuerpo mal formado sin repetirlo ni anotar el número que traía | failed | Error: {"entity_id":"1","alias":"Rota aekicmjfnb","kind":"savings","currency":"CRC","last4":4111111111111111} |
| AC-03 | AC-03 La API rechaza el mismo alias en la entidad aunque cambien las mayúsculas o los espacios; las tildes y otra entidad no chocan | failed | Error: alta de {"entity_id":"1","kind":"savings","currency":"CRC","alias":"Ahorro Ñandú mdfncklgnk","last4":"0001"} |
| AC-03 | AC-03 La API rechaza el mismo tipo, moneda y últimos 4 en la entidad, también en una billetera, y admite la otra moneda | failed | Error: alta de {"entity_id":"1","kind":"credit_card","currency":"CRC","last4":"0042","alias":"Tarjeta iakoblknco"} |
| AC-03 | AC-03 Dos billeteras sin dígitos del mismo tipo y moneda se admiten si el alias es distinto | failed | Error: alta de {"entity_id":"1","kind":"digital_wallet","currency":"CRC","alias":"Uno holojpnigl"} |
| AC-03 | AC-03 La API revisa todos los datos antes de avisar que la cuenta está repetida | failed | Error: alta de {"entity_id":"1","alias":"Visa bmfipbmcdf","kind":"credit_card","currency":"CRC","last4":"0042"} |
| AC-03 | AC-03 Con altas simultáneas de la misma cuenta solo una queda, tanto por alias como por datos | failed | Error: expect(received).toEqual(expected) // deep equality |
| AC-03 | AC-03 En el formulario veo en qué coincide, corrijo y guardo sin volver a empezar, y la otra moneda sí se registra | failed | Error: alta de {"entity_id":"1","alias":"Visa ipofnpbjki","kind":"credit_card","currency":"CRC","last4":"0042"} |
| AC-04 | AC-04 Si la escritura falla, la API responde un error genérico, no anota los dígitos y no queda la cuenta | failed | Error: escritura que falla |
| AC-04 | AC-04 Si el servicio no puede completar el alta veo el error, conservo los datos, no se da por guardada y reintento | failed | Error: click agregar-cuenta |
| AC-04 | AC-04 Si se pierde la respuesta del alta no se da por guardada y al reintentar no se duplica | failed | Error: click agregar-cuenta |
| AC-05 | AC-05 Con un token válido registro cuentas por la API y las recupero con sus siete datos | failed | Error: expect(received).toBe(expected) // Object.is equality |
| AC-05 | AC-05 Sin token o con uno incorrecto la API rechaza consultar y registrar cuentas | failed | Error: alta de {"entity_id":"1","kind":"savings","currency":"CRC","alias":"Protegida mcabghghhf","last4":"4321"} |

Traceability OK: 31 tests, all with a criterion from specs/US-003/US-003.md.
RED confirmed: the 31 tests of @US-003 ran and failed. Check above that each one fails for the expected reason.
```

### Prueba de D-17 ampliada a cualquier signo

Solo se volvió a correr esta prueba. Recibe `404` donde espera 422 en su primer caso. Salida de `node ci/red-check.mjs red.json US-003 0 specs/US-003/US-003.md`:

```text
Item: @US-003 | tests found: 1 | run: 1
  - [failed] AC-02 La API rechaza un alias con 9 o más cifras seguidas, aunque entre ellas haya espacios o cualquier signo, sin repetirlo ni anotarlo, y admite los demás  →  Error: Cuenta 4111111111111111

| Criterion | Test | Result against the base | First line of the failure |
|---|---|---|---|
| AC-02 | AC-02 La API rechaza un alias con 9 o más cifras seguidas, aunque entre ellas haya espacios o cualquier signo, sin repetirlo ni anotarlo, y admite los demás | failed | Error: Cuenta 4111111111111111 |

Traceability OK: 1 tests, all with a criterion from specs/US-003/US-003.md.
RED confirmed: the 1 tests of @US-003 ran and failed. Check above that each one fails for the expected reason.
```
