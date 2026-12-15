# EN-001 — Abrir el cliente y ver que el servicio responde

Las seis pruebas de EN-001.spec.ts llevan @EN-001 y la etiqueta de su criterio. No hay caracterizaciones ni regresiones anteriores. Cada prueba usa una base única y el puerto de su worker. El cliente se controla con el driver interactivo de GPUI.

## Casos negativos y límites

- AC-03 arranca sin su base. Comprueba vivo, el problema 503 en español y la primera respuesta de listo al crear la base, sin reiniciar ni repetir la consulta.
- AC-06 abre sin servidor y comprueba la dirección y Reintentar. Levanta la API, pulsa el botón en la misma sesión y espera la versión real antes de verificar que desaparece el botón. AC-05 también ancla esa ausencia en la conexión.
- AC-07 corresponde al workflow aes-image.yml de spec/EN-001-ci por D-03. Queda pendiente del dueño. No se duplica en un .verify.

## Supuestos que requieren decisión

- **Interno**. Para AC-01 propongo validar x.y.z por HTTP y comparar esa versión con la interfaz. El contrato no expone una segunda fuente independiente para comprobar la igualdad con el paquete. Propongo que la compruebe la prueba técnica del servidor.
- **Interno**. Para D-02 propongo comprobar en aceptación la recuperación por clic y verificar la ausencia de intentos automáticos en la prueba técnica del modelo. El driver no expone un reloj ni el número de solicitudes.
- **Visible**. Ninguna decisión pendiente identificada.

## Confirmed RED

Fallos esperados de arranque por ausencia de binarios. AC-01 a AC-05 requieren primero el servidor y AC-06 el driver. Las aserciones funcionales aún no se alcanzaron.

Salida de `ci/red-check.mjs` con bootstrap 1 porque la base carece de `Cargo.toml`.

```text
Item: @EN-001 | tests found: 6 | run: 6
  - [failed] AC-01 El servicio responde que está vivo e indica su versión  →  Error: Compila primero: cargo build --workspace (finanzas-server)
  - [failed] AC-02 El servicio está listo con la base al día  →  Error: Compila primero: cargo build --workspace (finanzas-server)
  - [failed] AC-03 El servicio sigue vivo sin base y queda listo en la primera consulta al recuperarla  →  Error: Compila primero: cargo build --workspace (finanzas-server)
  - [failed] AC-04 La descripción de la API incluye las consultas de vivo y listo  →  Error: Compila primero: cargo build --workspace (finanzas-server)
  - [failed] AC-05 Al abrir el cliente veo el título y la versión del servicio que responde  →  Error: Compila primero: cargo build --workspace (finanzas-server)
  - [failed] AC-06 Al abrir el cliente sin API veo la dirección y puedo reintentar cuando vuelve  →  Error: Compila primero: cargo build --workspace (finanzas-ui-driver)

| Criterion | Test | Result against the base | First line of the failure |
|---|---|---|---|
| AC-01 | AC-01 El servicio responde que está vivo e indica su versión | failed | Error: Compila primero: cargo build --workspace (finanzas-server) |
| AC-02 | AC-02 El servicio está listo con la base al día | failed | Error: Compila primero: cargo build --workspace (finanzas-server) |
| AC-03 | AC-03 El servicio sigue vivo sin base y queda listo en la primera consulta al recuperarla | failed | Error: Compila primero: cargo build --workspace (finanzas-server) |
| AC-04 | AC-04 La descripción de la API incluye las consultas de vivo y listo | failed | Error: Compila primero: cargo build --workspace (finanzas-server) |
| AC-05 | AC-05 Al abrir el cliente veo el título y la versión del servicio que responde | failed | Error: Compila primero: cargo build --workspace (finanzas-server) |
| AC-06 | AC-06 Al abrir el cliente sin API veo la dirección y puedo reintentar cuando vuelve | failed | Error: Compila primero: cargo build --workspace (finanzas-ui-driver) |

Traceability OK: 6 tests, all with a criterion from specs/EN-001/EN-001.md.
RED confirmed: the 6 tests of @EN-001 ran and failed. Check above that each one fails for the expected reason.
```

Salida de `ci/run-verify.sh red HEAD` con la lista vacía de archivos `.verify` de EN-001. AC-07 se verifica en el workflow de imagen.

```text
AES verify: no verification commands to run.
```

El setup inicia PostgreSQL si hace falta y lo deja activo incluso si falla la espera. Cada prueba elimina solo su propia base. El RED de arranque no ejercita Docker porque falta el servidor.
