# CH-018 — plan técnico

## Contrato
- `bash ci/aes-each-commit.sh <base>`: sale con 1 y escribe `✗ <hash corto> …` por cada commit intermedio que no pasa `stack_quick`; 0 si todos pasan. No revisa la punta de la rama.
- `bash ci/aes-each-commit.sh --now`: `stack_quick` sobre los archivos de trabajo; 1 si falla, 0 si pasa.
- Ninguno de los dos cambia. Cambia `stack_quick` en `ci/stack.sh`: agrega `cargo clippy --workspace --all-targets --locked -- -D warnings`.

## Arreglo (rama `spec/CH-018-ci`, orquestador)
- `ci/stack.sh`: una función con el formato (lo que hoy hace `stack_quick`); `stack_quick` = formato + Clippy del workspace; `stack_task` = formato + su Clippy y sus pruebas de las crates afectadas.

## Comprobaciones (QA)
Cada `.verify` crea un repositorio temporal con `git init`, copia los scripts de `ci/` y `rust-toolchain.toml` del checkout actual, y arma un workspace de Cargo mínimo, sin dependencias externas (con su `Cargo.lock`). Así tarda segundos y no compila GPUI ni toca el checkout. Sin `tests/acceptance/package.json`, la parte de npm no corre.
- El control limpio va en el mismo `.verify`: sin él, un entorno roto pasaría por un rechazo correcto.
- El rechazo se comprueba por su motivo (el commit nombrado, el aviso de Clippy o el error de compilación en la salida), no solo por el código de salida.
- El código de ejemplo pasa `cargo fmt --check`: el rechazo tiene que venir de Clippy.
- Identidad de git propia del repositorio temporal y `CARGO_TARGET_DIR` dentro de la carpeta temporal.

## Riesgo
`aes-risk.py`: bajo, sin señales. No aplican casos adversariales, secuencias, mutación ni fuzzing: es configuración de la CI, sin reglas de negocio ni estado.
