# NeiFinance — Inversiones y ahorros (diseño)

> Estado: aprobado por el autor en conversación (2026-12-09). Siguiente
> paso: revisión de constructor (`builder-check`) y, tras incorporar sus
> resoluciones, plan de implementación (`superpowers:writing-plans`).
> Rige [`AGENTS.md`](../../../AGENTS.md) completo (céntimos enteros, core
> único, devcontainer Podman, sin toolchain en el host, UI sin cookies,
> oscuro automático). Este documento decide solo lo nuevo.

## Intención

Una pestaña nueva donde el autor ve, de un vistazo y sin registro mensual,
cuánto dinero tiene guardado o invertido en total, dónde lo tiene y en qué
porcentajes se reparte su cartera. Es un **apunte fijo editable**: no hay
historial ni movimientos; cuando cambia un importe se edita ahí mismo (o lo
mete el agente vía MCP) y los porcentajes se recalculan solos.

## Decisiones (del autor)

- **Dos bloques:** «Ahorros / fondo de emergencia» y «Cartera». El total
  general suma ambos.
- **Cada partida lleva dos campos de texto + importe:** entidad y concepto.
  Ejemplo del autor: entidad «MyInvestor», concepto «MSCI World», 300 €.
  La misma estructura vale en los dos bloques; lo único que cambia es el
  bloque al que pertenece cada partida.
- **Porcentajes automáticos:** cada partida muestra su % sobre el total
  general y su % dentro de su propio bloque (en Cartera, el % que ocupa cada
  cosa dentro de la cartera). Con total 0, los % se muestran 0,0 %.
- **Edición en la propia pestaña:** añadir, editar y borrar partidas desde
  la UI, igual que los conceptos en Presupuesto.
- **El agente entra y lee igual que en el resto de la app:** herramientas
  MCP tipadas para listar, añadir, editar y borrar; nunca SQL directo.
- **Capturas de verificación solo de la ventana de la app**, nunca del
  escritorio completo (instrucción del autor, 2026-12-09).

## Fuera de alcance (explícito)

- Precios en vivo, sincronización con bancos/brókers, histórico de valores
  o snapshots por fecha, rentabilidad, gráficos de evolución.
- Clasificación por tipo de activo más allá del texto libre de concepto:
  si el autor quiere agrupar «indexados», lo escribe en el concepto.
- Papelera/deshacer para borrados de partidas (el borrado sigue el patrón
  de confirmación habitual de la UI).

## Modelo de datos

Tabla nueva `portfolio_items` en la misma SQLite, creada con el resto del
esquema en `open_db` (`CREATE TABLE IF NOT EXISTS`, sin migración):

| Columna | Tipo | Notas |
|---|---|---|
| `id` | INTEGER PK AUTOINCREMENT | Sin huella: es una lista editable, no un registro deducible |
| `section` | TEXT CHECK IN (`savings`, `investments`) | `savings` = Ahorros/fondo de emergencia; `investments` = Cartera |
| `entity` | TEXT NOT NULL | Dónde (ej.: «MyInvestor») |
| `concept` | TEXT NOT NULL | Qué (ej.: «MSCI World») |
| `amount_cents` | INTEGER CHECK > 0 | Céntimos enteros, regla dura nº 1 |

## API pública de core (nueva)

- `PortfolioItem { id, section, entity, concept, amount_cents }`
- `PortfolioView { total_cents, savings_cents, investments_cents, items }`
  (items ordenados por `id` ASC; la UI agrupa por sección)
- `validate_portfolio_item(section, entity, concept, amount_cents)`:
  sección fuera de (`savings`, `investments`), entidad/concepto vacíos tras
  trim, o `amount_cents <= 0` ⇒ error. Las cadenas se guardan recortadas.
- `add_portfolio_item(&Connection, section, entity, concept, amount_cents) -> Result<PortfolioItem>`
- `update_portfolio_item(&Connection, id, section, entity, concept, amount_cents) -> Result<PortfolioItem>`
  (error legible si el id no existe; cambiar de sección = mover de bloque)
