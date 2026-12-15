# NeiFinance — guía para agentes

App personal de finanzas (EUR, UI en español). Este fichero es la memoria
operativa del repo: léelo entero antes de tocar nada. Si algo aquí contradice
el código, gana el código — y corrige este fichero en el mismo commit.

## Estado (2026-12-10)

- **PoC construida y revisada** en la rama `poc-tauri-mcp`. Revisión final
  de rama limpia, sin Critical/Important; la auditoría posterior (12
  findings) también está aplicada y testeada (ver «Deuda conocida»).
- **Prueba con Unsloth ejecutada y PoC aceptada por el autor (2026-12-09):**
  la tabla de [`docs/poc-unsloth-test.md`](docs/poc-unsloth-test.md) está
  rellena (OK en conexión, altas, dedupe y totales). El modelo además
  detectó que el orden de lista es por inserción, no por fecha — comportamiento
  especificado en la PoC, sin cambios.
- La app Flatpak `io.github.Neikon.NeiFinance` está instalada (`--user`) en la
  máquina del autor; el bundle es `neifinance.flatpak` (gitignorado, se
  regenera con `packaging/build-flatpak.sh`).
- **Presupuesto implementado en la rama de desarrollo `development` (antes `presupuesto`, ya mergeada en `main`):**
  pestañas Presupuesto/Equivalencias/Movimientos, plan mensual con copia al
  escribir un mes nuevo, objetivos 50/30/20, equivalencias y «Sin asignar»
  asignable; 17 herramientas MCP en ese hito (hoy 21, ver contrato abajo).
  Verificado en vivo contra el Flatpak instalado (captura y limpieza de
  marcadores, 2026-12-09).
- **Inversiones implementado en la rama de desarrollo `development` (antes `presupuesto`, ya mergeada en `main`):**
  pestaña Inversiones con dos bloques (Ahorros / Cartera), totales y
  porcentajes por fila, alta/edición/borrado con confirmación; 4 herramientas
  MCP de cartera (21 en total, ver contrato abajo). Verificado en vivo contra
  el Flatpak instalado vía MCP (altas de prueba, totales por bloque y limpieza
  de filas, 2026-12-09); la comprobación visual de la pestaña seleccionada
  queda pendiente de una mirada del autor.
- **Repo Flatpak en GitHub Pages publicado (2026-12-10):** el workflow
  `.github/workflows/flatpak.yml` compila (imagen del devcontainer), ensambla
  con `flatpak-builder` (`io.github.Neikon.NeiFinance.json` en la raíz: así se
  genera `share/app-info` y GNOME Software muestra nombre e icono; el
  ensamblado manual de `packaging/build-flatpak.sh` no lo genera y queda solo
  para bundles locales), firma con una clave GPG propia de este
  repo (secretos `FLATPAK_GPG_*`; respaldo en el keyring local del autor,
  sin passphrase) y despliega en Pages dos páginas: presentación con las
  instrucciones de instalación (`/`) y el propio repo OSTree (`/repo/`).
  Remote:
  `flatpak remote-add --if-not-exists --from neifinance https://neikon.github.io/neifinance/neifinance.flatpakrepo`.
  Genera las páginas con `scripts/prepare_flatpak_pages.py`. El bundle
  `.flatpak` también queda en la raíz de Pages y como artefacto del workflow.
- **Release automática + Windows (2026-12-10):** el workflow
  `.github/workflows/flatpak.yml` (nombre «Release») ahora solo salta en
  push a `main` (sin `development` ni dispatch manual; se mantiene el
  `paths-ignore` de docs). Un job `version` calcula la versión del día
  (`YY.MM.DD` sin ceros a la izquierda; el primer merge del día lleva tag
  `vYY.MM.DD` sin letra y los siguientes añaden `a`, `b`…) con
  `scripts/release-version.sh` sobre el historial first-parent en
  Europe/Madrid. En paralelo al camino Linux de siempre, el job
  `build-windows` (runner `windows-latest`) compila el MCP, lo deja como
  *sidecar* (`externalBin`, ver `src-tauri/tauri.windows.conf.json`) y
  genera un instalador NSIS `.exe` (usuario actual, sin administrador);
  el job `publish-release` crea o actualiza la release de GitHub con el
  `.flatpak` y el instalador renombrado con el tag. Las notas de la
  release son solo el changelog automático (`scripts/release-notes.sh`:
  asuntos de commits sin merge desde el tag anterior, sin reindexados del
  grafo ni fixes `Release:`); nada de instrucciones de instalación, que
  viven en el README. Pages se sigue
  publicando igual. La primera ejecución real en `main` ya ocurrió (los
  merges por PR publicaron releases; el runner de Windows quedó validado).
