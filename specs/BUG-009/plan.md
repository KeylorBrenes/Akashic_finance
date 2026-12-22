# BUG-009 — plan técnico

- **Corte:** una tarea (`TASK-001`), solo código de pruebas de `finanzas-ui-driver` y `finanzas-ui`. Sin contrato nuevo, sin dependencias, sin producción.
- **Comprobación:** `specs/BUG-009/BUG-009.verify`, sin pruebas de aceptación nuevas y, por eso, sin `acceptance-test-plan.md`.

## Lo que hace `BUG-009.verify`
1. Lleva `# aes: no-red flaky test` en sus primeras 5 líneas.
2. Compila los binarios de prueba una vez: `cargo test --locked --no-run --message-format=json` de `finanzas-ui-driver` y de `finanzas-ui`, y toma de esa salida la ruta del ejecutable (`executable` con `profile.test`). Nunca una ruta con hash escrita a mano. Si no encuentra alguno, falla.
3. Corre 40 veces el binario del driver que contiene `runner::tests` (el de `src/main.rs`, no el de `src/cli.rs`) y 40 veces el de `finanzas-ui` con el filtro `api::`, 8 a la vez.
4. Falla si alguna corrida sale en rojo, e imprime cuántas y las líneas `FAILED` y `panicked` de esas corridas. También falla si una corrida ejecuta 0 pruebas.
5. Usa un directorio temporal propio y lo borra al salir. No escribe en el repositorio.
6. No depende de nombres de pruebas concretas: los arreglos pueden renombrarlas.

No sube las repeticiones: cada conexión retiene su puerto cerca de un minuto.
