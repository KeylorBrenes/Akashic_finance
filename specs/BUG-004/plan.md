# BUG-004 — Plan técnico

## Contrato
- **AC-01 (`Dockerfile`):** `docker build .` sin `--build-arg VERSION` (o con `VERSION=`) termina con código distinto de 0 y su salida contiene `Falta la versión de la imagen`. `docker build --build-arg VERSION=<v> .` termina bien y `docker inspect <imagen> --format '{{index .Config.Labels "org.opencontainers.image.version"}}'` imprime `<v>`.
- **AC-02 (`.github/workflows/aes-image.yml`):** el paso `Version from Cargo` (id `v`) obtiene la versión de `[workspace.package]` del `Cargo.toml` raíz (hoy `0.1.0`); nunca `0.0.0` mientras el workspace declare una versión.

## Corte
| Pieza | Quién | Dónde |
|---|---|---|
| Comprobaciones `BUG-004-AC-01.verify`, `BUG-004-AC-02.verify` | QA | `specs/BUG-004/` |
| AC-02: el cálculo de la versión en el workflow | Orquestador (ruta protegida) | PR `spec/BUG-004-ci`, antes de TASK-001 |
| AC-01: la comprobación en `Dockerfile` | Programador | TASK-001 |

## Orden de los PR
1. `qa/BUG-004` (este): historia, comprobaciones en RED, tarea.
2. `spec/BUG-004-ci` (orquestador): el paso `Version from Cargo` lee `[workspace.package]` y falla si no encuentra versión (sin caer a `0.0.0`). Pone AC-02 en verde.
3. `task/BUG-004/TASK-001` (programador): `Dockerfile`. Última tarea: su CI corre las dos comprobaciones, así que su PR dice `Depende de:` el de `spec/BUG-004-ci`.

## Notas para las comprobaciones
- Deben ser cortas y comprobar solo lo que debe seguir siendo cierto (pasan a la regresión al cerrar): no fijar `0.1.0` literal en AC-02, sino comparar con la versión que declara `[workspace.package]`.
- AC-01 construye la imagen: la etapa `builder` compila el servidor en release, que es lento. La comprobación de fallo sin versión puede terminar en la etapa final; para la de éxito, basta con una construcción (Docker reutiliza la caché de capas).
- AC-02 puede ejecutar el `run:` del paso `v` extraído del workflow (sin GitHub), con `GITHUB_OUTPUT` apuntando a un archivo temporal, y comparar `version=` con la del workspace.
