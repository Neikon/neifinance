---
name: NeiFinance
description: Libro mayor personal — hoja de cuentas 50/30/20 en escritorio Linux
colors:
  slate-bg: "#eef2f6"
  slate-surface: "#ffffff"
  ink: "#0f172a"
  muted: "#475569"
  line: "#c3cedb"
  accent: "#146c43"
  accent-hover: "#0f5937"
  on-primary: "#ffffff"
  expense: "#b3261e"
  income: "#146c43"
  track: "#e2e8f0"
  selection: "#dbe5f0"
  focus-ring: "#33526b"
  nav-selected: "#e8edf3"
  neutral-bg: "#e8edf3"
  ok-bg: "#dfeadd"
  err-bg: "#f7e3de"
  bucket-needs: "#33526b"
  bucket-wants: "#7a3b2e"
  bucket-savings: "#146c43"
  bucket-income: "#146c43"
  chart-1: "#33526b"
  chart-2: "#146c43"
  chart-3: "#7a3b2e"
  chart-4: "#8a6d3b"
  chart-5: "#5d6b48"
  chart-6: "#8d8574"
  slate-bg-dark: "#0b0f19"
  slate-surface-dark: "#111827"
  ink-dark: "#f1f5f9"
  muted-dark: "#94a3b8"
  line-dark: "#2b3a4f"
  accent-dark: "#4cc38a"
  accent-hover-dark: "#63d69c"
  on-primary-dark: "#10130d"
  expense-dark: "#e0705a"
  income-dark: "#4cc38a"
  track-dark: "#1e293b"
  selection-dark: "#2b3a4f"
  focus-ring-dark: "#9db8cc"
  nav-selected-dark: "#1e293b"
  neutral-bg-dark: "#1e293b"
  ok-bg-dark: "#1e3324"
  err-bg-dark: "#382027"
  bucket-needs-dark: "#82b4e0"
  bucket-wants-dark: "#d89a84"
  bucket-savings-dark: "#4cc38a"
  bucket-income-dark: "#4cc38a"
  chart-1-dark: "#82b4e0"
  chart-2-dark: "#4cc38a"
  chart-3-dark: "#d89a84"
  chart-4-dark: "#c8a86a"
  chart-5-dark: "#a9bc8e"
  chart-6-dark: "#b0a894"
typography:
  display:
    fontFamily: "ui-serif, Georgia, 'Noto Serif', serif"
    fontSize: "1.5rem"
    fontWeight: 700
    letterSpacing: "-0.02em"
  logo:
    fontFamily: "ui-serif, Georgia, 'Noto Serif', serif"
    fontSize: "1.3rem"
    fontWeight: 700
  headline:
    fontFamily: "ui-serif, Georgia, 'Noto Serif', serif"
    fontSize: "1.15rem"
    fontWeight: 700
  title:
    fontFamily: "ui-serif, Georgia, 'Noto Serif', serif"
    fontSize: "1.05rem"
    fontWeight: 700
  balance:
    fontFamily: "ui-serif, Georgia, 'Noto Serif', serif"
    fontSize: "2.1rem"
    fontWeight: 750
    letterSpacing: "-0.02em"
  guidance:
    fontFamily: "ui-serif, Georgia, 'Noto Serif', serif"
    fontSize: "1.25rem"
    fontWeight: 750
    letterSpacing: "-0.02em"
  body:
    fontFamily: "system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "16px"
    lineHeight: 1.45
  body-sm:
    fontFamily: "system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "0.95rem"
    lineHeight: 1.45
  label:
    fontFamily: "system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "0.9rem"
    fontWeight: 600
  meta:
    fontFamily: "system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "0.82rem"
    fontWeight: 600
  ledger-cols:
    fontFamily: "ui-monospace, 'DejaVu Sans Mono', 'Noto Sans Mono', monospace"
    fontSize: "0.8rem"
  tag:
    fontFamily: "system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "0.78rem"
    fontWeight: 600
  figure:
    fontFamily: "ui-monospace, 'DejaVu Sans Mono', 'Noto Sans Mono', monospace"
    fontSize: "0.95rem"
  figure-sm:
    fontFamily: "ui-monospace, 'DejaVu Sans Mono', 'Noto Sans Mono', monospace"
    fontSize: "0.92rem"
  note:
    fontFamily: "system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "0.88rem"
  note-sm:
    fontFamily: "system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "0.85rem"
  month-sm:
    fontFamily: "ui-serif, Georgia, 'Noto Serif', serif"
    fontSize: "1rem"
    fontWeight: 700
  donut-center:
    fontFamily: "ui-monospace, 'DejaVu Sans Mono', 'Noto Sans Mono', monospace"
    fontSize: "13px"
