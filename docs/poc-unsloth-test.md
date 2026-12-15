# PoC: prueba con Unsloth (y acta de resultados)

Guión para ejecutar a mano la prueba de extremo a extremo: Unsloth (cliente
MCP) → servidor `neifinance-mcp` dentro del sandbox Flatpak → misma DB que
ve la app. Rellenar la tabla de resultados al terminar.

## 1. Configuración del servidor MCP en Unsloth

Servidor stdio (transporte por stdin/stdout, sin puerto ni red).

Forma de la UI actual de Unsloth (verificado 2026-12-09): el campo
*Executable* es **un solo fichero** — si metes ahí la frase entera, Unsloth
busca un ejecutable llamado `flatpak run --command=…` y falla con
`[Errno 2] No such file or directory`. Pon:

- *Display name*: `neifinance`
- *Executable*: `flatpak` (si falla por PATH, usar la ruta absoluta `/usr/bin/flatpak`)
- *Arguments* (una fila por argumento, en orden): `run` ·
  `--command=neifinance-mcp` · `io.github.Neikon.NeiFinance`

Forma argv (si la UI pide comando + argumentos, o un array):

```json
["flatpak", "run", "--command=neifinance-mcp", "io.github.Neikon.NeiFinance"]
```

Forma cadena de comando (solo si la UI lo ejecuta vía shell; NO es el caso
de Unsloth, que no usa shell):

```
flatpak run --command=neifinance-mcp io.github.Neikon.NeiFinance
```

Fallback de depuración (binario directo en el host, sin sandbox):

```
target/release/neifinance-mcp
```

> ⚠️ Con el fallback la DB es la del host, **no** la del sandbox: la app
> no verá esos movimientos salvo que `NEIFINANCE_DB` apunte al fichero
> del sandbox
> (`~/.var/app/io.github.Neikon.NeiFinance/data/neifinance/neifinance.db`).
> Usar solo para diagnosticar si el fallo es del servidor o del sandbox.

Si Unsloth pide nombre para el servidor, usar `neifinance`.

## 2. Comprobaciones previas (2 min)

Ejecutar los comandos desde la raíz del repo.

1. La app está instalada como Flatpak de usuario:

   ```bash
   flatpak list --app | grep -i neifinance
   ```

2. Abrir la app una vez y dejarla abierta para observar el paso 2:

   ```bash
   flatpak run io.github.Neikon.NeiFinance
   ```

3. Saludad del servidor en crudo (opcional; hacerla solo si Unsloth no
   conecta). El smoke exige una DB del sandbox vacía, así que cerrar la
   app primero, apartar la DB actual, restaurarla al terminar y reabrir
   la app:

   ```bash
   mv ~/.var/app/io.github.Neikon.NeiFinance/data/neifinance/neifinance.db \
      ~/.var/app/io.github.Neikon.NeiFinance/data/neifinance/neifinance.db.bak
   NEIFINANCE_MCP_CMD='flatpak run --command=neifinance-mcp io.github.Neikon.NeiFinance' \
   NEIFINANCE_MCP_USE_DEFAULT_DB=1 bash scripts/mcp-smoke.sh
   # Esperado: SMOKE OK. Restaurar la DB original al terminar:
   mv ~/.var/app/io.github.Neikon.NeiFinance/data/neifinance/neifinance.db.bak \
      ~/.var/app/io.github.Neikon.NeiFinance/data/neifinance/neifinance.db
   ```

   Si omites el apartado, el smoke puede fallar por conteos de dedupe
   (la DB ya contiene una fila de prueba previa), no por el servidor.

## 3. Prompts de prueba (en orden)

Antes del prompt 1, anotar el total inicial de gastos (línea de resumen
de la app o `get_summary`): la DB del sandbox ya puede contener una fila
de prueba previa de 1250 céntimos, así que el total esperado tras el
prompt 2 es **inicial + 1250** céntimos, no 1250 en absoluto.

