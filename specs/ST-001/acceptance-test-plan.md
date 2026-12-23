# Plan de pruebas de ST-001

## Casos negativos y límites

Cada prueba usa una base nueva. No hay pruebas independientes de caracterización ni cambios en las suites aceptadas.

- BUG-006 comprueba el listado vacío a 360 y 760 px antes de exigir la ausencia de AKASHIC y abrir Nueva entidad. El caso de 760 px también comprueba que la marca vuelve a 761 px en Cuentas.
- BUG-007 comprueba cuatro respuestas 422 para name, incluida la prioridad ante dos errores, y cuatro para senders. El caso de remitente repetido primero registra una dirección única y confirma el conflicto 409 por esa dirección antes de exigir la ausencia de field, incluso como null. La repetición dentro de una solicitud independiente debe producir 422.
- BUG-008 confirma que Cuentas ya muestra el listado vacío antes de volver a Inicio por id o por texto y exigir «Conectado a la API».
- BUG-010 cubre el paso de Inicio a Cuentas en ambas direcciones con el servicio apagado, la vuelta a «Reintentar» tras tres pulsaciones de Tab y el alta de una entidad con un remitente único al activar «Guardar» con Enter. Los cuatro casos corresponden al criterio BUG-010 y ninguno es de caracterización.

Los verificadores revisan los archivos Rust antes de #[cfg(test)]. Las pruebas técnicas del programador cubren la geometría de la navegación, el recorrido de Tab, el foco con mensajes arbitrarios y el registro de controles.

## RED confirmado

A 360 px se agotó la espera del listado y a 760 px la de ausencia de la marca. En los ocho 422 solo faltó field. El 409 pasó su comprobación. El driver informó que ambos controles de Inicio estaban «no disponibles». Los pasos posteriores al primer fallo de cada caso quedan para GREEN.

```text
Item: @ST-001 | tests found: 12 | run: 12
  - [failed] BUG-006 Veo Cuentas y abro el alta con 360 px  →  Error: expect "Todavía no hay entidades."
  - [failed] BUG-006 Veo Cuentas y abro el alta con 760 px  →  Error: absent AKASHIC
  - [failed] BUG-007 La API indica qué corregir al registrar una entidad (nombre vacío)  →  Error: expect(received).toMatchObject(expected)
  - [failed] BUG-007 La API indica qué corregir al registrar una entidad (nombre con espacios)  →  Error: expect(received).toMatchObject(expected)
  - [failed] BUG-007 La API indica qué corregir al registrar una entidad (nombre con NUL)  →  Error: expect(received).toMatchObject(expected)
  - [failed] BUG-007 La API indica qué corregir al registrar una entidad (ambos campos inválidos)  →  Error: expect(received).toMatchObject(expected)
  - [failed] BUG-007 La API indica qué corregir al registrar una entidad (sin remitentes)  →  Error: expect(received).toMatchObject(expected)
  - [failed] BUG-007 La API indica qué corregir al registrar una entidad (remitente vacío)  →  Error: expect(received).toMatchObject(expected)
  - [failed] BUG-007 La API indica qué corregir al registrar una entidad (dirección inválida)  →  Error: expect(received).toMatchObject(expected)
  - [failed] BUG-007 La API indica qué corregir al registrar una entidad (remitente repetido)  →  Error: expect(received).toMatchObject(expected)
  - [failed] BUG-008 Vuelvo de Cuentas a Inicio por nav-inicio  →  Error: click nav-inicio
  - [failed] BUG-008 Vuelvo de Cuentas a Inicio por Inicio  →  Error: click Inicio

| Criterion | Test | Result against the base | First line of the failure |
|---|---|---|---|
| BUG-006 | BUG-006 Veo Cuentas y abro el alta con 360 px | failed | Error: expect "Todavía no hay entidades." |
| BUG-006 | BUG-006 Veo Cuentas y abro el alta con 760 px | failed | Error: absent AKASHIC |
| BUG-007 | BUG-007 La API indica qué corregir al registrar una entidad (nombre vacío) | failed | Error: expect(received).toMatchObject(expected) |
| BUG-007 | BUG-007 La API indica qué corregir al registrar una entidad (nombre con espacios) | failed | Error: expect(received).toMatchObject(expected) |
| BUG-007 | BUG-007 La API indica qué corregir al registrar una entidad (nombre con NUL) | failed | Error: expect(received).toMatchObject(expected) |
| BUG-007 | BUG-007 La API indica qué corregir al registrar una entidad (ambos campos inválidos) | failed | Error: expect(received).toMatchObject(expected) |
| BUG-007 | BUG-007 La API indica qué corregir al registrar una entidad (sin remitentes) | failed | Error: expect(received).toMatchObject(expected) |
| BUG-007 | BUG-007 La API indica qué corregir al registrar una entidad (remitente vacío) | failed | Error: expect(received).toMatchObject(expected) |
| BUG-007 | BUG-007 La API indica qué corregir al registrar una entidad (dirección inválida) | failed | Error: expect(received).toMatchObject(expected) |
| BUG-007 | BUG-007 La API indica qué corregir al registrar una entidad (remitente repetido) | failed | Error: expect(received).toMatchObject(expected) |
| BUG-008 | BUG-008 Vuelvo de Cuentas a Inicio por nav-inicio | failed | Error: click nav-inicio |
| BUG-008 | BUG-008 Vuelvo de Cuentas a Inicio por Inicio | failed | Error: click Inicio |

Traceability OK: 12 tests, all with a criterion from specs/ST-001/ST-001.md.
RED confirmed: the 12 tests of @ST-001 ran and failed. Check above that each one fails for the expected reason.
```

