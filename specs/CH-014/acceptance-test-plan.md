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
