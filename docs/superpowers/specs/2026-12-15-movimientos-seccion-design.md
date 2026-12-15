# NeiFinance — Sección en los movimientos (diseño)

> Estado: modelo aprobado por el autor en conversación (2026-12-15),
> pendiente de la revisión final de este documento. Siguiente paso tras
> aprobarlo: plan de implementación (`superpowers:writing-plans`).
> Rige [`AGENTS.md`](../../../AGENTS.md) completo (céntimos enteros, core
> único, devcontainer Podman, sin toolchain en el host, UI sin cookies ni
> storage web, oscuro automático, MCP por stdio con stdout limpio). Este
> documento decide solo lo nuevo y deroga lo que contradice de los diseños
> anteriores (sueldo como campo especial, `income_extra`, «No contable»
> como categoría, «Sin asignar» agrupado, `assign_unassigned` con retag).

## Intención

Hoy el flujo para clasificar un movimiento real es poco intuitivo: la
categoría es texto libre, el plan casa por nombre de categoría, «Sin
asignar» se presenta agrupado con un formulario de asignación que cuesta
entender, y hay dos categorías mágicas («sueldo» y «No contable») cuyo
significado vive repartido por core, SQL, UI y contrato MCP. Las
equivalencias, además, se usan en la app (sugerencias, ayudas, preview)
cuando su papel real es ser memoria para el agente.

El autor quiere un único eje de clasificación visible y editable: cada
movimiento lleva su **sección**, se ve como `Sección / Categoría / Nota`
en Movimientos, y Presupuesto se limita a sumar movimientos ya
clasificados. Las equivalencias quedan como dato editable a mano y
memoria del agente, sin que la lógica de la app las consuma.

## Decisiones (del autor)

- **Sección guardada en el movimiento**, nullable. Valores:
  `ingresos` (solo ingresos), `needs`, `wants`, `savings` (solo gastos) y
  `non_countable` (ingreso o gasto). Vacía = sin asignar. La categoría
  sigue siendo texto libre obligatorio y sin valores reservados: el
  usuario crea «Sueldo», «Extra», «Ryuu» o «teléfono» donde quiera.
- **La sección no entra en la huella** de dedupe (que sigue siendo
  `date|type|amount_cents|category_norm|note_norm`). Cambiar solo la
  sección no cambia el `id`; reimportar lo mismo sigue siendo
  `Duplicate`, esté la sección donde esté.
- **Presupuesto suma por sección + categoría.** Con sección, un
  movimiento suma a su concepto si la categoría normalizada coincide con
  un concepto de esa sección en el plan efectivo del mes (con tipo
  coherente). Una sección con tipo incoherente (imposible vía escritura
  validada; solo datos legados no migrados) cae a «Sin asignar», no a
  «Otros», como el emparejamiento anterior. Si no coincide, suma al bloque de su sección en una fila
  sintética **«Otros»** (planeado 0, no editable ni borrable): cuenta en
  el real del bloque, no está «fuera» del presupuesto.
- **«Sin asignar» es una lista plana**: los movimientos del mes (modo de
  fecha real/efectiva como el resto de la vista) con sección vacía,
  renderizados como la página de Movimientos, con su lápiz de edición que
  salta a Movimientos. Desaparece el bloque agrupado por categoría y su
  formulario de asignación en la UI.
- **El sueldo deja de ser especial.** Desaparece `budget_months.salary_cents`
  y con él el campo salarial de la UI y la herramienta MCP `set_salary`.
  «Sueldo» es un concepto normal de Ingresos, con su importe planeado en
  `budget_items`. El total planeado de ingresos (base de los objetivos
  50/30/20) es la suma de los conceptos de `ingresos`.
- **`income_extra` desaparece como nombre**: todo pasa a llamarse
  `ingresos` (items de presupuesto, equivalencias y textos de UI).
  La pseudo-sección `salary` de equivalencias también desaparece.