- `delete_portfolio_item(&Connection, id) -> Result<PortfolioItem>` (el borrado)
- `portfolio_view(&Connection) -> Result<PortfolioView>` (totales = SUM por bloque)

Los porcentajes son presentación: los deriva la UI desde los céntimos
enteros (nunca viajan a la DB ni al core como floats).

## Contrato MCP (4 herramientas nuevas: 17 → 21)

| Herramienta | Entrada | Salida |
|---|---|---|
| `list_portfolio` | — | JSON `{totalCents, savingsCents, investmentsCents, items[{id, section, entity, concept, amountCents}]}` |
| `add_portfolio_item` | `{section: "savings\|investments", entity, concept, amount: "300,00"}` | JSON `{"id": N}` |
| `update_portfolio_item` | `{id, section, entity, concept, amount}` | JSON de la partida actualizada |
| `delete_portfolio_item` | `{id}` | JSON de la partida borrada |

Mismo patrón que el resto: la capa MCP valida (sección, textos no vacíos,
`parse_amount_to_cents`) **antes** de abrir la DB; importe inválido ⇒ error
de herramienta sin escribir. Los comandos Tauri espejan estas cuatro.

Al implementar: actualizar la tabla de contrato y el recuento de
herramientas en `AGENTS.md` y las aserciones de `scripts/mcp-smoke.sh`
(que fija la lista exacta) en el mismo commit.

## UI (pestaña «Inversiones», entre Presupuesto y Equivalencias)

Siguiendo el sistema vigente (sección en rejilla con hueco de 24px, paneles,
`DESIGN.md`/`PRODUCT.md`, oscuro automático, datos solo vía `textContent`):

- Panel titular con el **total general** en grande y, debajo, el reparto
  por bloque (cuánto va a Ahorros y cuánto a Cartera, con su % del total).
- Panel por bloque con su **subtotal**; dentro, las partidas en filas:
  «entidad — concepto», importe, % del total, % del bloque y una barrita
  proporcional al subtotal del bloque (decisión del constructor, ver abajo).
- Alta dentro de cada bloque (entidad, concepto, importe); edición inline
  de la fila (incluido mover de bloque cambiando la sección); borrado con
  el patrón de confirmación habitual.
- Bloque vacío ⇒ «Nada apuntado en este bloque todavía.»
- El polling de frescura respeta la edición en curso en esta pestaña igual
  que en el resto (gate de repintado con foco/sucio).

La skill `impeccable` se aplica al diseñar/revisar esta pestaña nueva
cuando haga falta (el autor lo pidió expresamente).

## Decisiones del constructor (resueltas aquí, revisables por el autor)

- **Nombres:** tabla `portfolio_items`, tipos core `PortfolioItem`/
  `PortfolioView`, sección en API/DB en inglés (`savings`/`investments`)
  como el resto de secciones del presupuesto; etiquetas en español solo
  en la UI.
- **Orden:** por inserción (`id` ASC), estable al editar; no se reordena
  por importe.
- **Barrita por fila:** sí, proporcional al subtotal de su bloque; es solo
  visual y no añade datos. Si estorba, se quita sin tocar el modelo.
- **Sin undo en borrado:** fuera de alcance; el borrado pide confirmación
  en la UI como el resto de acciones destructivas de conceptos.

## Verificación prevista

- Core (devcontainer): tests en DB en memoria — alta/listado con totales
  por bloque, edición moviendo de bloque, borrado, y validación que rechaza
  sección inválida, entidad/concepto vacíos e importe ≤ 0 sin escribir.
- Contrato MCP: las 4 herramientas nuevas (forma + inválidos sin escribir).
- UI: `node --test tests/` con aserciones de forma de los invokes nuevos.
- Smoke MCP actualizado a 21 herramientas; Flatpak reconstruido y
  reinstalado con captura **solo de la ventana** de la app, limpieza de
  filas de prueba y DB del autor intacta.