rounded:
  hairline: "3px"
  kbd: "4px"
  sheet: "6px"
  sm: "8px"
  md: "10px"
  pill: "99px"
spacing:
  sm: "8px"
  md: "16px"
  lg: "20px"
  xl: "24px"
components:
  button-primary:
    backgroundColor: "{colors.accent}"
    textColor: "{colors.on-primary}"
    rounded: "{rounded.md}"
    padding: "10px 18px"
  button-primary-hover:
    backgroundColor: "{colors.accent-hover}"
    textColor: "{colors.on-primary}"
    rounded: "{rounded.md}"
    padding: "10px 18px"
  button-ghost:
    backgroundColor: "{colors.slate-surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    padding: "9px 16px"
  button-delete:
    backgroundColor: "transparent"
    textColor: "{colors.expense}"
    rounded: "{rounded.sm}"
    padding: "6px 10px"
  card-panel:
    backgroundColor: "{colors.slate-surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.sheet}"
    padding: "20px"
  input-text:
    backgroundColor: "{colors.slate-surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.sm}"
    padding: "0.35rem 0.5rem"
  nav-tab:
    backgroundColor: "transparent"
    textColor: "{colors.muted}"
    rounded: "{rounded.md}"
    padding: "8px 14px"
  nav-tab-active:
    backgroundColor: "{colors.nav-selected}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    padding: "8px 14px"
  alloc-bar:
    backgroundColor: "{colors.track}"
    rounded: "{rounded.hairline}"
    height: "16px"
  tag-pill:
    backgroundColor: "transparent"
    textColor: "{colors.muted}"
    rounded: "{rounded.pill}"
    padding: "1px 8px"
---

# Design System: NeiFinance

## Overview

**Creative North Star: "Libro mayor"**

NeiFinance es una libreta de cuentas doméstica llevada con tinta sobre papel: una sola hoja rayada por tema, titulares en serif de contable, cifras en mono alineadas como columnas de un libro mayor, y el cierre del mes escrito como un asiento de cierre (etiqueta, línea de puntos, cifra, doble filete). Nada de dashboard fintech: la app vive en el escritorio del autor, guarda todo en su disco y se abre para responder una pregunta («¿cómo va este mes?»).

El mundo se rediseñó en la ronda impeccable de 2026-12-10 sustituyendo el sistema salvia de tarjetas. Esa decisión es la vigente: quien lea este fichero debe seguir estos tokens, no los anteriores. La ronda del 2026-12-15 sustituyó los neutros cálidos por slate frío (sin tocar la semántica: verde asiento, rojo de exceso y canales de bucket) y subió Necesidades en oscuro a `#82b4e0` para que la cabecera no se lea apagada.

**Key Characteristics:**

