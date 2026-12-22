# CH-019 — Plan técnico

Solo cambian rutas protegidas (`ci/`, `.github/`), así que no hay tareas de programador: el arreglo va en un PR `spec/CH-019-ci`, después de este. Los workflows los aplica el dueño con `aes-workflow.sh`.

## Contrato
- `ci/ci-images.txt` (nuevo): una imagen de origen por línea, con su registro y su etiqueta; `#` comenta. Contiene las cuatro:
  - `public.ecr.aws/docker/library/postgres:17-alpine`
  - `public.ecr.aws/docker/library/rust:1.100.1-bookworm`
  - `public.ecr.aws/docker/library/debian:bookworm-slim`
  - `public.ecr.aws/vend/moby/buildkit:buildx-stable-1`
- **Nombre de la copia:** `ghcr.io/<GITHUB_REPOSITORY en minúsculas>/<ruta de origen sin su registro>`. Ejemplo: `ghcr.io/keylorbrenes/akashic_finance/docker/library/postgres:17-alpine`.
- `ci/ci-images.sh` (nuevo) lee la lista que está a su lado y usa `GITHUB_REPOSITORY`, `GITHUB_ACTOR` y `GHCR_TOKEN`. Solo habla con el exterior por `docker`. Inicia sesión una vez con `docker login ghcr.io -u <actor> --password-stdin`; el token nunca va en los argumentos ni en la salida.
  - `pull <imagen de origen>…`: por cada una, `docker pull <copia>` y `docker tag <copia> <origen>`. Si la copia falla: `::warning::` con la imagen, `docker pull <origen>` y `docker tag <origen> <copia>`. Si el origen también falla, otra advertencia. Siempre sale con 0: si la imagen hace falta, falla quien la usa. Una imagen fuera de la lista es un error de uso: sale con 2.
  - `contexts <imagen de origen>…`: por cada copia que `docker buildx imagetools inspect <copia>` encuentra, escribe en la salida estándar `<origen>=docker-image://<copia>`. Si no la encuentra, no escribe la línea y deja la advertencia en la salida de error. Sale con 0.
  - `sync`: por cada imagen de la lista, `docker pull --platform linux/amd64 <origen>`, `docker tag` y `docker push <copia>`. Reintenta la descarga hasta 5 veces, con una espera de `CI_IMAGES_WAIT` segundos (30 por defecto) que crece en cada intento. Si no lo logra, no etiqueta ni publica esa imagen y sigue con las demás. Al final sale con 1 y nombra las que fallaron con `::error::`. Sin sesión, sale con 1 sin tocar nada.
  - Con `ACT` definida (la CI local del pre-push, sin token), `pull` y `contexts` no hacen nada y salen con 0.
- `.github/actions/aes-stack/action.yml`: un paso que corre `bash ci/ci-images.sh pull` con Postgres y Debian (la usa `BUG-004-AC-01.verify`), solo en el workflow `aes`: la auditoría semanal no usa imágenes.
- `.github/workflows/aes.yml`: `packages: read` en `permissions`. AES reemplaza este archivo en cada actualización; AC-01 comprueba que el permiso siga ahí.
- `.github/workflows/aes-image.yml`: `packages: read`; antes de `setup-buildx-action`, `pull` de Postgres y BuildKit; `driver-opts: image=<copia de BuildKit>`; y `build-contexts` con la salida de `contexts` para Rust y Debian.
- `.github/workflows/ci-images.yml` (nuevo): `schedule` semanal, `workflow_dispatch` y `push` a `dev` que cambie la lista, el script o el propio workflow. Permisos `contents: read` y `packages: write`; corre `bash ci/ci-images.sh sync`.

## Condiciones de las comprobaciones
- Ninguna usa la red ni descarga imágenes: un `docker` falso en el `PATH` registra sus argumentos y responde lo que el caso necesita. Así corren también en el contenedor del pre-push, que no tiene sesión.
- El entorno de la CI trae `GITHUB_REPOSITORY`, `GITHUB_ACTOR` y, en local, `ACT`: cada comprobación fija o quita los suyos. `CI_IMAGES_WAIT=0` en AC-03.
- AC-01 comprueba el script con las copias disponibles y, leyendo los archivos, que `aes-stack` y `aes-image.yml` lo llaman y que ambos workflows tienen `packages: read`.
- AC-04 compara la lista con las imágenes que nombran `Dockerfile`, `compose.yaml`, las ayudas de pruebas (`crates/*/tests/`, `tests/acceptance/support/`) y los workflows. Una copia propia de `ghcr.io` cuenta por su imagen de origen. `ci/preflight-postgres.json` y los scripts de `.claude/` corren solo en local y quedan fuera. La comparación la hace el propio `CH-019-AC-04.verify` (como en CH-014): `ci-images.sh` no tiene un comando para eso, y CI la corre en cada PR por ser regresión. Va en una función que recibe la ruta de la lista; el `.verify` la llama primero con `ci/ci-images.txt`, que debe estar completa, y después con una copia temporal de la lista a la que le quita una imagen, y exige que falle nombrándola.
- Entran en la regresión de cada PR: unos segundos cada una.

## Orden y arranque
La primera copia se crea al integrar `spec/CH-019-ci` en `dev`. Hasta entonces, la CI de ese PR usa el origen, por AC-02. En la demo se comprueba en una corrida real que las imágenes salen de `ghcr.io`.