- **«No contable» es una sección, no una categoría.** `non_countable` no
  tiene conceptos de plan ni bloque en los objetivos; sigue excluida de
  `summary`, del número grande y de los bloques, y sigue teniendo su
  apartado propio en `get_budget` (ingresos/gastos/diferencia y
  movimientos), ahora seleccionado por sección. La categoría pasa a ser
  libre («teléfono», con «xiaomi» en la nota).
- **Equivalencias: se quedan, pero la app no las usa.** Se mantiene la
  pestaña como editor manual y las tres herramientas MCP como memoria
  del agente. Se retiran sus usos en la app: sugerencias de categoría
  alimentadas desde equivalencias, texto de ayuda del alta y preview de
  coincidencia. Vocabulario de secciones de equivalencia:
  `ingresos|needs|wants|savings` (nunca `non_countable`: no hay conceptos
  para ese destino).
- **Corte limpio en el MCP: 19 herramientas.** Desaparecen `set_salary`
  y `assign_unassigned` (asignar = editar la sección de cada movimiento;
  el agente usa `update_transaction`). Sin alias ni compatibilidad hacia
  atrás: un cliente con instrucciones viejas fallará y deberá actualizarse.
- **`apply_actuals_to_plan` se simplifica**: fija el planeado de cada
  concepto (Ingresos incluido) a su real cuando hay real distinto; no
  inventa conceptos para «Otros» ni toca «Sin asignar» ni «No contable».
  Desaparece `salary_updated`; el contador de sin asignar se renombra a
  `unassigned_count`.

## Contrato MCP resultante (cambios)

- `add_transaction` / `update_transaction`: aceptan `section?` opcional
  (`ingresos|needs|wants|savings|non_countable`). Ausente o `null` =
  sin sección. Validación de coherencia sección/tipo en core, antes de
  abrir la DB, como el resto de validaciones de wrapper: sección fuera
  del conjunto o tipo incoherente ⇒ error sin escribir.
- Salidas de movimientos (`list_transactions`, `add`/`update`/
  `delete`/`restore`): incluyen `"section": "needs" | null`.
  `restore_transaction` acepta y valida `section`.
- `get_budget`: sin `salary_planned_cents` ni `salary_real_cents`.
  `items[]` usa `section: "ingresos"|...` e incluye, por sección con
  movimientos sin concepto, un item sintético `name: "Otros"`,
  `planned_cents: 0`. `unassigned` pasa de grupos a lista plana de
  movimientos (con `kind`, necesario sin agrupar). `non_countable`
  conserva su forma, alimentada por sección.
- `list_unassigned`: lista plana de movimientos del mes sin sección
  (misma forma que un movimiento).
- `apply_actuals_to_plan`: respuesta `{"ok":true, "updated_items": N,
  "unassigned_count": N}`.
- `upsert_equivalence` / `delete_equivalence`: vocabulario
  `ingresos|needs|wants|savings`; desaparece la regla especial que
  exigía concepto «Sueldo» para la sección `salary`.
- Eliminadas: `set_salary`, `assign_unassigned` (y sus validaciones y
  tipos `AssignSummary`/`validate_assign_unassigned`).

## Modelo de datos y migración (`open_db`)

- `transactions` gana `section TEXT` nullable (sin `NOT NULL`, sin
  `CHECK` en tabla: el conjunto válido lo garantiza la validación de
  core, como las demás reglas; si el plan prefiere `CHECK`, que lo
  justifique frente al patrón actual de validación en código).
- `budget_items.section`: los valores `income_extra` se renombran a
  `ingresos`. Ojo: el `id` de item incluye la sección, así que el renombre
  recalcula ids de items `income_extra` (nada externo referencia esos ids
  salvo el merge de backups, ver abajo).
- `budget_months` pierde `salary_cents`. Antes de recrear la tabla, por
  cada mes con `salary_cents > 0` se crea el item
  (`ingresos`, «Sueldo», `salary_cents`) si no existe ya en ese mes.
  Recrear la tabla siguiendo el precedente de la migración de
  `planned_cents >= 0` (2026-12-13) o `DROP COLUMN` si se justifica.