- **Backup exportar/importar implementado en la rama `backup-export-import`
  (2026-12-10):** pestaña Ajustes (Acerca de, exportar, importar con vista
  previa y «Fusionar»/«Reemplazar» con copia `pre-import`, y copia automática
  configurable con temporizador en core); el contrato MCP no cambia (21
  herramientas). Verificado: suite completa en devcontainer (48 tests en
  core), tests de node, e2e-ui, smoke del MCP y smoke contra el Flatpak
  reinstalado con DB fresca, además de arranque de la app en vivo sin
  crash. Verificado manualmente por el autor (2026-12-10): exportación e
  importación completas desde la app instalada (diálogo del sistema incluido).
  Queda pendiente: la persistencia entre sesiones de la ruta externa de la
  copia automática al reabrir en Flatpak (portal) y que los enlaces de
  «Acerca de» abran el navegador del sistema.
- **Número grande con dos modos implementado (2026-12-11):** interruptor
  Real/Según el plan sobre el saldo de Presupuesto, persistido en
  `headline_mode` de `ui-settings.json` (defecto `real` también para
  ficheros antiguos sin el campo). En ambos modos la cifra es lo que
  queda del sueldo tras repartir entre Necesidades/Caprichos/Ahorro
  (en real según movimientos —el ahorro cuenta como repartido y lo
  sin asignar entra—; en plan según importes planeados); la barra se
  subdivide por categoría con el exceso sobre el plan rayado en rojo y
  las cabeceras de bloque comparan objetivo-vs-planeado (plan) o
  planeado-vs-real (real). El contrato MCP no cambia (21 herramientas).
- **Movimientos no contables implementado (2026-12-11):** categoría
  reservada «No contable» (normalizada) para dinero que entra y sale sin
  ser del usuario: excluida de `summary`, del salario real, de los
  bloques, de «Sin asignar» y de `assign_unassigned` (error); `get_budget`
  la devuelve aparte en `non_countable` (ingresos/gastos/diferencia del
  mes y movimientos). En la UI: aviso superior solo si el mes no cuadra,
  apartado desplegable tras Ahorro y ocultos por defecto en Movimientos
  tras un interruptor (la lista MCP sí los devuelve). Sin herramientas
  MCP nuevas (21).
- **Fecha efectiva implementada (2026-12-11):** columna
  `effective_date` opcional por movimiento (migración en `open_db`;
  la huella sigue con la fecha real). El checkbox «Por fecha efectiva»
  en los filtros de Movimientos persiste `date_mode`
  (`real`/`effective`, defecto `real`) en `ui-settings.json` y manda en
  las tres cosas: mes en Presupuesto (`budget_view_dated`, también
  `apply_actuals_to_plan_dated`/`assign_unassigned_dated` vía Tauri),
  filtro de mes y orden de la lista. El MCP escribe/lee el campo pero
  imputa siempre por fecha real (`budget_view` sin variante denota real).