- Slate frío (`#eef2f6` de fondo, hoja blanca `#ffffff`) en claro; tinta slate (`#0b0f19`/`#111827`) en oscuro. Conmutación solo por `prefers-color-scheme`.
- Serif (`ui-serif, Georgia, "Noto Serif"`) en titulares, wordmark, mes y saldo; mono (`ui-monospace, "DejaVu Sans Mono"`) en toda cifra y nombre de concepto; `system-ui` solo en prosa de ayuda.
- Una hoja por pantalla de trabajo (Presupuesto = una sola `.sheet` con secciones rayadas). Inversiones/Ajustes conservan paneles con el mismo radio y sombra de token.
- El color identifica bucket (pizarra/ ciruela/ verde) en titulares y en la barra de asignación; el rojo `#b3261e` aparece solo en el punto exacto de exceso o gasto.
- Texto siempre en español, directo, sin jerga bancaria ni marketing.

## Colors

### Primary

- **Verde asiento** (`{colors.accent}` / `{colors.accent-dark}`): acción primaria e ingreso/positivo. Es el verde del bucket Ahorro y del gráfico; no es un acento decorativo libre.

### Secondary

- **Rojo de exceso** (`{colors.expense}` / `{colors.expense-dark}`): gasto, exceso sobre objetivo y acción destructiva. Nunca celebra progreso (superar el ahorro no es rojo).

### Neutral

- **Fondo** (`{colors.slate-bg}` / `{colors.slate-bg-dark}`): fondo de la ventana (la mesa bajo la hoja).
- **Superficie** (`{colors.slate-surface}` / `{colors.slate-surface-dark}`): la hoja, cabecera e inputs.
- **Tinta** (`{colors.ink}` / `{colors.ink-dark}`): texto principal y valores.
- **Apagado** (`{colors.muted}` / `{colors.muted-dark}`): etiquetas, metadatos y texto secundario (≥4,5:1 sobre superficie en ambos temas).
- **Línea** (`{colors.line}` / `{colors.line-dark}`): filetes y separadores decorativos; los bordes de controles usan `--muted` (≥3:1) porque el filete decorativo no alcanza 3:1 ni pretende identificar controles.
- **Vía** (`{colors.track}` / `{colors.track-dark}`): fondo de la barra de asignación y del donut; el relleno (acento/bucket/exceso) contrasta ≥3:1 contra ella y el valor va siempre en texto.
- **Selección y foco**: la selección de texto usa `--accent`/`--accent-ink` (sin token `--selection`); anillo de foco de 3px en `--focus-ring` (pizarra en claro, celeste en oscuro).

### Bucket channels

Cada bloque tiene su color de canal, usado solo en el titular de sección, la barra de asignación y el relleno de consumo: Necesidades `{colors.bucket-needs}` (pizarra), Caprichos `{colors.bucket-wants}` (ciruela), Ahorro e Ingresos `{colors.bucket-savings}` / `{colors.bucket-income}` (verde). En oscuro se aclaran para mantener ≥5:1 sobre superficie. Necesidades en oscuro usa `#82b4e0` (8,07:1 sobre `{colors.slate-surface-dark}`): más saturado que el antiguo `#8fb0c9` (7,79:1) para igualar el peso percibido de los otros canales sin perder contraste.

### Named Rules

**The Ledger Rule.** Las cifras mandan: toda cantidad en mono tabular es-ES, alineada en columnas. Si un número no está en mono, no es una cifra.

**The Excess Rule.** El rojo significa «sale o sobra» y aparece solo en el punto del exceso/gasto/borrado, nunca como fondo decorativo ni para celebrar.

**The Chart Rule.** Los gráficos circulares de Inversiones (`.donut-*`) usan `--chart-1`..`--chart-6` (pizarra, verde, ciruela, ocre, oliva, taupe), todos ≥3:1 contra superficie en claro y ≥7:1 en oscuro. Máximo 5 trozos propios + «Otros». La barra de asignación de Presupuesto usa los canales de bucket, no esta escala.

## Typography

**Display Font:** `ui-serif, Georgia, "Noto Serif", serif` (serif del sistema, sin descargas)
**Body Font:** `system-ui, -apple-system, "Segoe UI", sans-serif`
**Figure Font:** `ui-monospace, "DejaVu Sans Mono", "Noto Sans Mono", monospace`