- `equivalences.section`: `income_extra` → `ingresos`, `salary` →
  `ingresos` (los ids se recalculan con el mismo criterio).
- **Relleno de la sección** de movimientos existentes, en este orden:
  1. categoría normalizada `no contable` ⇒ `non_countable`;
  2. ingreso con categoría normalizada `sueldo` ⇒ `ingresos`;
  3. categoría normalizada igual a un concepto del plan del mes de su
     **fecha real** (el mes almacenado suyo o, si no existe, el anterior
     almacenado más cercano — mismo criterio de plan que `budget_view` —
     y **solo si el tipo del movimiento es coherente con la sección de
     ese concepto**) ⇒ la sección de ese concepto (con renombre a
     `ingresos` si aplicaba); si el tipo no es coherente, no rellena;
  4. en cualquier otro caso ⇒ `NULL` (sin asignar).
  Ni la categoría ni la huella ni el `id` se tocan: la sección no entra
  en la huella, así que el relleno no invalida ids. La migración es
  idempotente si la DB ya está en el formato nuevo.
- **Backups**: el formato exportado pasa a ser el nuevo (meses sin salario,
  items `ingresos`, equivalencias `ingresos`, movimientos con sección).
  Al importar/ fusionar un backup **antiguo**, `merge_backup` traduce en
  la lectura: salario escalar ⇒ item «Sueldo» en `ingresos`, secciones
  `income_extra`/`salary` ⇒ `ingresos` (recalculando ids derivados de la
  sección, no fiándose del `id` guardado), y movimientos sin columna de
  sección ⇒ relleno con las mismas reglas 1–4 sobre el destino ya
  fusionado. Es la parte de mayor riesgo del cambio: el plan debe cubrirla
  con tests de merge desde un backup con formato antiguo.

## Cálculos (invariantes)

- `planned_income_cents` = suma de `planned_cents` de los items de
  `ingresos` (antes: salario escalar + `income_extra`). Los objetivos
  50/30/20 y sus `target_cents` no cambian de definición.
- Real del bloque de una sección = items de la sección + su «Otros».
  Antes, un movimiento sin concepto no sumaba a ningún bloque; ahora solo
  suma a su bloque si el usuario le ha puesto sección (quedando en
  «Otros»). Con sección vacía sigue en «Sin asignar» y fuera de bloques.
- Número grande: en modo real, ingresos reales = total de la sección
  `ingresos` (items + «Otros» de Ingresos) + ingresos sin asignar; lo
  repartido = reales de `needs`/`wants`/`savings` (con sus «Otros») +
  gastos sin asignar. En modo plan, idéntico con planeados de `ingresos`.
  **Invariante**: sobre una DB migrada por relleno, ningún total de la
  vista por fecha real cambia respecto al modelo anterior (el relleno usa
  el mes de la fecha real); en la vista por fecha efectiva, un movimiento
  cuya fecha efectiva cae en un mes con otro plan puede reclasificarse a
  «Otros» o a otro bloque — es el precio de un único valor de sección y
  queda cubierto por un test explícito. «Otros» solo mueve cifras entre bloques
  cuando el usuario asigna sección a un movimiento sin concepto, y ni
  siquiera entonces cambia el número grande real (antes contaba como sin
  asignar repartido, ahora dentro de su bloque).
- `summary` excluye `section = 'non_countable'` (sustituye al literal
  SQL sobre la categoría). `non_countable` nunca entra en planes,
  objetivos, número grande ni «Sin asignar».
- Borrar un concepto del plan ya no toca movimientos: los que tengan su
  categoría y sección quedan en «Otros» de la sección; los que no tengan
  sección, en «Sin asignar». El texto de confirmación de borrado en la UI
  se actualiza a esa semántica.

## UI

- **Movimientos**: columna `Sección / Categoría / Nota`. Etiquetas:
  `ingresos` → «Ingresos», `needs` → «Necesidades», `wants` → «Caprichos»,
  `savings` → «Ahorro», `non_countable` → «No contable», vacía →
  «Sin asignar». El alta/edición gana un selector de sección (primera
  opción «Sin asignar»); la ayuda de categoría reservada y las
  sugerencias/preview desde equivalencias desaparecen (las sugerencias
  de categoría salen solo de los conceptos del plan). El interruptor de
  «Ver no contables» pasa a filtrar por sección `non_countable`, ocultos
  por defecto como hoy. Errores de coherencia sección/tipo se muestran
  con el mecanismo de error de campo existente.
