# TASK-001 — Las pruebas del cliente no dependen de conexiones ni puertos sueltos

- **Defecto:** BUG-009
- **Track:** T1
- **Estado:** Ready
- **Agente asignado:** programador
- **Nivel de modelo:** estándar
- **Datos que ve el rol:** solo código
- **Depende de:** none
- **Riesgo:** Bajo
- **Ciclos FAIL acumulados:** 0

## Objetivo y resultado esperado
Las pruebas de `finanzas-ui-driver` y de `finanzas-ui::api` pasan siempre, también con la máquina cargada.

## Alcance
Solo código dentro de `#[cfg(test)]`, en los cuatro archivos de la superficie.

## Fuera de alcance
- El producto: `client()`, el pool, los tiempos de espera, los reintentos y `Runner` no cambian.
- `sleep`, repetir pruebas o subir la espera de los pasos: taparían la causa.
- Unificar los servidores falsos de las dos crates.

## Criterios que pone en verde
BUG-009 (es la última y única tarea: sin `.criteria`).

## Superficie de cambio
`specs/BUG-009/TASK-001.scope`.

## Restricciones y permisos
Sin dependencias nuevas.

## Nota de diseño
### Piezas
| Pieza | Nueva o existente | Responsabilidad |
|---|---|---|
| `serve` y `serve_entities` (`runner.rs`) | existentes | Responder también `Connection: close`: el servidor atiende una consulta por conexión y ahora lo avisa, como ya hace el de `api/health.rs` |
| `reintenta_tras_un_puerto_cerrado` (`runner.rs`) | existente, se renombra a `reintenta_tras_un_corte_de_conexion` | Conservar el mismo `TcpListener` de principio a fin |
| `conexion_rechazada` en `api/health.rs`, `api/session.rs` y `api/entities.rs` | existentes | Consultar `http://127.0.0.1:1`, un puerto reservado que el sistema nunca entrega a otra prueba |

### Patrón
En la prueba del driver, un hilo acepta la primera conexión, la suelta sin responder y devuelve el `TcpListener`. La vista muestra «No pude conectar»; después `serve` recibe ese mismo `TcpListener` y «Reintentar» conecta. El puerto nunca queda libre. Las aserciones de hoy se conservan todas.

### Qué no se hace
- No se pide un puerto para soltarlo y usarlo después, en ninguna prueba de estas crates.
- No se crea un ayudante para la dirección cerrada: son tres usos de un literal.

### Pruebas que la tarea obliga a cambiar
Las cuatro de la tabla. Ninguna otra aserción cambia.

### Comportamiento que el verificador comprueba
- `git diff origin/dev` solo toca código dentro de `#[cfg(test)]`.
- Una tanda más larga que la del `.verify`: 300 corridas del binario del driver, 16 a la vez, sin rojos. Antes y después, `ss -tan state time-wait | wc -l`: si pasa de unos 20 000, esperar un minuto, porque se agotan los puertos y fallaría por otra razón (`AddrInUse` al pedir el puerto 0).

## Plan de commits
1. `test(BUG-009): announce the close in the driver's fake servers` — `serve` y `serve_entities`.
2. `test(BUG-009): stop releasing ports the tests still use` — las cuatro pruebas.

## Validación
```
cargo test -p finanzas-ui-driver -p finanzas-ui
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
bash ci/run-verify.sh green . specs/BUG-009/BUG-009.verify
```

## Pruebas de regresión afectadas
Ninguna.

## Presupuesto
- **Producción:** 0 líneas
- **Pruebas:** 30 líneas
