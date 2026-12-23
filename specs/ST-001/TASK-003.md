# TASK-003 — Medidas con nombre y navegación en franja a 760 px

- **Lote:** ST-001 (BUG-006)
- **Track:** T1
- **Estado:** Ready
- **Agente asignado:** programador
- **Nivel de modelo:** estándar
- **Datos que ve el rol:** solo código
- **Depende de:** TASK-001, TASK-002, TASK-004
- **Riesgo:** Bajo
- **Ciclos FAIL acumulados:** 0

## Objetivo y resultado esperado
Con la ventana a 760 px o menos, la navegación es una franja arriba y el contenido usa todo el ancho. Ninguna vista de `finanzas-ui` escribe una medida a mano.

## Alcance
- Constantes de medida en `akashic-ui/src/metrics.rs` y su uso en las vistas.
- La franja en `shell.rs`.
- La columna del nombre de la tabla de entidades no pasa de la mitad de la fila.

## Fuera de alcance
- Con más de 760 px no cambia ningún valor ni color.
- La barra de 190 px hasta 1150 px, las columnas apiladas a 990 px y los márgenes menores del contenido a 760 px.
- Un ancho mínimo de ventana, tipografías, iconos y logotipo.
- Mover los botones a `akashic-ui` (CH-001).

## Criterios que pone en verde
BUG-006. Es la última tarea: sin `.criteria`, corre el lote entero.

## Superficie de cambio
`specs/ST-001/TASK-003.scope`.

## Restricciones y permisos
Sin dependencias nuevas: `serde_json` ya está en las pruebas de `akashic-ui`. Referencia aprobada: `docs/design/GUIA-GPUI.md`, punto 5, y las reglas `@media(max-width:760px)` de `/run/media/phaethon/ADATA/Proyectos/Akashic/Akashic_finance/context/akashic-design-system/Akashic.html`.

## Nota de diseño
### Piezas
| Constante de `metrics.rs` | Valor | Origen |
|---|---|---|
| `SIDEBAR_WIDTH` | 216 | token `desktop.sidebar` |
| `NARROW_WINDOW` | 760 | token `desktop.breakpoints`, el último |
| `SECTION_SIZE` | 27 | token `typography.section` |
| `SUBHEADING_SIZE` | 22 | token `typography.subheading` |
| `BODY_SIZE` | 17 | token `typography.body` |
| `CONTROL_SIZE` | 14 | token `typography.control` |
| `BRAND_SIZE` | 24 | sin token: el valor de hoy (D-04) |
| `CONTROL_HEIGHT` | 40 | sin token: el prototipo, `button{min-height:40px}` |
| `FORM_WIDTH` | 480 | sin token: el valor de hoy (D-04) |
| `NAME_COLUMN` | 220 | sin token: el valor de hoy (D-04) |

Las vistas las usan en lugar del número. El encabezado de la tabla usa `CONTROL_SIZE`, que vale lo mismo que hoy.

### Patrón
Ninguno. `Shell::render` lee `window.viewport_size().width` y elige entre barra y franja: `<= NARROW_WINDOW` es franja. Los dos ítems del menú se construyen una sola vez, con los mismos ids, foco, estilos y orden de Tab; solo cambia lo que los contiene.

| | Más de 760 px (como hoy) | 760 px o menos |
|---|---|---|
| Raíz | fila | columna |
| Navegación | barra de `SIDEBAR_WIDTH`, alto completo, borde derecho | franja de ancho completo que no se encoge, relleno `SPACING[0]`, borde inferior, mismo fondo |
| Ítems | en columna | en fila, separados `SPACING[1]` |
| Marca «AKASHIC» | sí | no |
| Contenido | el resto del ancho | todo el ancho y el resto del alto |

En la tabla, la columna del nombre mantiene `NAME_COLUMN` con un máximo de la mitad de la fila (`relative(0.5)`), para que a 360 px los remitentes tengan espacio. Con más de 760 px la mitad de la fila siempre supera 220 px, así que ahí no cambia nada.

### Qué no se hace
- No se guarda el ancho en el estado del Shell ni se observa el cambio de tamaño: GPUI vuelve a dibujar la ventana al cambiar de tamaño.
- No se crea un componente de navegación ni una capa de diseño adaptable: hay un solo corte.
- No se leen los tokens del JSON al ejecutar: una prueba compara las constantes con él, como ya hace `theme.rs`.

### Comportamiento dinámico
| Transición | Foco | Anuncio | Anillo de foco |
|---|---|---|---|
| La ventana cruza los 760 px, en cualquier sentido | no se mueve | nada | el que ya había |

### Pruebas técnicas
- `metrics.rs`: las seis constantes con token coinciden con `docs/design/tokens/akashic-tokens.json`.
- `shell.rs`: a 760 px no está «AKASHIC», los dos ítems comparten la misma altura en pantalla y el contenido empieza en el borde izquierdo; a 761 px está «AKASHIC» y el contenido empieza después de la barra.
- `shell.rs`: con el foco en `nav-cuentas`, pasar de 1024 a 360 px y volver no lo mueve, y Tab recorre los mismos controles.
- `cuentas/view.rs`: a 360 px, dentro del Shell, el nombre y el remitente de una entidad se ven sin salirse de la ventana.

### Pruebas que la tarea obliga a cambiar
Ninguna. TASK-001 ya independizó de la barra la prueba del driver que usaba 240 px.

## Plan de commits
1. `struct(ST-001): name the desktop measures in akashic-ui` — constantes, su prueba y su uso.
2. `fix(ST-001): turn the navigation into a top strip in narrow windows` — franja, columna y sus pruebas.

## Validación
```
cargo test -p akashic-ui -p finanzas-ui -p finanzas-ui-driver
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
bash specs/ST-001/BUG-006.verify
bash .claude/scripts/aes-lock.sh servers -- npm --prefix tests/acceptance test -- --grep "@ST-001(?![\w-])"
```

## Pruebas de regresión afectadas
`US-002.spec.ts` y `BUG-005.spec.ts` usan el ancho de fábrica del driver, 1024 px, y no cambian.

## Presupuesto
- **Producción:** 80 líneas
- **Pruebas:** 110 líneas
