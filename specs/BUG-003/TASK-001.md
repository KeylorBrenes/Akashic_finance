# TASK-001 — El proceso de la imagen corre con un grupo propio, no con el de root

- **Bug:** BUG-003
- **Track:** T1
- **Estado:** Ready
- **Agente asignado:** programador
- **Nivel de modelo:** estándar
- **Datos que ve el rol:** solo código
- **Depende de:** ninguna
- **Riesgo:** Bajo
- **Ciclos FAIL acumulados:** 0

## Objetivo y resultado esperado
La etapa final del `Dockerfile` declara usuario **y grupo** numéricos distintos de 0, de modo que el proceso del servicio arranca con `uid=10001` y `gid=10001`. `specs/BUG-003/BUG-003.verify` pasa a verde.

## Alcance
- La instrucción `USER` de la etapa final del `Dockerfile`.

## Fuera de alcance
- `ARG VERSION` y la etiqueta de versión de la imagen: los cambia BUG-004 en paralelo. **No edites esas líneas.**
- Crear el usuario o el grupo en `/etc/passwd` o `/etc/group` (`useradd`, `groupadd`): no hace falta, Docker acepta IDs numéricos (D-01).
- La etapa `builder`, `compose.yaml`, `.dockerignore`, el workflow de la imagen.

## Criterios que pone en verde
Es la única tarea: todo BUG-003 (sin `.criteria`).

## Contexto técnico
- `docs/architecture.md` (despliegue: sin root). El servicio no escribe en el sistema de archivos de la imagen; el binario en `/usr/local/bin/` es de root con modo 755, legible y ejecutable por cualquier grupo.

## Superficie de cambio
`specs/BUG-003/TASK-001.scope`.

## Restricciones y permisos
Sin dependencias nuevas ni imágenes base nuevas.

## Nota de diseño
Una pieza: `USER 10001` → `USER 10001:10001`. Decisión D-01 (orquestador, por 03 §5): IDs numéricos sin entrada en `/etc/passwd`, igual que hoy el usuario; añadir `groupadd`/`useradd` sumaría una capa y paquetes sin cambiar el comportamiento que el criterio pide.

## Comandos de validación exactos
```
bash ci/run-verify.sh green HEAD specs/BUG-003/BUG-003.verify
bash ci/validate.sh
```

## Pruebas de regresión afectadas (mapa de pruebas)
| Archivo de prueba | ¿Cambia? | Por qué / qué puede cambiar |
|---|---|---|
| `.github/workflows/aes-image.yml` (AC-07 de EN-001) | No | Construye la imagen y exige `GET /api/ready` 200; el grupo del proceso no afecta al arranque. |

## Presupuesto
- **Presupuesto de producción:** 1
- **Presupuesto de pruebas:** 0

## Plan de commits
1. `fix(BUG-003): run the image's process with its own group` — la línea `USER`.

## Condición de terminado
`BUG-003.verify` en verde en local y la CI (incluido `aes-image`) en verde en el PR.
