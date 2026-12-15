# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

App de escritorio para Linux: interfaz web (HTML/CSS/JS) dentro del webview
de Tauri, distribuida como Flatpak. Plataforma objetivo única confirmada:
escritorio Linux (el autor usa Bazzite/Plasma 6). Sin versión móvil ni web
publicada.

## Users

- **Usuario principal (hoy, único):** el autor, en uso diario personal en su
  PC de escritorio. Consulta el balance en cualquier momento y, sobre todo,
  cuando cambian sus ingresos o gastos.
- **Audiencia futura (confirmada como intención):** otras personas en
  escritorio Linux, cuando la app se publique (repo Flatpak propio). Sin
  cuentas ni multiusuario en ningún caso confirmado.

## Product Purpose

Control local de las finanzas personales: presupuesto mensual por bloques
(Necesidades 50% / Caprichos 30% / Ahorro 20%) con plan editable mes a mes,
movimientos reales, equivalencias del extracto bancario y desviación
plan-vs-real visible de un vistazo. Éxito = responder «¿cómo va este mes?»
sin restar a mano, y que los datos entren sin curación manual: el humano
apunta el plan a mano y un agente/LLM local mete y clasifica los datos
reales (extractos) resolviendo las equivalencias, con el código
determinista convirtiendo importes y deduplicando.

## Positioning

App **local-first operada por un agente local**: tus datos viven en un
fichero SQLite en tu disco; sin nube, sin cuentas, sin servidor. El agente
(Unsloth, OpenCode u otro cliente MCP) trabaja sobre la app por herramientas
tipadas MCP (stdio, vía `flatpak run --command=neifinance-mcp`); propone
clasificaciones y equivalencias, y el núcleo determinista valida, convierte
a céntimos, deduplica por huella y calcula totales. Un producto en la nube o
una hoja de cálculo no pueden prometer esa combinación; es el mecanismo
diferencial del producto.

## Operating Context

- Escritorio del autor (Linux Bazzite/Plasma 6, Flatpak ya instalado con el
  runtime GNOME 50 compartido por otras apps).
- Flujo real: el autor descarga el CSV de su banco, se lo pasa a su agente
  local (OpenCode/Unsloth en su máquina) y el agente mete los datos;
  las equivalencias («SEGCAIXA» → «Seguro casa») se crean con el agente y
  quedan guardadas en la app.
- El plan presupuestario se mantiene mes a mes: al abrir un mes nuevo se
  copia el anterior; todo se mantiene salvo cambio manual o del agente, en
  cualquier mes (pasado, vigente o futuro).
- Construcción/desarrollo: devcontainer Podman (host limpio, sin toolchain
  instalado en el sistema) y empaquetado Flatpak manual con la CLI del host.

## Capabilities and Constraints

Confirmado e implementado (rama de desarrollo `development`, ya mergeada en `main`):

- Presupuesto mensual con foto por mes; sueldo como cantidad única mensual
  e ingresos adicionales como conceptos (nombre + cantidad mensual).
- Tres bloques con listas de conceptos con nombre + importe mensual
  planificado; objetivos 50/20/30 calculados sobre los ingresos
  planificados (sueldo + extras del plan).
- Desviación por bloque y por concepto (plan vs real), con % consumido,
  cuánto queda/falta y cuánto se excede; movimientos reales agrupados por
  concepto/equivalencia; «Sin asignar» visible y asignable a mano o por el
  agente.
- Botón/herramienta «convertir datos reales en plan»: fija las cantidades
  planificadas a los totales reales del mes (incluido el sueldo si hay
  sueldo real), para rellenar meses pasados y reajustar el vigente.
- Equivalencias en su propia pestaña: guardadas en la app, editables en la
  UI y mantenibles por el agente vía MCP.
- Movimientos con deduplicación determinista por huella
  (fecha+tipo+importe+categoría+nota) e importes siempre en céntimos
  enteros; euros como texto solo en los bordes.