**Character:** El contraste serif↔mono es la identidad tipográfica: mano de contable en los titulares, columnas de libro mayor en las cifras. Cero fuentes web: la app funciona offline en un webview.

### Hierarchy

- **Display** (700, 1.5rem, −0,02em): h1.
- **Balance** (750, 2.1rem): la cifra del cierre del mes (`.balance`).
- **Guidance** (750, 1.25rem): variante guía del saldo sin plan.
- **Logo/Headline** (700, 1.3rem / 1.15rem): wordmark y etiqueta de mes.
- **Title** (700, 1.05rem): titulares de sección en serif; los de bucket van en su color de canal y en mayúsculas.
- **Body** (400, 16px/1.45) y **Body-sm** (0,95rem): prosa y tablas.
- **Label** (600, 0,9rem): navegación y botones.
- **Figure** (mono, 0,95rem) / **Figure-sm** (0,92rem): cifras y nombres de concepto.
- **Meta** (600, 0,82rem), **Tag** (600, 0,78rem), notas (0,88/0,85rem), **Ledger-cols** (mono, 0,8rem): cabecera única de columnas de la hoja.

### Named Rules

**The Tabular Rule.** Todo importe usa mono tabular y formato es-ES. Las columnas de cifras deben alinear dígitos como un libro mayor, nunca bailar al refrescar.

## Layout

Contenedor centrado de máximo 1600px; cabecera a todo ancho con wordmark, píldora de confianza («Datos en tu equipo · sin cuenta», forma corta bajo 900px), pestañas a la derecha y botón «Atajos». Presupuesto es **una sola hoja** (`.sheet`): monthnav, asiento de cierre del saldo (etiqueta + línea de puntos + cifra + doble filete), barra de asignación 50/30/20, y secciones rayadas Ingresos → Necesidades → Caprichos → Ahorro → Sin asignar. Las filas de concepto se leen en una línea si caben; si no, las cifras envuelven bajo el nombre (nunca se parte el nombre). La ventana por defecto es 800×600 (Tauri): el cierre y la asignación se ven sin scroll; los conceptos continúan en la misma hoja.

## Elevation & Depth

La hoja lleva la sombra ambiental del token `--shadow` (suave, azulada en claro; negra en oscuro). El resto de superficies sigue plano por tono/borde. No se inventan sombras ad-hoc por pantalla: o es el token `--shadow`, o no hay sombra.

## Shapes

Radio de hoja 6px, 3px en la barra de asignación, 4px en `kbd`, 8px en inputs, 10px en botones/pestañas, píldora (99px) en etiquetas y en la píldora de confianza. Filetes de 1px en `--line`; doble filete de 3px bajo el saldo.

## Components

### Buttons

- **Primary:** fondo verde asiento, texto blanco (tinta en oscuro), radio 10px, padding 10px 18px. Escaso: una acción primaria por pantalla («Convertir a plan», «Fusionar», «Confirmar»).
- **Ghost:** superficie con borde de línea para el resto de acciones.
- **Delete (×):** glifo en rojo de exceso; si el concepto tiene movimientos, la etiqueta visible lo dice («× 3») y el `title` explica que pasarán a «Sin asignar».
- **Borrado:** una sola política — instante + «Deshacer» (10s en filas simples; pegajoso sin caducidad en operaciones de barrido como Convertir o asignar). Confirmación inline solo donde el alcance es múltiple y no reversible de un gesto (varios destinos de equivalencia, aplicar reales, reemplazar/importar, con foco inicial en Cancelar).

### Allocation bar (componente firma)

Una barra segmentada bajo el saldo: el ancho de cada parte es su objetivo sobre el ingreso planificado (50/30/20) y el relleno es lo real consumido de ese objetivo, en su color de canal; si lo real supera el objetivo, el relleno pasa a rojo de exceso. Debajo, una línea de clave lo explica. Oculta sin ingreso planificado.