- **Plan 0 € en conceptos implementado (2026-12-13, issue #29):** el importe
  planeado de un concepto acepta cero exacto (`0`, `0,00`) en las cuatro
  secciones vía `parse_planned_cents` (el mismo criterio que el sueldo);
  los movimientos siguen exigiendo > 0. En DB, `budget_items.planned_cents`
  pasa a `CHECK(planned_cents>=0)` con migración en `open_db` que recrea la
  tabla en DBs antiguas conservando las filas. La copia al mes nuevo y el
  merge de backups conservan el 0; `apply_actuals_to_plan` (acción explícita,
  listada en la confirmación de la UI) sí fija el 0 al real, igual que el
  sueldo. El ratio de la UI muestra la diferencia sobre el plan cero cuando
  hay real. Sin herramientas MCP nuevas (21).
- **Lápiz de edición desde Presupuesto (2026-12-14):** cada fila del detalle
  de un concepto, de «Sin asignar» y de «No contable» lleva un botón ✎ que
  salta a Movimientos con la edición de ese movimiento abierta (limpia
  filtros, activa «Ver no contables» si aplica y sube el límite si no está
  cargado). Para localizar la fila exacta, `BudgetMovementView` y
  `NonCountableMovementView` llevan ahora `id` (salida de `get_budget`).
  Sin herramientas MCP nuevas (21).
- **Sección en movimientos implementado (2026-12-15):** cada movimiento
  guarda `section` (`ingresos|needs|wants|savings|non_countable`, nullable
  = sin asignar; fuera de la huella y coherente con el tipo salvo
  `non_countable`, que admite ambos). «Sueldo» es un concepto normal de
  Ingresos: desaparecen el salario escalar de `budget_months`, la
  herramienta `set_salary` y los campos `salary_*` de `get_budget`.
  `income_extra`/`salary` pasan a `ingresos` con migración en `open_db`
  (relleno de secciones desde el emparejamiento anterior —«No contable»
  → `non_countable`, ingreso «sueldo» → `ingresos`, concepto coincidente
  del mes de la fecha real → su sección—, ids intactos; backups antiguos
  traducidos al fusionar). Presupuesto suma por sección+categoría, con
  fila sintética «Otros» (planeado 0, no editable) por sección para lo
  seccionado sin concepto y «Sin asignar» como lista plana de movimientos
  del mes. «No contable» es sección, no categoría. Las equivalencias
  quedan como memoria del agente: la pestaña sigue como editor manual,
  pero la app ya no las consume (sin sugerencias ni previews). Corte
  limpio de contrato: 19 herramientas (fuera `set_salary` y
  `assign_unassigned`; asignar = editar la sección). Diseño y plan en
  `docs/superpowers/specs/2026-12-15-movimientos-seccion-design.md` y
  `docs/superpowers/plans/2026-12-15-movimientos-seccion.md`.
- **Orden de conceptos en Presupuesto implementado (2026-12-15):** columna
  `sort_order` en `budget_items` (migración aditiva en `open_db` con
  backfill desde `rowid`; fuera de la huella y de los ids); `budget_view`
  ordena por `sort_order ASC, rowid ASC`, la copia de mes y el merge de
  backups conservan/anexan el orden, y `reorder_budget_items` (solo app
  Tauri) persiste el orden manual validando el conjunto exacto de nombres.
  En la UI, cada sección trae el selector «Orden» junto a «+ concepto»
  (izquierda) con modos por sección persistidos en `budget_sort` de
  `ui-settings.json` —vista temporal que no pisa el orden guardado— y un
  icono ↕ polivalente al principio de fila (arrastrar o ↑/↓) solo activo
  en modo manual; «Otros» sintético siempre último y sin icono. Sin
  herramientas MCP nuevas (19).
- **Paleta slate frío (2026-12-15):** los neutros cálidos (papel
  `#e9e2cf`, tinta `#12100d`) se sustituyeron por slate frío en ambos
  temas (claro `#eef2f6`/`#ffffff`/`#0f172a`, oscuro
  `#0b0f19`/`#111827`/`#f1f5f9`) por decisión expresa del autor, tras
  comparar con una propuesta completa estilo dashboard SaaS
  (descartada: rompía la semántica por bucket y varios de sus tokens
  no llegaban a 4,5:1). La semántica se conserva intacta (verde
  asiento, rojo de exceso, canales de bucket y `--chart-1`..`--chart-6`);
  en oscuro, Necesidades y `--chart-1` suben a `#82b4e0` (8,07:1 sobre
  superficie) para igualar el peso percibido frente al antiguo
  `#8fb0c9` (7,79:1 pero apagado). Las claves `paper-*` de `DESIGN.md`
  pasan a `slate-*`. Detalle en `DESIGN.md` (Overview y *Bucket
  channels*). Sin cambios de contrato (19 herramientas).
- **Ventana sin decoración del sistema implementado (2026-12-15):**
  `decorations: false` en `tauri.conf.json` (el sistema ya no dibuja
  título/bordes); la cabecera slate hace también de barra de título
  (`data-tauri-drag-region` en logo y `.drag-spacer`, botones propios
  ─ ▢ ✕ en `.winbtns` vía `core:window` en capabilities —incluidos
  `allow-start-dragging` y `allow-internal-toggle-maximize`, sin los
  cuales el arrastre por `data-tauri-drag-region` queda denegado en
  silencio—, y asas invisibles de resize de 8px en los bordes con
  esquinas diagonales en L de 16px (12 piezas, estilo Chromium) para
  Wayland, generadas solo cuando existe la API de ventana de Tauri).
  La cabecera es `sticky`: queda fija arriba al hacer scroll, con su
  zona de arrastre siempre a mano. Nunca crece
  en alto (`flex-wrap: nowrap`) y solo hay dos modos —en línea o
  desplegable—: la antigua pastilla «Datos en tu equipo · sin cuenta»
  se eliminó (un tercer estado dejaba un tramo intermedio que
  desbordaba). A ≤1100 px las pestañas se pliegan (la cabecera en
  línea mide ~1070px; el salto va con margen) y la ventana tiene
  `minWidth: 640` en `tauri.conf.json`
  en un desplegable (`#tabs-menu-btn` con la activa como rótulo, misma
  `nav` con clase `tabs-open`; «Atajos» entra como fila del menú); el
  hueco arrastrable conserva siempre ≥28 px. Sin cambios de contrato
  MCP (19 herramientas) ni de core.
- **Categoría/Concepto separados implementado (2026-12-15):** el campo
  que contenía el texto del extracto pasa a llamarse **concepto**
  (columna `concept`, obligatoria y en la huella) y se añade
  **categoría** (columna `category`, nullable): la fila del plan en
  Presupuesto dentro de la sección, validada contra el plan del mes de
  la fecha efectiva (sin efectiva, el de la fecha real) al añadir/editar
  (error sin escribir si no existe; la UI la elige de un desplegable y
  puede crearla al vuelo con plan 0 €). Sin categoría dentro de una
  sección ⇒ fila sintética «Otros». En Presupuesto los conceptos del
  plan se llaman categorías en toda la UI («+ categoría», desplegable
  por categoría con sus movimientos dentro, como antes). Migración en
  `open_db`: renombra `category`→`concept`, añade `category` y deriva
  esta desde el antiguo matching concepto↔categoría (ids intactos);
  los backups antiguos se aceptan y las equivalencias pasan a
  patrón→`category`. Corte de contrato MCP: `add_transaction` recibe
  `concept` (obligatorio) + `category` (opcional), `upsert_equivalence`
  recibe `category` en vez de `concept_name`. 19 herramientas.

- **Renombrar categoría implementado (2026-12-15):** botón ✎ junto al
  nombre en cada fila de Presupuesto (no en «Otros») que edita el nombre
  en línea (Enter/foco guarda, Esc cancela). `rename_budget_item` (core,
  solo app Tauri, sin herramienta MCP nueva: 19) renombra en la sección
  en todas partes en una transacción: `budget_items` de todos los meses
  (conservando importe y orden; id recalculado), `transactions.category`
  de los movimientos que la llevan (huella intacta: la categoría no entra
  en ella) y equivalencias que apuntan a ella. Nombre ya ocupado en
  cualquier sección o categoría inexistente ⇒ error sin escribir; el
  renombre solo de mayúsculas es la misma categoría.

## Memoria del proyecto (codebase-memory)

El repo está indexado en codebase-memory (proyecto
`var-home-neikon-Proyectos-neifinance`) y el índice persiste **en el repo**:
`.codebase-memory/graph.db.zst` (commiteado; no borrar). Ahí viven el grafo
del código y 6 ADR (solo-Tauri, MCP stdio, SQLite+céntimos+huella,
devcontainer Podman, UI sin rastro web, alcance PoC/subagentes).

- Antes de explorar estructura o responder «por qué»: `index_status` +
  `manage_adr(mode="outline")`; para símbolos, `search_graph`/`trace_path`.
- Tras cambios estructurales relevantes: re-indexar con persistencia
  (`index_repository` con `persistence: true`) y commitear el `.zst`
  actualizado en el mismo commit.
- Este `AGENTS.md` sigue siendo la fuente portable de reglas; el ADR es el
  registro de decisiones ligado al grafo. Si difieren, gana el código y se
  corrigen ambos.

## Qué es / arquitectura

**Solo Tauri + Flatpak + MCP. No hay versión web** (decisión del autor,
2026-12-09; la spec antigua en
`docs/superpowers/specs/2026-12-09-neifinance-design.md` describe la web
descartada y quedó marcada como superada).

```
Agente (Unsloth / OpenCode / otro cliente MCP)
        │  MCP por stdio (sin puertos)
        ▼
neifinance-mcp ──┐
                 ├──► neifinance-core (Rust) ──► SQLite en disco (db_path())
App Tauri ───────┘        misma lógica, mismas reglas
```

- Workspace Cargo: `crates/neifinance-core` (lógica única: DB, dinero,
  dedupe), `crates/neifinance-mcp` (binario MCP), `src-tauri` (app).
- Frontend: `ui/index.html`, HTML/CSS/JS vanilla sin build ni dependencias.
  Tauri v2 con `frontendDist: "../ui"` y `bundle.active: false` en Linux;
  `src-tauri/tauri.windows.conf.json` lo activa solo en Windows (NSIS).
- Empaquetado: Flatpak ensamblado a mano con la CLI del host
  (`packaging/build-flatpak.sh`), runtime `org.gnome.Platform//50`
  (ahí vive WebKitGTK 4.1, que Tauri usa en Linux).

## Reglas duras (no negociables sin decisión expresa del autor)

1. **Dinero en céntimos enteros.** En DB `amount_cents > 0` (INTEGER). Euros
   solo como **texto** (`"12,50"` / `"12.5"`) en UI y MCP; la única conversión
   es `parse_amount_to_cents` en core. Nunca floats, nunca redondeo silencioso:
   importe inválido ⇒ error y cero escritura.
2. **Dedupe por huella determinista.** `fingerprint = fnv1a64` hex sobre
   `date|type|amount_cents|concept_norm|note_norm` (norm = trim + minúsculas,
   **solo** eso: no colapsar espacios internos; los `|` de campos libres van
   escapados, con sonda a la huella legada sin escapar para filas viejas).
   Ni `effective_date` ni `section` ni `category` entran en la huella.
   `id` = la huella. Reimportar
   lo mismo ⇒ `Duplicate`, 0 filas nuevas.
3. **Una sola lógica.** App y MCP llaman a `neifinance-core` sin modificarlo
   desde fuera. El agente nunca ejecuta SQL: solo herramientas tipadas.
   `source`: `"manual"` (UI) / `"agent"` (MCP).
4. **Ruta de DB única**, resuelta por `db_path()`: `NEIFINANCE_DB` →
   `$XDG_DATA_HOME/neifinance/neifinance.db` →
   `%LOCALAPPDATA%\neifinance\neifinance.db` (solo Windows) →
   `~/.local/share/neifinance/neifinance.db`. En Flatpak cae en
   `~/.var/app/io.github.Neikon.NeiFinance/data/neifinance/neifinance.db`
   (misma para app y MCP lanzado con `flatpak run --command=`).
5. **Sin toolchain en el host.** Nada de `cargo`/`rustup`/`flatpak-builder`
   instalados en el sistema. Compilar y testear SOLO dentro del devcontainer:
   `./scripts/in-dev.sh '<orden>'`. El empaquetado Flatpak sí usa la CLI de
   Flatpak ya presente en el host (no instala nada).
6. **MCP por stdio, stdout limpio.** Nada de `println!`/`eprintln!` a stdout
   en el servidor (rompe JSON-RPC). Errores de validación/DB ⇒ error de
   herramienta (`isError` + mensaje legible), nunca panic ni error de protocolo.
7. **UI segura y sin rastro web.** Datos de usuario solo vía `textContent`
   (prohibido `innerHTML` con datos). Sin `localStorage`, sin cookies, sin
   analytics, sin CDNs. Tema por defecto el del sistema
   (`@media (prefers-color-scheme: dark)`); la preferencia claro/oscuro,
   la densidad, la escala de texto, la pestaña restaurada, el modo del
   número grande de Presupuesto (`headline_mode`: Real/Según el plan),
   el modo de fecha (`date_mode`: real/efectiva) y el modo de orden por
   sección de Presupuesto (`budget_sort`: manual/€ planeado/€ real/A–Z) se
   guardan en el backend (`ui-settings.json` junto a la DB, vía core),
   nunca en el webview (sin storage web).
8. **Flatpak con permisos mínimos**: wayland, fallback-x11, dri, ipc. Nada de
   `filesystem=home` ni `share=network` sin justificar. No añadir remotes ni
   publicar nada sin que el autor lo pida expresamente.
9. **Idioma:** UI y docs para el autor, en español. Código/comentarios, en el
   estilo del repo (inglés técnico breve donde ya se usa).

## Contrato MCP (lo que cualquier cliente descubre al conectar)

Transporte stdio. Comando vía Flatpak:
`flatpak run --command=neifinance-mcp io.github.Neikon.NeiFinance`
(argv: `["flatpak","run","--command=neifinance-mcp","io.github.Neikon.NeiFinance"]`).

| Herramienta | Entrada | Salida |
|---|---|---|
| `ping` | — | `"pong"` |
| `add_transaction` | `{date: "YYYY-MM-DD", kind: "income\|expense", amount: "12,50", concept, category?, note?, effective_date?, section?}` (`concept` = texto del extracto, obligatorio; `category` = categoría del plan en `section`, debe existir en el plan del mes de la fecha efectiva —crearla antes con `upsert_budget_item`—, sin categoría ⇒ «Otros»; `section`: `ingresos\|needs\|wants\|savings\|non_countable`, coherente con `kind`; categoría exige sección de presupuesto) | JSON `{"id": "...", "inserted": true\|false}` (`false` = duplicado por huella; la huella usa `concept`+`date`, nunca `effective_date`, `section` ni `category`) |
| `update_transaction` | `{id, date, kind, amount, concept, category?, note?, effective_date?, section?}` | JSON del movimiento actualizado (el `id` es la huella: cambia con el contenido, salvo si solo cambian sección y/o categoría); error sin escribir si duplicaría otro o la categoría no existe en el plan efectivo |
| `delete_transaction` | `{id}` | JSON del movimiento borrado incl. `concept`, `category`, `created_at`, `effective_date` y `section` (para `restore_transaction`) |
| `restore_transaction` | `{id, date, kind, amount_cents, concept, category?, note?, effective_date?, section?, source, created_at}` (los campos de `delete_transaction`; restaura exacto aunque la categoría ya no exista en el plan) | `{"ok":true}`; error si ya existe |
| `list_transactions` | `{limit?=20}` | JSON array de movimientos (con `concept`, `category` y `section`: valor o `null`) |
| `get_summary` | — | `{"incomeCents": N, "expenseCents": N, "count": N}` (excluye la sección «No contable») |
| `get_budget` | `{month? "YYYY-MM"}` (defecto: mes actual) | JSON vista del mes: `month`, `planned_income_cents` (suma de las categorías de `ingresos`), `items[]` (section/name —la categoría—/planned_cents/real_cents/synthetic/movements[] con id/date/kind/concept/category/note/amount_cents/effective_date de los movimientos que suman el real; incluye por sección un item sintético «Otros» con `planned_cents: 0` y `synthetic: true` para lo seccionado sin categoría), `buckets[]` por objetivo global (section/target_pct/target_cents/planned_cents/real_cents/consumed_pct/remaining_cents; `target_pct` por defecto 50/30/20, editable en Ajustes de la app —sin herramienta MCP nueva— y con suma exacta 100), `unassigned[]` (movimientos planos sin sección: id/date/kind/concept/category/note/amount_cents/effective_date), `non_countable` (income_cents/expense_cents/difference_cents del mes y movements[] de la sección «No contable», que no suma a nada más) |
| `upsert_budget_item` | `{month, section: "ingresos\|needs\|wants\|savings", name, amount}` | `{"ok":true}` |
| `delete_budget_item` | `{month, section, name}` | `{"ok":true}` |
| `apply_actuals_to_plan` | `{month}` | `{"ok":true, "updated_items": N (solo los que cambian), "unassigned_count": N}` |
| `list_equivalences` | — | JSON array de equivalencias (id/pattern/category/section; el patrón busca en el `concept` bancario y `category` es la categoría destino); memoria del agente: la app no las consume |
| `upsert_equivalence` | `{pattern, category, section}` (`section`: `ingresos\|needs\|wants\|savings`) | `{"ok":true}` |
| `delete_equivalence` | `{pattern, section}` | `{"ok":true}` |
| `list_unassigned` | `{month?}` (defecto: mes actual) | JSON array plano de movimientos del mes sin sección |
| `list_portfolio` | — | JSON vista de cartera: `totalCents`, `savingsCents`, `investmentsCents`, `items[]` (id/section/entity/concept/amountCents) |
| `add_portfolio_item` | `{section: "savings\|investments", entity, concept, amount}` | JSON `{"id": N}` |
| `update_portfolio_item` | `{id, section, entity, concept, amount}` | JSON del ítem actualizado (id/section/entity/concept/amountCents); error si no existe |
| `delete_portfolio_item` | `{id}` | JSON del ítem borrado (id/section/entity/concept/amountCents); error si no existe |

API pública de core (consumir tal cual, no renombrar):
`parse_amount_to_cents(&str)`, `db_path()`, `open_db(&Path)`,
`add_transaction(&Connection, &NewTx, source) -> AddOutcome::{Inserted,Duplicate}`,
`list_transactions(&Connection, limit)`, `summary(&Connection)`,
`validate_new_tx(&NewTx)`, `effective_date_of(&NewTx)`, `category_of(&NewTx)`, `validate_tx_section`,
`validate_non_empty`, `validate_concept_name` (valida nombres de categoría),
`validate_equivalence_section`,
`validate_deleted_tx`, `list_transaction_months`,
`load/save_ui_settings[_from/to]`, `validate_ui_settings` (tipos `UiSettings`), `validate_budget_month/section/amount(...)`,
`budget_view(&Connection, month)` (real), `budget_view_dated(&Connection, month, use_effective)`, `current_month(&Connection)`,
`bucket_targets(&Connection) -> BucketTargets`, `set_bucket_targets(&Connection, &BucketTargets)`,
`validate_bucket_targets(&BucketTargets)` (tipos `BucketTargets` con `needs_pct/wants_pct/savings_pct`; fila única `budget_targets` en DB, sin fila = 50/30/20),
`upsert_budget_item`, `delete_budget_item`, `rename_budget_item(conn, section, old_name, new_name)` (solo app Tauri; renombre global en la sección —meses, movimientos y equivalencias—, error sin escribir si el nombre nuevo está ocupado o el viejo no existe), `reorder_budget_items(conn, month, section, names)` (solo app Tauri; valida mes/sección y el conjunto exacto de nombres, error sin escribir),
`apply_actuals_to_plan` (+`apply_actuals_to_plan_dated`), `list_equivalences`, `upsert_equivalence`,
`delete_equivalence`,
`validate_portfolio_item`, `add_portfolio_item`, `update_portfolio_item`,
`delete_portfolio_item`, `portfolio_view`,
`export_db(&Connection, dest)`, `inspect_backup(&Path) -> BackupInfo`,
`db_counts(&Connection) -> BackupInfo`, `merge_backup(&Connection, path) -> MergeReport`,
`replace_backup(path)`, `now_iso8601()`,
`backup_settings_path()`, `load_backup_settings[_from]`, `save_backup_settings[_to](&BackupSettings)`,
`mark_backup_success(&mut BackupSettings, now)`, `backup_if_due(...) -> BackupOutcome`
(tipos `BackupInfo`, `MergeReport`, `BackupSettings`, `BackupOutcome`; firmas
completas en `crates/neifinance-core/src/lib.rs`).
Ojo: en DB la columna es `type`; `kind` es solo el nombre en Rust/JSON.

## Comandos

```bash
# Tests y builds (solo dentro del devcontainer Podman)
./scripts/in-dev.sh 'cargo test --workspace'
./scripts/in-dev.sh 'cargo build --release'

# Tests de la UI (node ya presente en el host; no instala nada nuevo)
node --test tests/

# Versión/tag de la release que el pipeline calcularía para HEAD
# (YY.MM.DD; sin letra el primer merge del día, luego a/b…)
bash scripts/release-version.sh

# Tests E2E de la UI en navegador real: Playwright headless (Chromium del
# devcontainer) contra ui/index.html con el puente Tauri mockeado en tests/e2e-ui.mjs.
# Desde 2026-12-09 las pruebas de comportamiento de la UI van aquí; las de
# contrato de comandos siguen en los tests de node de arriba. Primera vez:
# instala playwright-core (package.json). OJO: npm dentro del contenedor
# debe usar --cache /tmp/npm-cache o ensucia el workspace (.npm/, .cache/).
./scripts/in-dev.sh 'npm install --cache /tmp/npm-cache && HOME=/tmp node tests/e2e-ui.mjs'

# Smoke del MCP contra el binario del host (DB temporal)
bash scripts/mcp-smoke.sh

# Smoke contra el MCP dentro del Flatpak (DB del sandbox; necesita DB fresca:
# aparta antes neifinance.db a neifinance.db.bak y restaura después)
NEIFINANCE_MCP_CMD='flatpak run --command=neifinance-mcp io.github.Neikon.NeiFinance' \
NEIFINANCE_MCP_USE_DEFAULT_DB=1 bash scripts/mcp-smoke.sh

# Reconstruir el bundle Flatpak (binarios release deben existir en target/)
./packaging/build-flatpak.sh
flatpak install --user --reinstall ./neifinance.flatpak

# Ventana en blanco dentro del Flatpak ⇒ reensamblar con:
FLATPAK_WEBKIT_FIX=1 ./packaging/build-flatpak.sh
```

Notas de entorno:

- `scripts/in-dev.sh` usa `podman run --userns=keep-id` con
  `CARGO_HOME=/work/.cargo-home` sobre el workspace montado. La imagen
  (`neifinance-dev`, 3 GB) se construye una vez: `podman build -t neifinance-dev .devcontainer`.
- `scripts/mcp-smoke.sh` asserta de verdad (19 herramientas exactas, `pong`
  ligado a su respuesta, mismo id en dedupe, importes inválidos sin escribir).
  Si lo tocas, mantén las aserciones ligadas a los `id` de respuesta.
- rmcp despacha peticiones en sesión en concurrencia: respuestas pueden
  salir desordenadas. El smoke usa dos procesos secuenciales por eso mismo.

## Cómo trabajar en este repo

- Una tarea = su commit, con tests que ejerciten comportamiento real
  (DB en memoria vale). Nada de comentarios-espejo ni placeholders sin uso.
- Antes de dar algo por bueno: corre la suite en el contenedor y, si tocas
  el MCP, el smoke. Si tocas Flatpak, reinstala el bundle y verifica la DB
  del sandbox con `sqlite3`.
- Cambios de contrato (herramientas MCP, esquema, `db_path()`): actualiza
  este fichero y `docs/poc-unsloth-test.md` en el mismo commit.
- No commitees: `target/`, `.cargo-home/`, `*.flatpak`, `build-app/`,
  `repo/`, ni la DB del sandbox. La DB es del usuario; trátala como suya.
- Pushes, PRs, merges y publicación del repo Flatpak en GitHub Pages:
  **solo a petición expresa del autor.**

## Deuda conocida

La auditoría del 2026-12-09 (12 findings + omitidos) está **aplicada**:
busy_timeout 5s, escape de `|` en la huella, clamp de `limit` 0..1000,
categoría vacía y año `0000` rechazados, validación antes de abrir la DB
(`validate_new_tx`), orden por fecha del movimiento, parser con separador
de miles (`1.234,56`), tipos serde en core sin espejos en Tauri, schemas
generados fuera de git, CSP mínima, icono en `scalable/apps/`, imagen
pinneada por digest, artefactos web movidos a `docs/history/`. Tests:
70 en core (incl. presupuesto/secciones, equivalencias, backup, categoría/concepto y renombre de categoría) + contrato MCP
(`crates/neifinance-mcp/tests/contract.rs`) + `node --test tests/` para la UI.

Lo que queda, asumido:

- CSP permite `'unsafe-inline'` (script/style inline de la UI actual);
  endurecer si el contenido deja de ser local.
- `scripts/in-dev.sh` monta el workspace con `:z`: la primera ejecución
  reetiqueta los ficheros del repo a `container_file_t` (compartido).
  Verificado inofensivo en esta máquina; si molesta, volver a
  `label=disable` siendo consciente del intercambio.
- Sin WAL: con `busy_timeout` las escrituras simultáneas esperan, no fallan;
  WAL solo haría falta con escritores frecuentes concurrentes.
- El orden de lista es por fecha del movimiento (`date DESC`); a igual
  fecha manda el orden de inserción (`created_at DESC`).
- Portal Flatpak y copia automática externa: sin verificar entre sesiones
  en Linux/Flatpak (falta la comprobación manual del autor; no hay
  automatización GUI fiable). Si el acceso concedido por el portal no
  persiste al reabrir, la copia automática externa fallaría con aviso
  visible y la app abrirá normal: habrá que re-elegir la ruta en Ajustes.
  En Windows/Linux nativo la ruta elegida vale tal cual. No conceder
  `filesystem=home` para esto sin decisión expresa del autor.
- Versión visible en «Acerca de» (`getVersion()`): sale del `version` de
  `tauri.conf.json` grabado al compilar. En release, CI lo sella con la
  `YY.MM.DD` calculada en los dos jobs que compilan la app (`build-binaries`
  Linux y `build-windows`), la misma del tag y Pages. En builds locales
  (devcontainer/bundle manual) queda el placeholder comiteado `0.1.0`:
  sellarlo exigiría estampar antes de `cargo build` en el flujo local.

## Post-PoC (no implementado, no asumas que existe)

- Dependencias vendorizadas para compilar dentro del sandbox de
  `flatpak-builder` en CI (hoy el manifiesto copia los binarios ya
  compilados en el job previo; el ensamblado local sigue siendo manual).
- Confirmación humana por lote para importaciones del agente (bandeja de
  propuestas); en la PoC el MCP escribe directo.
- Importación de CSV bancario con perfil de banco aprendido + clasificación
  por reglas/LLM que solo propone (el código convierte y deduplica).
- Reescritura de la spec web → spec Tauri (la actual quedó superada).

## Decisiones cerradas (no reabrir sin el autor)

- Solo Tauri, sin web. Runtime GNOME 50 (WebKitGTK; coste cero en la máquina
  del autor porque ya lo comparten otras apps).
- MCP por stdio vía `flatpak run --command=`, sin puertos abiertos.
- SQLite en disco como almacén único; nada en el navegador.
- Devcontainer Podman para todo toolchain; host limpio siempre.