1. «Usa la herramienta `ping` y dime qué responde.»
   Esperado: responde `pong`.
2. «Añade un gasto de 12,50 € en Comida hoy, nota Supermercado.»
   Esperado: la app muestra el movimiento sola en ~2 s (polling + foco);
   si no, al pulsar *Actualizar*.
3. «¿Cuánto he gastado en total? Usa `get_summary`.»
   Esperado: **inicial + 1250** céntimos (el alta añade 12,50 €).

## 4. Resultados

| Paso | Esperado | Resultado (OK/FALLO) | Qué respondió/observaste |
| --- | --- | --- | --- |
| Conexión al servidor MCP | Unsloth descubre las 4 herramientas | ✅ OK | Tras separar ejecutable/argumentos (§1); el modelo invocó las herramientas |
| 0. Total inicial (antes del prompt 1) | Anotado (resumen app o `get_summary`) | ✅ OK | Fila previa de 1250 céntimos en la DB del sandbox |
| 1. `ping` | `pong` | ✅ OK | Cubierto por el smoke JSON-RPC; en Unsloth las llamadas a herramientas funcionaron |
| 2. Alta de gasto 12,50 € | Movimiento visible solo (~2 s) o tras *Actualizar* | ✅ OK | Altas de gasto e ingreso insertadas (ids devueltos); visible en la app. El auto-refresh se añadió tras esta prueba (antes: reiniciar/`Actualizar`) |
| 3. `get_summary` | Inicial + 1250 céntimos | ✅ OK | Totales cuadrados en la captura del autor (ingresos 1500,00 €; gastos 16,25 €; 3 movimientos) |

Veredicto: ☑ PoC OK (aceptada por el autor, 2026-12-09) · ☐ Falla el servidor ·
☐ Falla Flatpak · ☐ Falla cliente/modelo (Unsloth)

## 5. Clasificar un fallo

- **Servidor MCP**: reproducir sin Unsloth con el smoke del paso 2.3
  (mismo comando, con la DB apartada). Si el smoke pasa, el servidor
  está bien y el fallo está en otra capa.
- **Flatpak/sandbox**: comprobar la DB del sandbox directamente:

  ```bash
  sqlite3 ~/.var/app/io.github.Neikon.NeiFinance/data/neifinance/neifinance.db \
    'SELECT date, type, amount_cents, concept, category, note, source FROM transactions;'
  ```

  Debe aparecer la fila de Supermercado con `amount_cents = 1250`. Si
  está en la DB pero no en la app, cerrar y reabrir la app / pulsar
  *Actualizar*; si ni siquiera está en la DB, el servidor no escribió
  en el sandbox (revisar qué comando/DB usó Unsloth).
- **Cliente/modelo (Unsloth)**: herramientas no descubiertas, o
  descubiertas pero el modelo nunca las invoca (responde de memoria).
  Antes de tocar código, probar OpenCode como cliente MCP con el mismo
  comando y los mismos prompts; si funciona ahí, el problema es de
  Unsloth/modelo, no de NeiFinance.

## 6. Reglas de la casa

- No borrar datos de prueba más allá del apartado/restauración del
  paso 2.3.
- No commitear la DB del sandbox ni ningún fichero de
  `~/.var/app/io.github.Neikon.NeiFinance/`.

## 7. Flujo presupuesto (desde la rama `presupuesto`)

El servidor MCP expone 19 herramientas: las 4 de la PoC (`ping`,
`add_transaction`, `list_transactions`, `get_summary`) más `get_budget`,
`upsert_budget_item`, `delete_budget_item`,
`apply_actuals_to_plan`, `list_equivalences`, `upsert_equivalence`,
`delete_equivalence`, `list_unassigned`,
`update_transaction`, `delete_transaction` y `restore_transaction`
(estas tres corrigen/borran/restauran un movimiento por su `id`), más las
4 de cartera de §8 (`list_portfolio`, `add_portfolio_item`,
`update_portfolio_item`, `delete_portfolio_item`).

