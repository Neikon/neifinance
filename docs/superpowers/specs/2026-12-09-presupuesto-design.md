# NeiFinance — Presupuesto mensual (diseño)

> Estado: aprobado por el autor en conversación (2026-12-09). Siguiente
> paso: plan de implementación (`superpowers:writing-plans`).
> Rige [`AGENTS.md`](../../../AGENTS.md) completo (céntimos enteros, core
> único, devcontainer Podman, sin toolchain en el host, UI sin cookies,
> oscuro automático). Este documento decide solo lo nuevo.

## Intención

Primera sección real de la app: ver en cualquier momento cómo va el balance
de ingresos/gastos del mes frente a un plan mensual, guiado por la regla
50/20/30. El plan se apunta a mano; el agente (con extractos bancarios)
ajusta lo real y resuelve las equivalencias; la desviación se ve y se
reajusta por cualquiera de las dos vías.

## Decisiones (del autor)

- **Pago mensual con foto propia:** cada mes tiene su plan (copia del anterior
  al abrirse un mes sin plan). Todo se mantiene de un mes a otro salvo cambio
  manual o del agente. **Todos los meses son editables** (plan y datos
  reales), pasados incluidos.
- **Ingresos:** `Sueldo` como cantidad única mensual + lista de **ingresos
  adicionales** como conceptos (nombre + cantidad mensual esperada; pueden
  ser fijos o variables según el mes).
- **Tres bloques de gasto/ahorro** con listas de conceptos con nombre +
  cantidad mensual planificada, tantos como se quiera:
  Necesidades (guía 50%), Caprichos (30%), Ahorro (20%).
- **Objetivos 50/20/30 calculados sobre los ingresos planificados** del mes
  (sueldo + extras del plan), no sobre lo real.
- **Vista principal (opción B del mockup):** una tarjeta por bloque con barra
  de progreso y los tres datos: % consumido del objetivo, cuánto queda
  hasta el tope (o cuánto falta para la meta de ahorro) y cuánto te pasas
  si excede. Dentro de cada tarjeta, los conceptos con plan frente a real.
  Selector de mes ‹ › arriba; botón «convertir datos reales en plan» arriba.
- **Equivalencias en su propia pestaña** del menú: tabla que se ve y edita
  en la UI y es accesible/mantenible por el agente vía MCP. Resuelve el
  texto del extracto → concepto destino (ej.: `SEGCAIXA` → «Seguro casa»,
  Necesidades). La crea y mantiene el agente con el autor; el código la
  aplica deterministamente (patrón contenido en el texto, sin distinción
  de mayúsculas).
- **Sin asignar visible:** movimientos reales cuya categoría no coincide con
  ningún concepto del plan del mes aparecen agrupados en «Sin asignar»,
  asignables a mano o por el agente (asignar = retag de categoría al
  concepto + equivalencia guardada desde el texto anterior).
- **Botón «convertir datos reales en plan»** (+ herramienta MCP equivalente):
  fija el `planned_cents` de cada concepto del mes a su total real de ese
  mes. Sirve para rellenar meses pasados de golpe y reajustar el vigente.
  No se ejecuta en silencio el primer mes sin conceptos: sin conceptos no
  hay nada que fijar (las categorías sin asignar quedan en Sin asignar
  hasta asignarlas). Todo lo demás sigue editable después.
- **Estilo:** el del mockup aprobado (`docs/history/mockup.html`): tarjetas,
  verde sobrio, píldoras, barras finas, oscuro automático por media query.
- **Navegación:** Presupuesto · Equivalencias · Movimientos (la lista y el
  alta actuales). «Datos y agente» queda para más adelante.

## Modelo de datos (propuesta a refinar en el plan)

Todo en la misma SQLite, vía `neifinance-core` (sin SQL fuera del core):

- `budget_months(month TEXT PK 'YYYY-MM', salary_cents INTEGER NOT NULL DEFAULT 0)`
- `budget_items(id TEXT PK, month TEXT, section TEXT, name TEXT, planned_cents INTEGER CHECK>0)`
  - `section ∈ {income_extra, needs, wants, savings}`
  - `id = fnv1a64_hex(month|section|normalize(name))` (renombrar = concepto nuevo; el matching real es por nombre, no por id)
- `equivalences(id TEXT PK, pattern TEXT, concept_name TEXT, section TEXT)`
  - `id = fnv1a64_hex(normalize(pattern)|section|normalize(concept_name))`
- `transactions`: sin cambios de esquema en esta entrega (la asignación
  reescribe `category` al nombre del concepto).

Reglas de cálculo (toda la lógica en core, testeada):

- `ensure_month(month)`: si no existe, crea la fila copiando sueldo e items
  del mes anterior más reciente que tenga fila; si no hay ninguno, sueldo 0
  y sin items. **Solo se persiste al escribir** (set_salary, upserts,
  apply_actuals, assign); las lecturas (`get_budget`, navegación de meses)
  calculan la vista copiada sin crear filas — mirar un mes futuro no
  contamina la cadena.
