# CH-014 — Levantar el servicio con su base en Docker

## RED contra dev

AC-01 — Ninguna imagen de contenedor viene de Docker Hub.

```text
── specs/CH-014/CH-014-AC-01.verify (red)
   │ .github/workflows/aes-image.yml:52:moby/buildkit
   │ tests/acceptance/support/setup.ts:31:postgres:17-alpine
OK   [verify] specs/CH-014/CH-014-AC-01.verify (code 1)
AES verify (red): OK
```

## Resultado tras cambiar Postgres al espejo de ECR

Solo queda el BuildKit del workflow, pendiente del cambio de #56 en esta rama.

```text
── specs/CH-014/CH-014-AC-01.verify (green)
   │ .github/workflows/aes-image.yml:52:moby/buildkit
FAIL [verify] specs/CH-014/CH-014-AC-01.verify had to pass and exited with code 1.
```

## Supuestos que requieren decisión

**Interno** — Se propone verificar YAML en bloques y argumentos de imagen literales en las llamadas de las ayudas. No se evalúan expresiones dinámicas.
