# CH-020 — plan técnico

## Contrato
El driver es `target/debug/finanzas-ui-driver`. Recibe `[--width <n>] <pasos…>` o `[--width <n>] --interactive` (un paso por línea en la entrada estándar). Escribe una línea por paso:

| Caso de `shot <nombre>` | Línea | Archivos |
|---|---|---|
| Se pudo dibujar | `ok shot <nombre> <ruta absoluta>/<nombre>.png` | la imagen y, a su lado, `<nombre>.txt` con los textos, como hoy |
| No se pudo dibujar | `FAIL shot <nombre>: no se pudo dibujar la ventana: <causa>` | no queda ningún `<nombre>.png` anterior |

- **Imagen:** PNG de `<ancho> × 800` píxeles, a escala 1. Ancho por defecto: 1280.
- **Código de salida:** 1 si algún paso falló; 0 si no. Con pasos por argumento se detiene en el primer fallo; con `--interactive` sigue y sale con 1 al cerrar la entrada.
- **Carpeta:** la de hoy, `finanzas-ui-driver` dentro de la carpeta temporal del sistema (`TMPDIR` la cambia).
- **Máquina sin dibujo:** en Linux se simula con `VK_DRIVER_FILES=/nonexistent` y `__EGL_VENDOR_LIBRARY_FILENAMES=/nonexistent` en el entorno del driver.
- `aes-probe.sh ui` no cambia: entrega los pasos y devuelve el código del driver.

## Quién comprueba cada parte
| Criterio | Aceptación (`tests/acceptance/CH-020.spec.ts`) | Pruebas técnicas (programador) |
|---|---|---|
| AC-01 | Con el servicio real y una entidad: `shot` en Inicio y en Cuentas. Las dos rutas terminan en `.png`, empiezan con la firma PNG y miden 1280 × 800; las imágenes son distintas entre sí y ninguna es de un solo color | Tamaño, y un píxel de fondo conocido |
| AC-02 | `--width 640`: 640 × 800 | — |
| AC-03 | Sin dibujo y con una imagen previa del mismo nombre: `goto` y `expect` dan `ok`, `shot` da `FAIL` con el mensaje, el código es 1 y la imagen previa ya no está | — |

La carpeta temporal es compartida: cada prueba usa su propio `TMPDIR`. Para leer la línea completa de `shot`, QA amplía `servicio.abrirCliente` o lanza el driver con un ayudante en `support/`; las llamadas existentes no cambian.

## Tareas
| ID | Resultado | Criterios | Depende de | Producción | Superficie |
|---|---|---|---|---|---|
| TASK-001 | El paso `shot` guarda la imagen | todos | `spec/CH-020-ci` integrado | 70 | `crates/finanzas-ui-driver/src/**` |

## Cambio del arnés
| Criterio | Archivos | PR |
|---|---|---|
| Requisito de AC-01 y AC-02 en la CI | `.github/actions/aes-stack/action.yml`: el dibujo por software de Mesa (`mesa-vulkan-drivers`) | `spec/CH-020-ci`, entre este PR y la tarea |

## Riesgo y comprobaciones independientes
- Señales del diseño (`aes-risk.py`): ninguna, riesgo bajo. Al cambiar código sube a `code`, así que se hacen las tres pasadas independientes antes del RED.
- **Invariante:** la imagen es la del momento del paso. Contraejemplo: devolver la imagen de la pantalla anterior, o una previa del mismo nombre tras un fallo.
- **Frontera (P3):** no aplica. No se escribe ningún lector ni codificador: el PNG lo codifica la biblioteca. Lo confirma el verificador.

## Riesgos técnicos
- El driver pasa a medir los textos con las fuentes reales. Alguna prueba que dependa de la disposición podría cambiar: se corre toda la regresión de interfaz.
- Preparar el dibujo agrega unas décimas de segundo a cada arranque del driver (medido: 0,17 s por software y 0,58 s con GPU).

## Para consolidar al cierre
- Catálogo: el driver usa la plataforma sin ventana con dibujo real.
- ADR-001: la verificación visual pasa del computer use en Windows a `shot`.
