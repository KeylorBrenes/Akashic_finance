# CH-019 — Plan de pruebas de aceptación

Los cuatro criterios se comprueban con comandos `.verify`. Todos cubren comportamiento nuevo. Las pruebas que simulan Docker funcionan sin red y sin iniciar servidores.

| Criterio | Comprobación | Casos |
|---|---|---|
| AC-01 | [Descarga de copias con sesión](CH-019-AC-01.verify) | Copias disponibles, sesión antes de la descarga, token por entrada estándar y contextos de construcción que apuntan a las copias. Comprueba los permisos y las llamadas de los workflows. |
| AC-02 | [Uso del origen cuando falla una copia](CH-019-AC-02.verify) | Copia ausente o rechazada, origen también inaccesible, contexto omitido con advertencia, imagen fuera de la lista con código 2 y ejecución local con `ACT`. |
| AC-03 | [Actualización semanal con fallo parcial](CH-019-AC-03.verify) | Cinco intentos del origen fallido, copia anterior intacta, publicación de las demás copias, diagnóstico con la imagen fallida y ejecución sin sesión. |
| AC-04 | [Detección de imágenes fuera de la lista](CH-019-AC-04.verify) | Acepta el inventario completo. Retira de una lista temporal una imagen que se usa y exige que el diagnóstico la nombre. El análisis de argumentos contempla valores literales, plantillas y variables en línea propia para las opciones de Docker en los auxiliares de pruebas. |

## RED confirmado

Comando ejecutado desde la raíz del worktree

```bash
bash ci/run-verify.sh red . specs/CH-019/*.verify
```

```text
── specs/CH-019/CH-019-AC-01.verify (red)
   │ Falta ci/ci-images.sh para descargar copias con sesión.
OK   [verify] specs/CH-019/CH-019-AC-01.verify (code 1)
── specs/CH-019/CH-019-AC-02.verify (red)
   │ Falta ci/ci-images.sh para usar el origen cuando falla una copia.
OK   [verify] specs/CH-019/CH-019-AC-02.verify (code 1)
── specs/CH-019/CH-019-AC-03.verify (red)
   │ Falta ci/ci-images.sh para actualizar las copias.
OK   [verify] specs/CH-019/CH-019-AC-03.verify (code 1)
── specs/CH-019/CH-019-AC-04.verify (red)
   │ Falta ci/ci-images.txt, la lista de copias de la CI.
OK   [verify] specs/CH-019/CH-019-AC-04.verify (code 1)
AES verify (red): OK
```

## Supuestos que requieren decisión

El orquestador aceptó ambos supuestos internos.

- **Interno, AC-04.** La inspección estática cubre las declaraciones YAML y las referencias literales a imágenes que usa el repositorio. La demo comprueba las descargas autenticadas en una ejecución real de GitHub.
- **Interno, AC-03.** La comprobación del cron reconoce una hora y un día semanal explícitos. La prueba admite cualquier hora y día de ejecución dentro de ese formato.