Flujo típico con un extracto: el agente da de alta los movimientos con
`add_transaction` (el `concept` = texto del extracto, p. ej. `SEGCAIXA`;
`category` = la categoría del plan en su sección, que debe existir en el
plan del mes de la fecha efectiva —se crea antes con
`upsert_budget_item`—; y `section` =
`ingresos|needs|wants|savings|non_countable` según su criterio;
sin sección quedan «sin asignar»). `list_unassigned`/`get_budget` muestran
los movimientos sin sección del mes; asignar es `update_transaction`
poniendo solo la `section` y/o la `category` (el `id` no cambia: ni la
sección ni la categoría entran en la huella). Sin categoría, el movimiento
suma en la fila sintética «Otros» de su sección.
«Sueldo» es una categoría normal de Ingresos (con `upsert_budget_item`); ya
no hay `set_salary` ni campos `salary_*`. `upsert_equivalence` mantiene a
mano la tabla de equivalencias (patrón sobre el `concept` →
`category` destino; memoria del agente: la app no clasifica
con ella), y `apply_actuals_to_plan(month)` fija la cantidad planificada
solo de las categorías con real > 0 a su total real del mes (botón
«Convertir a plan» en la pestaña Presupuesto). Los
porcentajes objetivo de los buckets (por defecto 50/30/20, suma exacta
100) se editan solo desde Ajustes de la app; `get_budget` los refleja en
`buckets[].target_pct`. Los movimientos de la sección «No contable»
(dinero que entra y sale sin ser del usuario; sin categoría, el concepto
es libre, p. ej.
`telefono`) no cuentan en ningún total: `get_summary` los excluye y
`get_budget` los devuelve aparte en `non_countable`
(income_cents/expense_cents/difference_cents del mes y sus movimientos),
sin pasar por `list_unassigned`. El orden de `items[]` dentro de cada
sección es el manual guardado desde la app (columna `sort_order`, migrada
sin cambiar el orden visible previo): se cambia arrastrando el icono ↕ de
cada fila en Presupuesto. El selector «Orden» (€ planeado/real, A–Z) es
solo una vista temporal de la app y no altera lo que devuelve MCP.
Un movimiento puede llevar además
`effective_date` opcional (p. ej. la nómina de diciembre ingresada el
29-11): el agente la escribe con `add_transaction`/`update_transaction`
y la ve en `list_transactions`, pero `get_budget` imputa siempre por la
fecha real; solo la app, con su checkbox «Por fecha efectiva» (ajuste
`date_mode`), imputa por la efectiva en Presupuesto, filtro de mes y
orden de la lista. La huella de duplicado usa siempre la fecha real.

## 8. Inversiones y ahorros

Cuatro herramientas MCP de cartera (aportan el total de 19): `list_portfolio`
— vista: `totalCents`, `savingsCents`, `investmentsCents`, `items[]`
(id/section/entity/concept/amountCents) —, `add_portfolio_item`
(`{section: "savings|investments", entity, concept, amount}` → `{"id": N}`),
`update_portfolio_item` (`{id, section, entity, concept, amount}` → ítem
actualizado) y `delete_portfolio_item` (`{id}` → ítem borrado; ambas dan
error legible si el `id` no existe, sin escribir). Importes en
euros como texto, igual que en movimientos; `section` = `savings` (ahorros) o
`investments` (cartera).

Flujo típico: el agente apunta «MyInvestor — MSCI World — 300 €» con
`add_portfolio_item(section="investments", entity="MyInvestor",
concept="MSCI World", amount="300,00")` y después lee `list_portfolio` para
dar totales (total / ahorros / cartera) y el importe de cada fila; la pestaña
Inversiones de la app calcula los porcentajes (% del total y % de su bloque).
Para corregir una cifra: `update_portfolio_item` con el `id` devuelto al
crear; para retirarla: `delete_portfolio_item` con ese `id`.
