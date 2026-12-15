# TASK-001 — La imagen no se construye sin su versión

- **Story/Enabler/Bug/Batch:** BUG-004
- **Track:** T1
- **Status:** Ready
- **Assigned agent:** programmer
- **Model level:** standard
- **Data the role sees:** solo código
- **Depends on:** none (su PR se abre después de `spec/BUG-004-ci`, que arregla AC-02 en el workflow: es la última tarea y corre todo el ítem)
- **Risk:** Low
- **Accumulated FAIL cycles:** 0

## Goal and expected result
`docker build` sin `VERSION` (sin `--build-arg` o con ella vacía) falla con un mensaje que dice que falta la versión; con una versión, construye como hoy y la etiqueta `org.opencontainers.image.version` lleva ese valor (AC-01, D-01).

## Scope
- `Dockerfile`: comprobar `VERSION` en la etapa final, antes de copiar el binario, con un `RUN` que falle si está vacía y explique qué pasar (`--build-arg VERSION=<versión>` o `docker compose build`, que la pone).

## Out of scope
- `compose.yaml` (ya pasa `VERSION`), el workflow `aes-image.yml` (lo arregla el orquestador en `spec/BUG-004-ci`), la etapa `builder`, el usuario, el puerto, el `ENTRYPOINT`.
- No poner valor por defecto a `ARG VERSION` (D-01).

## Criteria it turns green
Última tarea del ítem: corre todo BUG-004 (AC-01 y AC-02). AC-02 lo pone en verde `spec/BUG-004-ci`.

## Technical context
- `docs/architecture.md`: imagen sin root, con la versión en una etiqueta (no `latest`).
- La etapa final es `debian:bookworm-slim` con `USER 10001`: el `RUN` de la comprobación va antes de `USER`.
- `ARG` en la etapa final ya está declarado; `RUN test -n "$VERSION" || { echo "…" >&2; exit 1; }` basta (shell de `/bin/sh`).
- `BUG-004-AC-01.verify` construye **solo la etapa final** (desde el último `FROM`, sin las líneas `COPY --from=builder`) con un contexto vacío: la comprobación tiene que estar en esa etapa y no depender del binario ni de archivos del contexto.

## Change surface
```
Dockerfile
```

## Constraints and permissions
Sin dependencias nuevas.

## Design note
Un solo paso: una comprobación fail-closed en la etapa donde se usa la etiqueta. Mensaje en español (lo lee una persona que construye la imagen): `Falta la versión de la imagen: construye con --build-arg VERSION=<versión> (docker compose build la pone).`

## Dependencies
Ninguna.

## Exact validation commands
```
bash ci/run-verify.sh green HEAD specs/BUG-004/BUG-004-AC-01.verify   # segundos: construye solo la etapa final, sin el binario
bash ci/validate.sh
```

## Affected regression tests (test map)
| Test file | Changes? | Why / what may change |
|---|---|---|
| `.github/workflows/aes-image.yml` (EN-001 AC-07) | No | Construye con `build-args: VERSION=…` y `docker compose` pasa `VERSION`: sigue construyendo |

## Budget
- **Production budget:** 3
- **Test budget:** 0

## Commit plan
1. `fix(BUG-004): the image does not build without its version` — la comprobación en `Dockerfile`

## Completion condition
`BUG-004-AC-01.verify` en verde y la regresión de EN-001 (imagen) en verde en CI.

## Execution report
- Initial baseline (tests that were already failing):
- Changes made:
- Commits (`struct:` / `feat:` / `fix:` / `test:`):
- Tests run and results (captured output, not a summary):
- Commands and environment:
- CI guard alerts and their justification:
