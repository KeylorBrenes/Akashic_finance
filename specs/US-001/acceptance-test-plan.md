# US-001 — Que solo mi cliente pueda usar la API

## Cobertura y caracterización

En tests/acceptance/US-001.spec.ts cada caso usa una base propia y un token aleatorio. AC-01 y AC-02 exigen el mismo problema 401 exacto, cabeceras y registro sin secretos. AC-03 consulta OpenAPI y sesión en el límite válido de 32 caracteres. AC-05 prueba ausencia y 31 caracteres. AC-07 distingue archivo ausente y vacío. AC-08 usa otro token de longitud válida. Los tres casos de interfaz guardan el correcto y reintentan en la misma ventana.

En EN-001.spec.ts se conservan las etiquetas originales. AC-01 y AC-02 caracterizan US-001 AC-04 sin autorización. AC-05 caracteriza US-001 AC-06 con token guardado. Para D-01, EN-001 AC-04 envía el token y conserva la comprobación de OpenAPI y sus rutas. AC-11 reutiliza la regresión completa, incluida la recuperación sin API. Se comparten consultar y version en support/api.ts.

AC-09 y AC-10 corresponden a las pruebas técnicas de TASK-003 con llavero simulado y AC-09 también a la verificación manual en Windows. El driver por archivo no simula un llavero inaccesible. No hay comprobación estática equivalente ni archivo .verify. La imagen corresponde al flujo aes-image.

## RED confirmado (Confirmed RED)

Item: @US-001 | tests found: 8 | run: 8
  - [failed] AC-01 El servicio rechaza y registra la consulta del contrato de la API sin token  →  Error: El contrato requiere autorización (401)
  - [failed] AC-02 El servicio rechaza y registra la consulta del contrato de la API con un token equivocado  →  Error: El contrato requiere autorización (401)
  - [failed] AC-03 Con mi token de 32 caracteres consulto el contrato y confirmo que pertenece al escritorio  →  Error: expect(received).toBe(expected) // Object.is equality
  - [failed] AC-05 El servicio no arranca sin token y explica el motivo en el registro  →  Error: El servicio debe salir con error sin un token válido
  - [failed] AC-05 El servicio no arranca con 31 caracteres y explica el motivo en el registro  →  Error: El servicio debe salir con error sin un token válido
  - [failed] AC-07 Al abrir el cliente sin token guardado veo el motivo y puedo reintentar tras guardarlo  →  Error: expect "Falta el token de este cliente. Guárdalo con: akashic-desktop guardar-token"
  - [failed] AC-07 Al abrir el cliente con el archivo de token vacío veo el motivo y puedo reintentar tras guardarlo  →  Error: expect "Falta el token de este cliente. Guárdalo con: akashic-desktop guardar-token"
  - [failed] AC-08 Al abrir el cliente con un token rechazado veo el motivo y puedo reintentar tras guardarlo  →  Error: expect "La API rechazó el token de este cliente"

| Criterion | Test | Result against the base | First line of the failure |
|---|---|---|---|
| AC-01 | AC-01 El servicio rechaza y registra la consulta del contrato de la API sin token | failed | Error: El contrato requiere autorización (401) |
| AC-02 | AC-02 El servicio rechaza y registra la consulta del contrato de la API con un token equivocado | failed | Error: El contrato requiere autorización (401) |
| AC-03 | AC-03 Con mi token de 32 caracteres consulto el contrato y confirmo que pertenece al escritorio | failed | Error: expect(received).toBe(expected) // Object.is equality |
| AC-05 | AC-05 El servicio no arranca sin token y explica el motivo en el registro | failed | Error: El servicio debe salir con error sin un token válido |
| AC-05 | AC-05 El servicio no arranca con 31 caracteres y explica el motivo en el registro | failed | Error: El servicio debe salir con error sin un token válido |
| AC-07 | AC-07 Al abrir el cliente sin token guardado veo el motivo y puedo reintentar tras guardarlo | failed | Error: expect "Falta el token de este cliente. Guárdalo con: akashic-desktop guardar-token" |
| AC-07 | AC-07 Al abrir el cliente con el archivo de token vacío veo el motivo y puedo reintentar tras guardarlo | failed | Error: expect "Falta el token de este cliente. Guárdalo con: akashic-desktop guardar-token" |
| AC-08 | AC-08 Al abrir el cliente con un token rechazado veo el motivo y puedo reintentar tras guardarlo | failed | Error: expect "La API rechazó el token de este cliente" |

Traceability OK: 8 tests, all with a criterion from specs/US-001/US-001.md.
RED confirmed: the 8 tests of @US-001 ran and failed. Check above that each one fails for the expected reason.

Los ocho fallos son los esperados. El contrato respondió 200 en ambos rechazos, sesión devolvió 404, ambos procesos respondieron sin salir y el driver agotó la espera de los mensajes en los tres estados de error. La regresión de EN-001 y BUG-001 dio `7 passed (13.2s)`.

## Supuestos que requieren decisión

- **Interno**. Propongo reutilizar las tres pruebas verdes existentes para AC-04 y AC-06 sin duplicarlas. La conexión visible por sí sola no demuestra que el cliente consulte sesión. AC-08 comprueba el rechazo real.
- **Interno**. Propongo interpretar la igualdad de los rechazos como igualdad del JSON y las cabeceras especificadas, sin comparar el orden de las claves.
- **Visible**. Ningún supuesto pendiente. Para ampliar el alcance propongo un criterio separado que exija el rechazo de esquemas distintos de Bearer y de consultas anónimas a rutas inexistentes. Figuran en el contrato técnico sin caso explícito en la tabla de aceptación.