- UI en español, moneda EUR, oscuro automático del sistema, sin cookies ni
  almacenamiento web, datos solo en disco local.

Terminología del producto: **Necesidades (50%)**, **Caprichos (30%)**,
**Ahorro (20%)**, **Sin asignar**, **equivalencia** (texto del extracto →
concepto).

Restricciones duras: ver `AGENTS.md` (reglas 1–9). En resumen: lógica única
en el core compartida por UI y MCP; el agente nunca ejecuta SQL; sin
toolchain en el host; permisos Flatpak mínimos; nada se publica sin petición
expresa del autor.

Sin decidir todavía (no inventar): importación automática de CSV de
extractos (flujo posterior a la equivalencias ya listas), publicación del
repo Flatpak, sincronización entre dispositivos, multi-moneda, presupuestos
por semana/día.

## Brand Commitments

- Nombre: **NeiFinance**. Voz: español directo, montos siempre en formato
  es-ES (€ con separador de miles).
- Estilo visual vinculante: mundo «Libro mayor» (rework impeccable
  2026-12-10, ver `DESIGN.md`) — hoja única rayada sobre neutros
  slate fríos (revisados 2026-12-15),
  serif en titulares, mono en cifras, canales de color por bucket,
  oscuro automático. Layout de Presupuesto: una hoja con asiento de
  cierre del saldo, barra de asignación 50/30/20 y secciones por
  bloque ancladas al objetivo, con conceptos plan-vs-real.
- Confianza por diseño: datos en tu equipo, sin cuenta, sin cookies; el
  tono es de herramienta personal, no de banco ni de dashboard corporativo.

## Evidence on Hand

- `AGENTS.md` — reglas operativas y contrato MCP completo (14 herramientas).
- `docs/superpowers/specs/2026-12-09-presupuesto-design.md` — diseño de la
  sección de presupuesto aprobado por el autor.
- `docs/superpowers/plans/2026-12-09-presupuesto.md` — plan de implementación
  ejecutado (6 tareas, revisiones por tarea incluidas).
- `docs/poc-unsloth-test.md` — prueba real con Unsloth: conexión MCP, altas,
  deduplicación y totales OK (tabla de resultados rellenada).
- `docs/skills-y-plugins.md` — inventario de skills/plugins del entorno.
- `.impeccable/critique/` — crítica UI/UX 2026-12-09 (17/40) con findings.
- Sin testimonios, benchmarks ni métricas de usuarios: no fabricarlos.

## Product Principles

1. **Tus datos en tu disco.** Local-first siempre: sin nube, sin cuentas;
   la base de datos es un fichero tuyo que puedes copiar como backup.
2. **El agente propone, el código dispone.** Conversión de importes,
   deduplicación y cálculo son deterministas; el LLM clasifica y propone
   equivalencias, nunca transcribe cifras de memoria.
3. **El plan manda y la desviación se ve.** Cada mes tiene su foto; los
   objetivos 50/20/30 salen de los ingresos planificados y lo real se
   compara contra ellos, en euros y en %.
4. **Entrada sin fricción.** Las equivalencias se resuelven una vez y se
   aplican siempre; lo no clasificado queda visible en «Sin asignar», no
   escondido ni perdido.
5. **Sobrio como una herramienta.** Precisión y escaneabilidad por encima
   de decoración; el distintivo está en el modelo (plan/real/agente), no en
   el adorno.

## Accessibility & Inclusion

- Contraste AA en tema claro y oscuro; modo oscuro automático siguiendo
  al sistema por defecto, con forzado claro/oscuro, densidad y escala de
  texto guardados en el backend (`ui-settings.json` vía core, decisión
  del autor 2026-12-10; nada en el webview).
- Sin necesidades de accesibilidad específicas declaradas por el autor más
  allá de esto; foco visible y blancos táctiles correctos quedan como
  exigencia de las revisiones UI (pendiente cerrar finding de foco claro).
