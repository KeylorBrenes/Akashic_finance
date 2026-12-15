# BUG-001 — Plan de aceptación

## Saber si el servicio está vivo y listo

La prueba de `tests/acceptance/BUG-001.spec.ts` usa `@BUG-001` como etiqueta del defecto y de su único criterio. No pertenece a un lote. El soporte compartido permite cambiar la contraseña y recoger las líneas del proceso solo cuando la prueba lo solicita.

## Casos negativos y límites

Se crea una base propia para que exista al arrancar el servicio con una contraseña incorrecta y única. Tras observar la advertencia de base no disponible con el mensaje de conexión, se comprueba que la contraseña no aparece en el registro capturado y que la misma línea incluye la causa de autenticación de PostgreSQL (D-02).

Se elige el arranque de entre las dos alternativas del criterio. La variante de migración (D-01) corresponde a la prueba técnica de `finanzas-store` prevista en el plan. No hay pruebas de caracterización nuevas ni cambios en las aserciones de EN-001. Su AC-03 sigue cubriendo la respuesta 503 y la recuperación.

## Confirmed RED

En HEAD `95b39f2`, con el mismo código que `origin/dev` (`828c4c8`), la advertencia «Base de datos no disponible al iniciar» no expuso la clave. El campo `error` terminó en «Falló la conexión o la consulta» sin la causa. Falló la última aserción, como se esperaba.

Salida de `ci/red-check.mjs`

```text
Item: @BUG-001 | tests found: 1 | run: 1
  - [failed] BUG-001 Al arrancar sin estar listo, el servicio registra el rechazo de autenticación sin revelar la contraseña  →  Error: expect(received).toMatch(expected)

| Criterion | Test | Result against the base | First line of the failure |
|---|---|---|---|
| BUG-001 | BUG-001 Al arrancar sin estar listo, el servicio registra el rechazo de autenticación sin revelar la contraseña | failed | Error: expect(received).toMatch(expected) |

Traceability OK: 1 tests, all with a criterion from specs/BUG-001/BUG-001.md.
RED confirmed: the 1 tests of @BUG-001 ran and failed. Check above that each one fails for the expected reason.
```

## Supuestos que requieren decisión

- **Interno.** Propongo identificar el rechazo por `password authentication failed for user` en el PostgreSQL de aceptación, sin fijar el prefijo de SQLx. Una instancia configurada en otro idioma requeriría adaptar la comprobación.
- **Interno.** Propongo conservar `/api/ready` para la regresión de EN-001, según el mapa y la prueba aceptada. El plan menciona `/health/ready`. La prueba de arranque no depende de esa ruta.

No hay supuestos visibles.
