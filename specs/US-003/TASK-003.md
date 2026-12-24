# US-003 / TASK-003 — Registrar una cuenta desde el escritorio

- **Depends on:** TASK-002
- **Track:** T2
- **Nivel de modelo:** estándar
- **Production budget:** 300
- **Test budget:** 280
- **Datos del rol:** entidades y cuentas sintéticas en servidores falsos.

Contrato: `plan.md` («Contrato de escritorio y driver»); mensajes y decisiones: `US-003.md`.

## Piezas

| Pieza | Nueva o existente | Responsabilidad |
|---|---|---|
| `finanzas-ui/src/api/accounts.rs`: `create` | existente | Enviar el alta y clasificar la respuesta |
| `finanzas-ui/src/api/entities.rs`: `ApiError::Conflict(String, Option<String>)` | existente | Llevar el `field` del 409 |
| `finanzas-ui/src/cuentas/account_form.rs`: `AccountForm` | nueva | Campos, foco y dibujo del formulario de cuenta |
| `finanzas-ui/src/cuentas/form.rs` | existente | Compartir `field`, `button`, `ink` y `accessibility`, y las teclas Tab dentro de un campo |
| `finanzas-ui/src/cuentas/state.rs` | existente | `Submission::finish` para cualquier resultado; de `ApiError` a mensaje y campo de cuenta; `Book::add_account` |
| `finanzas-ui/src/cuentas/texts.rs` | existente | Textos del formulario y del aviso |
| `finanzas-ui/src/cuentas/view.rs` | existente | Qué formulario está abierto, y el envío |
| `akashic-ui/src/selector.rs`: `option` | existente | El detalle de cada opción pasa a ser también su descripción accesible (`aria_description`) |
| `finanzas-ui/src/cuentas/table.rs`: `SHARES` | existente | Más ancho para «Entidad» |

**Ajustes de la verificación de TASK-002** (PR #106):
- **Opciones homónimas:** un lector de pantalla debe distinguir dos entidades con el mismo nombre (D-09). El nombre accesible no cambia; los remitentes van en la descripción.
- **Opción activa (F-4):** una prueba fija que solo la opción del cursor es la descendiente activa. Si las herramientas de prueba de `gpui-kit` no lo exponen, se dice en el informe y no se inventa otra vía.
- **Columna «Entidad» (F-2):** una palabra de 11 letras, como «Cooperativa», no se parte a 1280 px. El ancho sale de Tipo, Moneda y Últimos 4, cuyos encabezados siguen en una línea; los siete siguen sumando 1. Una prueba lo fija. Las cinco cuentas de `caben_cinco_cuentas_largas…` siguen cabiendo.

**Un formulario a la vez.** La vista tiene `Option<Form>`, con `enum Form { Entity(EntityForm), Account(AccountForm) }`. No hay dos `Option` ni un trait de formulario.

**Formulario.** Entidad, Alias y Buzón a todo el ancho; Tipo, Moneda y Últimos 4 en una fila: Tipo ocupa lo que sobra, y Moneda y Últimos 4 el 26 % cada uno. Ancho máximo `FORM_WIDTH`. Etiquetas: «Entidad», «Alias», «Tipo», «Moneda», «Últimos 4» y «Buzón (opcional)». Título «Nueva cuenta». Las opciones de entidad llevan el id como valor, el nombre como etiqueta y los remitentes unidos por «, » como detalle.

**Envío.** El cliente manda lo escrito sin validar ni recortar: la API es la autoridad. Una lista sin elegir se manda como cadena vacía; `last4` y `mailbox` se mandan siempre como cadena. El foco sale de `field` (`entity_id`, `alias`, `kind`, `currency`, `last4`, `mailbox`); sin `field` o con uno desconocido, va a «Guardar». Nunca se compara el texto del mensaje.

## Interacción

| Transición | Foco | Anuncio (región `cuenta-estado`, montada desde que abre el formulario) |
|---|---|---|
| «Agregar cuenta» | `cuenta-entidad`, lista cerrada | — |
| Tab | Entidad, Alias, Tipo, Moneda, Últimos 4, Buzón, Guardar, Cancelar; Mayús+Tab al revés | — |
| Guardar | No se mueve | «Guardando…». Sin segundo envío ni cancelación mientras tanto |
| 422 o 409 | El campo de `field` | El `detail` de la API |
| Red, 5xx, 401 o un 201 ilegible | `guardar-cuenta` | «No pude guardar la cuenta. Intentá de nuevo.»; los de token conservan su texto |
| Éxito | `agregar-cuenta` | «Cuenta registrada: <alias>» en `entidades-aviso`; la fila aparece sin volver a consultar |
| Cancelar | `agregar-cuenta` | Sin aviso |

Todo error conserva los seis datos, incluidas las tres elecciones. El anillo de foco es el de los campos de US-002.

**Botones del listado.** Sin entidades: solo `agregar-entidad`, primario. Con entidades: `agregar-cuenta` primario y, después, `agregar-entidad` secundario. Los dos caben en una ventana de 360 px (bajan de línea). Al cerrar el formulario de entidad, el foco vuelve a `agregar-entidad`, como hoy.

Si se registra una entidad con el listado cargado, la siguiente «Agregar cuenta» ya la ofrece.

## Lo que no se hace

- No se generaliza un formulario por configuración: dos formularios con campos distintos.
- No se validan datos en el cliente ni se limita lo que se escribe en «Últimos 4».
- No se elige sola la única entidad: cada elección es del dueño.
- No hay diálogo (D-02), ni desplazamiento vertical (BUG-011), ni reintento automático.
- No cambia el formulario de entidad.

## Pruebas técnicas

- Estado: tabla de `ApiError` y `field` → mensaje y campo; el 409 de entidades sin `field` sigue en «Remitentes».
- `create`: cuerpo enviado (vacíos incluidos) y cada respuesta: 201, 201 ilegible, 401, 409 y 422 con `field`, 503.
- Vista, con teclas reales sobre `shell::root`:
  - recorrido completo con Tab y Mayús+Tab, y alta completa solo con teclado;
  - 422, 409 y 503 conservan las tres elecciones y los tres textos, y dejan el foco donde dice la tabla;
  - doble envío y Cancelar durante el guardado;
  - éxito: aviso, fila y foco;
  - `guardar-cuenta` visible con un mensaje de error a 1280 × 800.

## Pruebas existentes que cambian

| Prueba | Qué cambia |
|---|---|
| `shell.rs`: `recorrido de Tab` con listado `[]` | No cambia: sin entidades solo hay `agregar-entidad` |
| `cuentas/state.rs`: `transiciones_del_envio` | `Conflict` lleva un `None` más |
| `cuentas/view.rs` y `api/entities.rs`: las que construyen `Conflict` | Igual |

## Plan de commits

0. `fix(US-003)`: los ajustes de la verificación de TASK-002, con sus pruebas (≈ 5).

1. `struct(US-003): compartir los campos y el envío entre formularios`
2. `feat(US-003): enviar el alta de una cuenta` — `create`, estado, textos y pruebas (≈ 90).
3. `feat(US-003): formulario para agregar una cuenta` — `AccountForm`, vista y pruebas (≈ 190).

## Validación

```
cargo test -p finanzas-ui
bash .claude/scripts/aes-lock.sh servers -- npm --prefix tests/acceptance test -- --grep "@(US-003|US-002|ST-001)(?![\w-])"
bash ci/validate.sh
```
