# ST-001 — plan técnico

## Contrato
`POST /api/entities` con datos no válidos sigue dando `422`, `application/problem+json`, con los mismos `type`, `title`, `status` y `detail`, y agrega `field`:

| Caso | `field` |
|---|---|
| nombre vacío, de solo espacios o con un carácter NUL | `"name"` |
| sin remitentes, remitente vacío, dirección inválida o repetida | `"senders"` |

Con el nombre y los remitentes mal a la vez, se informa el nombre primero, como hoy. Los demás errores (400, 401, 404, 405, 409, 503) no llevan `field`: el dato no aparece, ni siquiera como `null`.

## Quién comprueba cada parte
| Defecto | Aceptación (`tests/acceptance/ST-001.spec.ts`, tags `@ST-001` y `@BUG-NNN`) | `.verify` (segundos, sin compilar) | Pruebas técnicas (programador) |
|---|---|---|---|
| BUG-006 | Cliente a 360 px y a 760 px, con la base vacía: tras `goto cuentas` se lee «Todavía no hay entidades.», no aparece «AKASHIC», y `click agregar-entidad` muestra «Nueva entidad». A 761 px sí aparece «AKASHIC» (en la misma prueba, después de lo que hoy falla) | `BUG-006.verify`: en el código de producción de `crates/finanzas-ui/src` (antes de `#[cfg(test)]`) no hay ningún `px(<número distinto de cero>)` | Franja y barra en sus bordes, 760 y 761 px |
| BUG-007 | Por la API: `field` en cada caso de la tabla, y ausente en un 409 | `BUG-007.verify`: en el código de producción de `crates/finanzas-ui/src`, todo `cx.focus_handle()` lleva `.tab_stop(true)`, y `cuentas/state.rs` no compara el texto de `detail` ni usa `NAME_REQUIRED` | Recorrido con Tab en Inicio y foco según `field` con un `detail` cualquiera |
| BUG-008 | `goto cuentas`, `click nav-inicio` y se lee «Conectado a la API»; y lo mismo por su texto, `click Inicio` | — | Ids y textos sin lista |
| BUG-010 | Con el paso `press <tecla>` del driver (hoy responde «control o tecla no disponible»). Sin servicio, el foco empieza en «Reintentar»: `press tab` dos veces y `press enter` abre Cuentas; `press shift-tab` y `press enter` también; `press tab` tres veces vuelve a «Reintentar», y con el servicio ya iniciado `press enter` conecta. En el alta: tras llenar «Remitentes», `press tab` y `press enter` guardan la entidad con la dirección tal como se escribió | — | Recorridos completos pulsando la tecla |

`servicio.abrirCliente` (`tests/acceptance/support/fixture.ts`) no permite elegir el ancho: QA le agrega un parámetro opcional, que llega al driver como `--width <n> --interactive`. Sin él, todo queda igual.

## Corte
Un corte por superficie; el detalle va en cada tarea.