- Real por concepto: suma de `amount_cents` de movimientos del mes con
  `kind` coherente con la sección (income: sueldo/extras; expense:
  necesidades/caprichos/ahorro) y
  `normalize(category) = normalize(concept.name)`. Sueldo real: categoría
  normalizada `sueldo`.
- Objetivo por bloque: `planned_income_total * pct / 100` con
  `planned_income_total = salary_cents + Σ income_extra planned`
  (división entera).
- Por bloque: `% consumido = real*100/objetivo` (0 si objetivo 0),
  `quedan = objetivo - real` (negativo = exceso de `|quedan|`).
- Sin asignar: todo movimiento del mes que no casa con ningún concepto
  (por nombre normalizado **y** kind coherente con la sección) va a Sin
  asignar —partición exacta: cada movimiento cuenta una vez o aparece en
  Sin asignar, nada se pierde en silencio—; agrupado por categoría+kind
  conservando el texto visto.
- `apply_actuals_to_plan(month)`: por cada concepto del mes, si su real
  existe (>0), `planned_cents = real`; **y** si el sueldo real del mes es
  >0, `salary_cents = sueldo_real` (sin esto, los objetivos 50/20/30 del
  mes convertido quedarían con el sueldo copiado y serían falso). Devuelve
  resumen (actualizados, sin cambios, grupos sin asignar restantes).

## Herramientas MCP nuevas (y comandos Tauri espejo)

- `get_budget(month?)` → ingresos (sueldo plan/real, extras plan/real),
  bloques con objetivo/%/quedan/exceso y conceptos plan/real, sin asignar.
  Default: mes actual.
- `set_salary(month, amount_text)` — cantidad mensual del sueldo.
- `upsert_budget_item(month, section, name, amount_text)` /
  `delete_budget_item(month, section, name)`.
- `apply_actuals_to_plan(month)` — el botón, como herramienta.
- `list_equivalences()` / `upsert_equivalence(pattern, concept_name, section)`
  / `delete_equivalence(pattern, section)`
- `list_unassigned(month?)` /
  `assign_unassigned(month, from_category, concept_name, section, save_equivalence=true)`
  — reescribe la categoría de los movimientos afectados **solo en ese mes**,
  guarda la equivalencia desde el texto anterior y crea el concepto en el
  plan del mes si no existe (cantidad inicial = total real asignado).

## Decisiones del constructor (revisión de diseño, 2026-12-09)

Añadidas tras la revisión de un «constructor» independiente; son llamadas
mías, revisables por el autor:

- **Las equivalencias se aplican al asignar/importar (reescriben la
  categoría), no al leer.** El matching es por `category` (el texto que
  trae el movimiento), `pattern` = «contiene» sin distinguir mayúsculas;
  si casan varios patrones gana el más largo. Borrar una equivalencia no
  des-aplica asignaciones ya hechas (quedan como categoría del concepto).
- **Al reetiquetar se recalculan `id`/`fingerprint`** con la categoría
  nueva (si no, una reimportación del mismo extracto duplicaría). Si la
  huella nueva colisiona con una fila ya existente, se conserva la
  existente y se descarta la reetiquetada (conteo de fusionados en el
  resumen de la operación).
- **Un nombre normalizado no puede repetirse en dos secciones del mismo
  mes**, ni ser `sueldo` fuera del sueldo: contaría doble. `upsert` y
  `assign` lo rechazan con error legible.
- **Lecturas puras:** `get_budget` y la navegación no crean meses (ver
  `ensure_month` arriba).

La UI consume las mismas operaciones vía comandos Tauri; el formato de
importes sigue siendo euros como texto en ambos bordes.

## No-objetivos de esta entrega

- Importación de CSV/extractos (flujo posterior; aquí el agente ya mete
  movimientos como en la PoC y las equivalencias quedan listas para ello).
- Detalle mensual histórico más allá del selector mes a mes.
- Presupuestos por semana/día, cuentas múltiples, multi-moneda.
- Confirmación humana por lote de importaciones.

## Riesgos / focos de revisión

1. Mover/renombrar un concepto no debe perder su histórico real (match por
   nombre normalizado: el renombre deja lo real en Sin asignar, visible).
2. Copia de mes: abrir un mes futuro no debe crear meses intermedios.
3. `apply_actuals_to_plan` sobre un mes solo con plan vacío no debe inventar
   conceptos ni tocar Sin asignar.
4. Equivalencia con patrón vacío o que colisiona: rechazar patrón vacío;
   upsert idempotente por id determinista.
5. Objetivo 0 (mes sin ingresos planificados): % consumido 0, sin división
   por cero; la tarjeta lo muestra como «sin objetivo».
