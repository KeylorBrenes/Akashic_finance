# TASK-001 — El paso `shot` guarda una imagen de la ventana

- **Chore:** CH-020
- **Track:** T1
- **Estado:** Ready
- **Agente asignado:** programador
- **Nivel de modelo:** estándar
- **Datos que ve el rol:** solo código
- **Depende de:** none (el PR se abre con `spec/CH-020-ci` ya integrado: sin el dibujo por software, la CI no puede pasar AC-01 y AC-02)
- **Riesgo:** Bajo
- **Ciclos FAIL acumulados:** 0

## Objetivo y resultado esperado
`shot <nombre>` guarda `<nombre>.png`, la ventana real dibujada sin pantalla, y responde con su ruta. Si no se puede dibujar, falla y lo dice.

## Alcance
- Abrir la ventana del driver sobre `HeadlessAppContext`, con las fuentes del sistema y el dibujo de la plataforma.
- Guardar la imagen en `shot`, junto al archivo de textos de hoy.
- Tamaño por defecto 1280 × 800, a escala 1.

## Fuera de alcance
- `finanzas-ui`, `akashic-ui` y `akashic-desktop`: no cambia ninguna vista.
- La gramática de pasos (`step.rs`) y el código de salida (`main.rs`), que ya cumplen el contrato.
- Comparar imágenes.

## Criterios que pone en verde
Todos: es la última tarea, sin `.criteria`.

## Superficie de cambio
`specs/CH-020/TASK-001.scope`.

## Restricciones y permisos
Sin dependencias nuevas: `capture_screenshot` devuelve un `RgbaImage` y su método `save` escribe el PNG sin declarar la crate `image`. Si no compilara así, reporta BLOCKED.

## Nota de diseño
### Piezas
| Pieza (`crates/finanzas-ui-driver/src/`) | Nueva o existente | Responsabilidad |
|---|---|---|
| `window.rs`, tipo `HeadlessWindow` | nueva | La ventana sin pantalla: abrirla con un tamaño, actualizarla, avanzar su reloj y dibujarla |
| `runner.rs`, `Runner` | existente | Ejecutar los pasos; su campo `window` pasa a `Option<HeadlessWindow>` |
| `runner.rs`, `shot` | existente | Escribir los dos archivos y devolver la ruta de la imagen |
| `cli.rs`, `Cli::parse` | existente | El ancho por defecto pasa de 1024 a 1280 |

### `HeadlessWindow`
- Contiene el `HeadlessAppContext`, el `AnyWindowHandle` y la causa por la que no hay dibujo, si la hay.
- Se construye con `HeadlessAppContext::with_platform(current_platform(true).text_system(), Arc::new(()), …)`, de `gpui_kit::platform`.
- La fábrica de dibujo llama a `current_headless_renderer()`. **Nunca devuelve error:** la biblioteca no abriría la ventana, y los demás pasos deben funcionar sin dibujo. Con `Err(e)` guarda la causa y devuelve `Ok(None)`. Con `Ok(None)` (Windows) la causa es `esta plataforma no dibuja sin una ventana`.
- Tras abrir, fija la escala en 1 con `simulate_window_scale_factor_change` (la de prueba es 2).
- La captura devuelve la imagen o un error con el texto `no se pudo dibujar la ventana: <causa>`; también si falla el dibujo mismo (por ejemplo, un ancho mayor que el que admite la GPU).

### Patrón
Ninguno. Un tipo concreto que reemplaza a `VisualTestContext`, porque este no admite un dibujo.

### Orden dentro de `shot`
1. Borrar `<nombre>.png` si existe; que no exista no es un error, cualquier otra causa sí.
2. Escribir `<nombre>.txt`, como hoy.
3. Capturar y guardar `<nombre>.png`.

El cuadro que se captura es el que `visible` acaba de dibujar en el mismo paso, tras `run_until_parked`: por eso la imagen y los textos son del mismo momento. No se agrega otra espera.

### Qué no se hace
- No se crea un trait ni un modo «con dibujo / sin dibujo» elegible por argumento: hay una sola forma de abrir la ventana.
- No se retira el archivo de textos (D-05).
- No se prepara el dibujo solo cuando hay un `shot`: con `--interactive` no se sabe antes, y el costo medido es de décimas de segundo.
- No se agrega un paso para cambiar el tamaño: `--width` ya existe y el alto es el de la aplicación.

### Pruebas que la tarea obliga a cambiar
| Prueba (en la superficie) | Qué cambia |
|---|---|
| `el_estado_no_es_un_control_y_la_captura_conserva_su_id` | La ruta termina en `.png`; el texto se lee del `.txt` que está al lado. Borra los dos archivos |
| `un_control_ausente_o_fuera_de_vista_falla_de_inmediato` | La ventana de `HiddenControl` se abre con `HeadlessWindow` y su tamaño, en lugar de `TestAppContext` |

`tests/acceptance/`: ninguna prueba de otro ítem usa `shot` ni depende del ancho por defecto. Con fuentes reales cambian las medidas del texto; si una prueba existente fallara por eso, reporta BLOCKED con la evidencia en vez de ajustarla.

### Pruebas técnicas
- `HeadlessWindow` abierta con una vista de un solo color y tamaño conocido: la imagen mide lo pedido, a escala 1, y un píxel tiene ese color.
- Un ancho imposible de dibujar da el error `no se pudo dibujar la ventana: …`, y `shot` borra la imagen previa.

## Plan de commits
1. `struct(CH-020): open the driver's window on the headless platform` — `window.rs`, `Runner` y la prueba de `HiddenControl`; sin cambiar lo que hace ningún paso.
2. `feat(CH-020): save an image of the window in the shot step` — tamaño, escala, `shot` y sus pruebas.

## Validación
```
cargo test -p finanzas-ui-driver
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all --check
bash .claude/scripts/aes-lock.sh servers -- npm --prefix tests/acceptance test -- --grep "@CH-020(?![\w-])"
```

## Pruebas de regresión afectadas
Todas las de interfaz usan el driver (EN-001, US-001, US-002, BUG-005, ST-001). No cambian, y se corren todas.

## Presupuesto
- **Producción:** 100 líneas
- **Pruebas:** 80 líneas

## Condición de término
Las validaciones en verde y una captura de Cuentas con una entidad, abierta y mirada, citada en el informe con su ruta.