### Rows

- Filas separadas por filete superior dentro de la hoja; nombre en mono a la izquierda, cifras a la derecha. La **cifra planificada es el botón de edición** (subrayado punteado + «✎»): clic o Enter abre el input en su lugar; Enter guarda, Esc cancela, salir del campo también guarda y todo guardado de plan/sueldo deja «Deshacer».
- El ratio de cada fila es Real/Planificado con la diferencia en texto («quedan…», «exceso…»); la frase completa vive en el tooltip y en el texto sr-only asociado por `aria-describedby`.
- Cabeceras de bucket ancladas al **objetivo**: consumido % y quedan/exceso contra objetivo; el plan aparece solo como nota apagada («Plan X · N % del objetivo»).

### Inputs / Fields

- Fondo de superficie, borde en `--muted` (identificable ≥3:1), radio 8px. Importes (`.amt`) a la derecha en mono. Todos los `<select>` usan `.ledger-select` (sin flecha nativa, chevron SVG por tema, mono, 36px); en `forced-colors` se restaura el select nativo. Las etiquetas de tipo de «Sin asignar» llevan color semántico sobre tinte («Ingreso» verde/`--ok-bg`, «Gasto» rojo/`--err-bg`, ≥4,5:1 en ambos temas), siempre con el texto presente.
- **Error:** el campo lleva el texto específico (`aria-invalid` + `aria-describedby`, con foco de vuelta solo si el guardado fue por Enter/botón); la barra global dice solo «Revisa el campo marcado.». Los errores desconocidos del backend se muestran como genérico español («No se pudo completar…») con el texto técnico en el `title` del aviso, nunca como copia visible.

### Navigation

Pestañas de texto a la derecha del wordmark; activa con fondo `--nav-selected`. `Alt+1…5` cambian (también dentro de campos), `←/→` en la tablist, `/` busca en Movimientos, `Alt+←/→` cambia de mes en Presupuesto y `Alt+M` abre el alta. Todo visible en el panel «Atajos» de la cabecera.

### Preferences (Apariencia, Ajustes)

Tema (sistema/claro/oscuro), densidad (cómoda/compacta), escala de texto (100/112/125 %) y restauración de la última pestaña. Se persisten con `save_ui_settings` de core en `ui-settings.json` junto a la DB y se aplican con `data-theme`/`data-density`/`data-fontscale` en `<html>` al arrancar. El servidor MCP no las toca.

## Do's and Don'ts

### Do:

- **Do** mantener toda cifra en mono tabular es-ES (The Tabular Rule).
- **Do** anclar cada cabecera de bucket a un único denominador visible (el objetivo); el plan, atenuado.
- **Do** usar el tema del sistema por defecto (`prefers-color-scheme`) y permitir forzar claro/oscuro desde Ajustes; la preferencia se guarda en el backend (`ui-settings.json` vía core), nunca en el webview. Claro y oscuro comparten estructura; el override va por `[data-theme]` duplicando los tokens (CSS plano no comparte bloque entre media query y atributo). Densidad compacta y escala de texto 100/112/125% son también preferencias backend (`data-density` / `data-fontscale` en `<html>`).
- **Do** usar el rojo solo en el exceso/gasto/borrado (The Excess Rule).
- **Do** dejar que la hoja mande: una sola sombra de token, filetes en vez de tarjetas anidadas.

### Don't:

- **Don't** meter fuentes web, iconos de librería o CDNs: la app es offline y del sistema (pilas serif/mono/sans locales).
- **Don't** usar sombras ad-hoc fuera del token `--shadow`, ni gradientes decorativos.
- **Don't** mostrar importes del backend sin mapear a español visible, ni duplicar el mismo error en campo y barra global.
- **Don't** usar la terracota ni el rojo de exceso para celebrar progreso (ahorrar más del objetivo es verde).
- **Don't** añadir cookies, almacenamiento web ni tracking: la confianza del producto es local.
