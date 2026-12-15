# BUG-001 — Plan técnico

## Contrato
- `finanzas_store::DbError` conserva sus variantes (`Connection(sqlx::Error)`, `Migration(MigrateError)`);
  su `Display` pasa a incluir la causa: `Falló la conexión o la consulta: <causa de SQLx>` y
  `Falló la migración: <causa>`.
- Los puntos de registro existentes (`finanzas-api/src/health.rs`, `finanzas-server/src/main.rs`) no
  cambian de nivel ni de mensaje; el campo `error` lleva ya la causa.
- La respuesta HTTP de `/health/ready` (Problem Details 503) **no** cambia: la causa va solo al registro,
  nunca al cliente.

## Corte vertical
Una sola tarea: el mensaje de `DbError` y una prueba técnica en `finanzas-store` que compruebe que el
`Display` incluye la causa y no la contraseña de la URL.

## Comprobación de aceptación
La elige QA. Pista: el fixture de aceptación arranca el binario ya construido
(`target/debug/finanzas-server`); un arranque con una URL de base con contraseña equivocada y la lectura
de su salida de registro bastan. La contraseña de la prueba debe ser reconocible (p. ej.
`clave-bug-001`) para comprobar su ausencia.
