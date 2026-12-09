# NeiFinance — Diseño (spec)

> **Superada por decisión Tauri 2026-12-09:** ver plan PoC
> `.superpowers/sdd/2026-12-09-neifinance-poc-tauri-mcp/` — la dirección
> vigente es Tauri + MCP sobre SQLite, no la web estática descrita abajo.

> Estado: **pendiente de aprobación del mockup** ([`mockup.html`](/home/neikon/Proyectos/neifinance/mockup.html)).
> Nada de esto es código de la app todavía.

## Qué es

Web app estática (*local-first*) de finanzas personales: se sirve desde GitHub Pages
(`https://github.com/Neikon/neifinance`) y **todos los datos se quedan en el navegador**
del usuario (`localStorage`). Sin servidor, sin cuenta, sin backend, sin dependencias.

## Requisitos transversales

- **Modo oscuro automático:** el tema sigue al sistema operativo/navegador vía
  `prefers-color-scheme` (CSS, sin JS y sin guardar preferencia). Claro y oscuro
  comparten tokens; ambos deben cumplir contraste AA. En v1 no hay interruptor manual:
  si se pide después, su preferencia viviría en `localStorage`, nunca en una cookie.
- **Sin cookies:** la app no crea, lee ni necesita **ninguna cookie** (ni de sesión, ni
  de tracking, ni de preferencias). Tampoco analytics ni CDNs de terceros que las
  establezcan. El único almacenamiento es `localStorage` para tus datos financieros.
  Verificación: buscar `document.cookie` en el código debe dar cero resultados, y abrir
  la app no debe emitir `Set-Cookie`.

## Usuario y momento de uso

Una sola persona (uso personal), en escritorio o móvil, que quiere responder en segundos:
¿Cuánto tengo? ¿En qué se va? ¿Cuánto he ahorrado este mes? Modo *Operate*: escaneable,
sin adornos. Idioma de la UI: español. Moneda por defecto: EUR.

## Objetivos / no-objetivos

**Objetivos (v1)**

- Registrar ingresos y gastos (fecha, importe, categoría, cuenta, nota) y verlos al instante.
- Panel: saldo total y por cuenta, ingresos/gastos del mes, ahorro, gráfico 6 meses,
  gasto por categoría, movimientos recientes.
- Lista de movimientos filtrable (texto, mes, categoría), con editar/borrar.
- Backup: exportar/importar JSON (copia completa) y CSV (para hoja de cálculo).
- **Que un agente/LLM pueda meter datos** de forma fiable y sin romper la app (ver §Agentes).

**No-objetivos (fuera de v1)**

- Sincronización entre dispositivos, cuentas de usuario, servidor propio.
- Conexión bancaria automática, OCR de tickets, presupuestos/alertas (fase 2 si se pide).
- Cifrado con contraseña (se decide en fase 2; v1 avisa del riesgo y empuja backup exportado).
- Frameworks SPA / build: la app es HTML+CSS+JS vanilla con módulos ES. GitHub Pages lo sirve tal cual.

## Modelo de datos (v1)

Todo importe es **entero en céntimos** (`amountCents`); nunca flotantes. La UI y la CLI
aceptan euros como texto (`"12,50"` o `"12.50"`) y convierten una sola vez.

```jsonc
{
  "version": 1,
  "transactions": [{
    "id": "uuid", "date": "2026-12-09",          // ISO yyyy-mm-dd
    "type": "expense",                            // income | expense
    "amountCents": 1250,                          // > 0 siempre
    "categoryId": "...", "accountId": "...",
    "note": "Supermercado",
    "source": "agent",                            // manual | import | agent
    "createdAt": "ISO", "updatedAt": "ISO"
  }],
  "categories": [{"id":"...","name":"Comida","kind":"expense"}],  // income|expense|both
  "accounts":   [{"id":"...","name":"Cuenta principal","initialBalanceCents":0}]
}
```

- Clave en `localStorage`: `neifinance.v1`. Copia previa a cada import: `neifinance.v1.backup`.
- Saldos se calculan, nunca se guardan (fuente única: movimientos + saldo inicial).

## Agentes: tres vías de entrada (todas validadas y confirmables)

Un agente **no puede** escribir en el `localStorage` de otro origen por sí solo; por eso:

1. **CLI sobre el fichero exportado** (`scripts/neifinance.mjs`, Node sin dependencias):
   `add/list/summary/export-csv --file neifinance-export.json`. El agente trabaja en el repo
   local; el humano importa el fichero en la app (con preview). También genera un enlace `#add=`.
2. **API en página** (`window.NeiFinance`) para agentes que automatizan el navegador:
   `addTransaction(input)`, `addTransactions(list)`, `listTransactions(filter)`,
   `updateTransaction(id, patch)`, `deleteTransaction(id)`, `getSummary(month)`,
   `exportData()`, `importData(data, {mode})`. Devuelve `{ok, data|error}`; emite
   `CustomEvent("neifinance:data-changed")`. La misma validación que la UI: el agente
   no puede crear un estado que la UI no podría crear.
3. **Enlace de alta** `#add=<base64url JSON>`: al abrirlo, la app muestra vista previa
   (qué se añadirá) y **nunca guarda sin clic explícito**. Seguridad: un enlace ajeno no
   puede escribir datos en silencio vía `postMessage` ni hash.

Descubrimiento: `AGENTS.md` en la raíz (cómo añadir datos, esquema, ejemplos, reglas),
`llms.txt` que apunta a él, y `schema/neifinance.schema.json` (JSON Schema del export v1)
para que el agente valide antes de tocar nada.

## Riesgos que la spec sí cubre (Review Focus del plan)

1. Importe flotante o con coma decimal (`12,50`) → céntimos enteros; la conversión se testea.
2. Import JSON corrupto/duplicado/parcial → validación atómica completa antes de tocar
   el estado; errores por fila, sin escritura a medias; backup previo siempre.
3. `localStorage` lleno o JSON corrupto al arrancar → fallback a vacío + aviso, sin crash.
4. Enlace `#add=` malicioso → confirmación explícita, origen del dato visible (`source`).
5. Nota/categoría con HTML → se pinta con `textContent`, jamás `innerHTML` con datos de usuario.

## Decisiones tomadas por el constructor (revisables al aprobar el mockup)

- Vanilla sin dependencias ni build (Pages sirve la raíz; cero tooling que mantener).
- `localStorage` en v1 (suficiente para finanzas personales; IndexedDB solo si el volumen lo pide).
- Una sola moneda por instalación en v1 (EUR), campo `currency` en el esquema desde el día 1.
- Tests con el runner integrado de Node (`node --test`), sin Jest ni framework de UI.

## Fases

1. **v1** — lo de arriba. 2. **Después, solo si se pide**: presupuestos por categoría,
recurrentes, multi-moneda real, cifrado de export, PWA/instalable, sync manual por fichero.