```text
── specs/ST-001/BUG-006.verify (red)
   │ crates/finanzas-ui/src/cuentas/form.rs: medida literal 40.
   │ crates/finanzas-ui/src/cuentas/form.rs: medida literal 14.
   │ crates/finanzas-ui/src/cuentas/form.rs: medida literal 22.
   │ crates/finanzas-ui/src/cuentas/form.rs: medida literal 480.
   │ crates/finanzas-ui/src/cuentas/view.rs: medida literal 17.
   │ crates/finanzas-ui/src/cuentas/view.rs: medida literal 27.
   │ crates/finanzas-ui/src/cuentas/view.rs: medida literal 14.
   │ crates/finanzas-ui/src/cuentas/view.rs: medida literal 220.
   │ crates/finanzas-ui/src/inicio/view.rs: medida literal 17.
   │ crates/finanzas-ui/src/inicio/view.rs: medida literal 27.
   │ crates/finanzas-ui/src/shell.rs: medida literal 24.
   │ crates/finanzas-ui/src/shell.rs: medida literal 216.
OK   [verify] specs/ST-001/BUG-006.verify (code 1)
── specs/ST-001/BUG-007.verify (red)
   │ crates/finanzas-ui/src/cuentas/state.rs: selección de campo por mensaje
   │ crates/finanzas-ui/src/inicio/view.rs: foco sin parada de Tab
OK   [verify] specs/ST-001/BUG-007.verify (code 1)
AES verify (red): OK
```

### BUG-010

Playwright ejecutó los cuatro casos filtrados por `@BUG-010`. En cada caso el primer `press` recibió «control o tecla no disponible». Los pasos posteriores quedan por comprobar en GREEN.

```text
Item: @ST-001 | tests found: 4 | run: 4
  - [failed] BUG-010 Me muevo de Inicio a Cuentas con dos pulsaciones de Tab  →  Error: press tab
  - [failed] BUG-010 Me muevo de Inicio a Cuentas con Mayús+Tab  →  Error: press shift-tab
  - [failed] BUG-010 Vuelvo a Reintentar con tres pulsaciones de Tab y conecto con Enter  →  Error: press tab
  - [failed] BUG-010 Registro una entidad con su remitente al pasar a Guardar con Tab  →  Error: press tab

| Criterion | Test | Result against the base | First line of the failure |
|---|---|---|---|
| BUG-010 | BUG-010 Me muevo de Inicio a Cuentas con dos pulsaciones de Tab | failed | Error: press tab |
| BUG-010 | BUG-010 Me muevo de Inicio a Cuentas con Mayús+Tab | failed | Error: press shift-tab |
| BUG-010 | BUG-010 Vuelvo a Reintentar con tres pulsaciones de Tab y conecto con Enter | failed | Error: press tab |
| BUG-010 | BUG-010 Registro una entidad con su remitente al pasar a Guardar con Tab | failed | Error: press tab |

Traceability OK: 4 tests, all with a criterion from specs/ST-001/ST-001.md.
RED confirmed: the 4 tests of @ST-001 ran and failed. Check above that each one fails for the expected reason.
```

## Supuestos que necesitan decisión

- **Interno**. Propongo pasar el ancho como tercer argumento opcional de abrirCliente para conservar las llamadas existentes.
- **Interno** (BUG-010). Propongo observar el destino del foco por el resultado de Enter. Para distinguir Cuentas de Inicio con el servicio apagado, primero se comprueba el título de Cuentas y luego la ausencia del mensaje de conexión de Inicio.
- **Interno** (BUG-010). Propongo usar una dirección canónica con un identificador único y comprobar que aparece junto con la entidad tras guardar. El recorrido inverso en el formulario y las paradas individuales en Cuentas se comprueban en las pruebas técnicas previstas en TASK-004.
- **Visible**. Ninguno pendiente.
