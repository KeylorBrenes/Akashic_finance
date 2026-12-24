# CH-020 — plan de pruebas de aceptación

Pruebas en `tests/acceptance/CH-020.spec.ts` (4). Cada una usa su propio `TMPDIR`. No hay pruebas de caracterización ni `.verify`.

## Qué comprueba cada prueba
| Criterio | Prueba | Casos negativos y de borde |
|---|---|---|
| AC-01 | Capturas en Inicio y en Cuentas | Ruta `.png`, 1280 × 800, opaca, sin rojo y azul invertidos (tokens `side` y `paper` de Rosa de té). Inicio ≠ Cuentas, y la vuelta a Inicio es igual a la primera. El `.txt` sigue al lado (D-05). Sin pasos fallidos, sale con 0 |
| AC-01 | Alta y nombre repetido | Repetir un nombre deja la última pantalla. La captura cambia al escribir en un campo: es lo único que comprueba lo escrito, porque `expect` solo lee los textos de la pantalla y no el contenido de un campo |
| AC-02 | `--width` 640 y 1600 | Por debajo y por encima del ancho por defecto, con 800 de alto. El borde derecho tiene el color `paper`. Sin servicio |
| AC-03 | Máquina que no puede dibujar | Imagen previa borrada, el otro archivo intacto, `FAIL` con causa no vacía, los pasos posteriores dan `ok`, sale con 1 |

## Apoyo compartido
- `support/fixture.ts`: añade `carpetaTemporal` y `lanzarCliente` (línea de respuesta completa, código de salida, entorno extra). `abrirCliente` lo usa, su `paso` ahora devuelve la línea y cada cliente recibe su `TMPDIR`. No se cambió ninguna aserción de otros ítems.
- `support/png.ts` (nuevo): lector de PNG de 8 bits con `node:zlib`, sin dependencias nuevas. Da los mismos píxeles que PIL en tres PNG reales del diseño.

## RED confirmado
Contra los binarios de `target/debug` del checkout principal (`CARGO_TARGET_DIR`), con `AES_RED=1 AES_EXPECT_TIMEOUT=3000`.

```
Item: @CH-020 | tests found: 4 | run: 4
  - [failed] AC-01 Al tomar capturas en Inicio y en Cuentas obtengo un PNG de 1280 × 800 de la pantalla de ese momento  →  Error: expect(received).toBe(expected) // Object.is equality
  - [failed] AC-01 La captura cambia cuando escribo en el alta, y al repetir un nombre queda la última pantalla  →  Error: expect(received).toBe(expected) // Object.is equality
  - [failed] AC-02 Con --width 640 y 1600 la captura tiene ese ancho, 800 de alto y la interfaz llega al borde derecho  →  Error: expect(received).toBe(expected) // Object.is equality
  - [failed] AC-03 En una máquina que no puede dibujar, la captura falla sin dejar la imagen anterior y los demás pasos siguen  →  Error: expect(received).toMatch(expected)

| Criterion | Test | Result against the base | First line of the failure |
|---|---|---|---|
| AC-01 | AC-01 Al tomar capturas en Inicio y en Cuentas obtengo un PNG de 1280 × 800 de la pantalla de ese momento | failed | Error: expect(received).toBe(expected) // Object.is equality |
| AC-01 | AC-01 La captura cambia cuando escribo en el alta, y al repetir un nombre queda la última pantalla | failed | Error: expect(received).toBe(expected) // Object.is equality |
| AC-02 | AC-02 Con --width 640 y 1600 la captura tiene ese ancho, 800 de alto y la interfaz llega al borde derecho | failed | Error: expect(received).toBe(expected) // Object.is equality |
| AC-03 | AC-03 En una máquina que no puede dibujar, la captura falla sin dejar la imagen anterior y los demás pasos siguen | failed | Error: expect(received).toMatch(expected) |

Traceability OK: 4 tests, all with a criterion from specs/CH-020/CH-020.md.
RED confirmed: the 4 tests of @CH-020 ran and failed. Check above that each one fails for the expected reason.
```

Motivo de cada fallo (del informe de Playwright, rutas abreviadas):

```
AC-01  Expected: "ok shot a …/a.png"                Received: "ok shot a …/a.txt"
AC-01  Expected: "ok shot vista …/vista.png"        Received: "ok shot vista …/vista.txt"
AC-02  Expected: "ok shot ancho-640 …/ancho-640.png"  Received: "ok shot ancho-640 …/ancho-640.txt"
AC-03  Expected pattern: /^FAIL shot p: no se pudo dibujar la ventana: \S/  Received: "ok shot p …/p.txt"
```

Como el fixture compartido cambió, se corrió la regresión de EN-001, US-001, US-002, ST-001, BUG-001 y BUG-005: `47 passed (3.7s)`.

Las aserciones sobre la imagen (tamaño, colores, diferencias) quedan después del primer fallo: solo se ejercitan en GREEN.

## Corrección de una prueba y GREEN
La prueba del alta tenía un `expect` del nombre recién escrito en `entidad-nombre`. No podía pasar nunca: la biblioteca de interfaz no registra lo que se escribe dentro de un campo (`FAIL expect "Banco Zeta": se agotó la espera`, en `dev` sin cambios en el driver). El RED no lo mostró porque la prueba fallaba antes, en la primera captura. Se quitó ese paso y no se agregó otra espera: `fill` ya espera a que la interfaz se asiente. Los demás `expect` de las 4 pruebas buscan textos fijos de la pantalla. El RED de arriba se volvió a correr después del cambio, con el mismo resultado.

Contra la implementación de TASK-001 (su `target` en `CARGO_TARGET_DIR`), con `--repeat-each=5`: `20 passed (7.3s)`. Con esto S-01 y S-02 quedan comprobadas contra el producto en Linux.

## Suposiciones que necesitan decisión
Ninguna es visible para el usuario del producto.

| # | Tipo | Suposición | Opción propuesta |
|---|---|---|---|
| S-01 | interna | La esquina inferior izquierda con 1280 px es la barra lateral (`side`, `#f7dfe4`) y la inferior derecha, en los tres anchos, es fondo liso (`paper`, `#fff9f5`); tolerancia de 2 por canal. Comprobado en GREEN | Aceptar |
| S-02 | interna | La misma pantalla dibujada dos veces da los mismos píxeles | Aceptar: sin eso no se puede afirmar qué pantalla muestra la captura |
| S-03 | interna | Las pruebas de imagen (AC-01 y AC-02) se omiten en Windows, donde aplica AC-03 (fuera de alcance de la historia). La simulación de AC-03 es la de Linux | Aceptar |
| S-04 | interna | Si el dibujo falla, el contrato no dice qué pasa con `<nombre>.txt`: no se comprueba | Aceptar |

Requisito para la CI: AC-01 y AC-02 necesitan el dibujo por software de Mesa (`spec/CH-020-ci`).
