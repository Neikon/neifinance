# Skills y plugins del entorno

Inventario vivo de las skills y plugins/MCP disponibles en esta máquina
(OpenCode) y cuáles se han usado en NeiFinance. Fecha: 2026-12-09.
Si instalas o quitas algo, actualiza este fichero en el mismo cambio.
Las reglas del *proyecto* viven en [`AGENTS.md`](../AGENTS.md); esto es solo
el catálogo de herramientas del entorno.

## Usadas en la PoC de NeiFinance

| Skill / plugin | Qué hace | Cuándo se dispara | Uso aquí |
|---|---|---|---|
| `using-superpowers` | Meta-regla: invocar la skill relevante **antes** de actuar (si hay ≥1% de que aplique) | Automática, al inicio de cada conversación | Gobernó toda la sesión |
| `impeccable` | Diseño/revisión de interfaces: mockups, jerarquía, oscuro, detector antipatrones | «diseña/revisa esta UI» | Mockup aprobado (`docs/history/mockup.html`) + detector de diseño |
| `writing-plans` | Planes de implementación tarea a tarea con tests y review focus | Tras tener spec/diseño, antes de codificar | Plan PoC: `docs/superpowers/plans/2026-12-09-neifinance-poc-tauri-mcp.md` |
| `subagent-driven-development` | Un subagente implementador + un revisor por tarea; ledger y fix rounds | Plan aprobado + ejecución con subagentes | Tasks 1–6 ejecutadas así (2 fix rounds) |
| `finishing-a-development-branch` | Verificar tests y presentar opciones de cierre de rama | Al terminar la implementación | Suite en verde + menú de opciones (pendiente de decisión) |
| `codebase-memory` | Grafo del código vía MCP: buscar símbolos, trazar llamadas, ADR | «explora el codebase / quién llama a X / registra esta decisión» | Índice persistido en `.codebase-memory/graph.db.zst` + 6 ADR |
| `ponytail` (nivel full) | Modo «dev perezoso»: cambio mínimo completo, sin sobre-ingeniería | Explícito: `/ponytail lite\|full\|ultra`, «sé perezoso» | Activo en toda la sesión |

## Resto del catálogo de skills (disponibles, no usadas aquí)

Proceso (paquete Superpowers):

- `brainstorming` — antes de crear cualquier feature o comportamiento nuevo.
- `systematic-debugging` — ante cualquier bug/test que falla, antes de proponer fixes.
- `test-driven-development` — antes de escribir código de feature/bugfix.
- `executing-plans` — ejecutar un plan en la sesión actual (alternativa a subagentes).
- `dispatching-parallel-agents` — 2+ tareas independientes en paralelo.
- `requesting-code-review` / `receiving-code-review` — pedir/recibir revisión de código con rigor.
- `verification-before-completion` — antes de afirmar «terminado/funciona»: correr y mostrar evidencia.
- `using-git-worktrees` — aislamiento con worktrees al empezar feature work.
- `writing-skills` — crear/editar/verificar skills nuevas.
- `diagnosing-superpowers` — diagnosticar sesiones Superpowers que fueron mal.

Familia Ponytail (reportes de un solo uso, no cambian código):

- `ponytail-audit` — auditoría de todo el repo (bugs, deuda, qué borrar).
- `ponytail-debt` — lista los atajos `shortcut:`/`ponytail:` diferidos.
- `ponytail-gain` — ahorros medidos de ponytail.
- `ponytail-help` — referencia rápida de niveles y comandos.
- `ponytail-review` — revisión de calidad de un cambio concreto.

Otras:

- `opencode` — preguntas sobre OpenCode (config, agentes, MCP, CLI, SDK…).
- `report` — publicar un issue de OpenCode con diagnósticos vía GitHub CLI.
- `arreglo-recetas-notion` — limpiar recetas en Notion («| food recipes»); no aplica a este repo.
- `browser` — **no disponible ahora**: las herramientas de navegador in-app
  fueron retiradas del catálogo en esta sesión; no contar con ellas.

## Plugins y servidores MCP configurados en esta máquina

| Plugin / servidor | Tipo | Para qué | Uso en NeiFinance |
|---|---|---|---|
| `codebase-memory-mcp` | Local (`~/.local/bin/codebase-memory-mcp`) + plugin `cbm-augment.ts` | Grafo de conocimiento del código (17 herramientas), ADR, cobertura de índice | ✅ Índice + ADR (ver `AGENTS.md`, «Memoria del proyecto») |
| Notion MCP | Remoto (`mcp.notion.com`) | Leer/editar páginas de Notion | ❌ No usado (es de las recetas) |
| pCloud MCP | Remoto (`mcp.pcloud.com`) | Ficheros en pCloud | ❌ No usado |
| Superpowers (npm) | Skills de proceso vía `git-superpowers` | TDD, planes, subagentes, worktrees, review | ✅ Es el origen de las skills de proceso de arriba |
| T3 Code (host) | Herramientas del harness | Delegación entre providers, PR linking, previews | ❌ No usado (subagentes nativos) |

Dónde vive cada cosa en esta máquina (orientativo):

- Skills propias del usuario: `~/.config/opencode/skills/` (p. ej. `codebase-memory`, `arreglo-recetas-notion`).
- Skills de terceros: `~/.opencode/skills/impeccable`.
- Plugins de OpenCode: `~/.config/opencode/plugins/` (`cbm-augment.ts`).
- Config MCP: `~/.config/opencode/opencode.jsonc`, sección `mcp`.

## Convenciones al añadir skills/plugins

1. Probar la skill en una tarea real pequeña antes de fiarse de ella en serio.
2. Apuntar aquí: nombre, origen (quién la mantiene), qué dispara su uso y
   dónde vive en disco. Una línea en la tabla basta.
3. Si una skill contradice una regla de [`AGENTS.md`](../AGENTS.md), gana
   `AGENTS.md` en este repo — y se anota la discrepancia aquí.
