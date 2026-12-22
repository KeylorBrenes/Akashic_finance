# Plan de pruebas de aceptación — BUG-005

AC-01 abre Inicio y Cuentas mediante un intermediario que cuenta consultas y conexiones; confirma ambas pantallas y las tres rutas antes de comparar los conteos. No hay pruebas de caracterización ni casos negativos o de frontera adicionales derivados del criterio.

## Confirmed RED

```text
Item: @BUG-005 | tests found: 1 | run: 1
  - [failed] AC-01 Al abrir Inicio y Cuentas el cliente reutiliza conexiones con el servicio  →  Error: expect(received).toBeLessThan(expected)

| Criterion | Test | Result against the base | First line of the failure |
|---|---|---|---|
| AC-01 | AC-01 Al abrir Inicio y Cuentas el cliente reutiliza conexiones con el servicio | failed | Error: expect(received).toBeLessThan(expected) |

Traceability OK: 1 tests, all with a criterion from specs/BUG-005/BUG-005.md.
RED confirmed: the 1 tests of @BUG-005 ran and failed. Check above that each one fails for the expected reason.
```

La prueba observó 3 conexiones para 3 consultas, después de confirmar las pantallas y rutas.

```text
── specs/BUG-005/BUG-005-AC-02.verify (red)
   │ crates/finanzas-ui/src/api/entities.rs:32:#[allow(dead_code)]
   │ AC-02: se encontró una excepción dead_code
OK   [verify] specs/BUG-005/BUG-005-AC-02.verify (code 1)
AES verify (red): OK
```

## Assumptions that need a decision

- **Interna:** se propone usar «Todavía no hay entidades.» para confirmar que cargó el listado de la base aislada antes de contar.