- **Presupuesto**: desaparece el campo de sueldo planeado; Ingresos se
  muestra como un bloque de conceptos más (la fila «Sueldo» incluida si
  existe en el plan). Cada bloque de gasto/ahorro/ingresos puede mostrar
  su fila «Otros» con sus movimientos y el lápiz de edición habitual.
  «Sin asignar» es la lista plana descrita, con cabecera de total y
  contador. Los textos del número grande dejan de hablar de «sueldo» y
  hablan de ingresos.
- **Equivalencias**: pestaña sin cambios salvo el selector de sección
  (vocabulario nuevo, sin `salary`).

## No-objetivos

- Nada de clasificación automática por equivalencias ni por patrones:
  el código no lee la tabla de equivalencias fuera de su CRUD y del
  backup. Que el agente use su memoria para proponer es asunto del agente.
- Sin herramientas MCP nuevas; sin tocar la huella, el dedupe, las
  fechas efectivas, la cartera, los permisos Flatpak ni los ajustes.
- Sin alias de compatibilidad para clientes viejos (corte limpio
  explícito): ni `category: "No contable"`/`"sueldo"` mágicos en escritura
  nueva, ni resurrección de `set_salary`.
- `apply_actuals_to_plan` no inventa conceptos desde «Otros».

## Tests y documentación esperados en la implementación

- Core: relleno de migración (cuatro reglas, incluida la de mes efectivo
  y `income_extra` renombrado), idempotencia, salario → item «Sueldo»,
  `budget_view` con «Otros» por sección e Ingresos sin campos salariales,
  invariante de totales migrados (incluida la excepción de fecha
  efectiva en otro mes y la fila incoherente a «Sin asignar`),
  `summary` por sección, validación
  sección/tipo, `apply_actuals_to_plan` sin `salary_updated`, y merge de
  un backup en formato antiguo completo.
- Contrato MCP actualizado a 19 herramientas, con `section` ejercitado de
  verdad (alta sin sección, alta no contable con categoría libre, cambio
  de sección con id estable, incoherencia rechazada sin escribir). El
  smoke (`scripts/mcp-smoke.sh`) pasa a 19 y
  mantiene sus aserciones ligadas a `id`.
- UI: tests de node y e2e-ui para la columna, el selector, la lista plana
  de «Sin asignar», «Otros» y la ausencia de usos de equivalencias.
- En el mismo commit de implementación: `AGENTS.md`, `docs/poc-unsloth-test.md`
  y reindexado del grafo con persistencia, según las reglas del repo.

## Detalles que quedan para quien implemente (decisiones menores ya tomadas)

- Selector de sección por defecto al crear en Movimientos: «Sin asignar».
- Si el usuario crea un concepto llamado literalmente «Otros» en una
  sección, la vista fusiona en él lo sintético (suma reales y movimientos;
  el planeado es el del concepto).
- La fila «Otros» se incluye en la vista solo cuando tiene movimientos
  (real > 0 en la práctica); su ratio sobre planeado 0 usa el tratamiento
  ya existente para conceptos con plan cero.
- El nombre del campo de `apply_actuals_to_plan` es `unassigned_count`.
- `section` vacío en JSON de entrada se trata como ausente solo en la capa
  UI/Tauri (envía `null`); en core, `Empty` no es un valor válido.
- El relleno de migración usa el mes de la **fecha real** (canónica:
  huella, MCP y listados; la efectiva es una lente de la UI), con tipo
  coherente exigido en la regla 3. Una fila legada incoherente con su
  sección cae a «Sin asignar» en la vista, nunca a «Otros». (Revisión del
  builder check, 2026-12-15; el autor puede vetarlas al aprobar el diseño.)
