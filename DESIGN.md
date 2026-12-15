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

<!-- impeccable:design-map -->
Name: NeiFinance
Colors: primary: accent #146c43; tertiary: expense #b3261e; neutral: slate-bg #eef2f6; neutral: ink #0f172a
Fonts: ui-serif (display, logo, headline, title, balance, guidance, month-sm); system-ui (body, body-sm, label, meta, tag, note, note-sm); ui-monospace (ledger-cols, figure, figure-sm, donut-center)
Spacing: sm 8px, md 16px, lg 20px, xl 24px
Radius: hairline 3px, kbd 4px, sheet 6px, sm 8px, md 10px, pill 99px
North Star: "Libro mayor"
Rules:
- The Ledger Rule. Las cifras mandan: toda cantidad en mono tabular es-ES, alineada en columnas.
- The Excess Rule. El rojo significa «sale o sobra» y aparece solo en el punto del exceso/gasto/borrado, nunca como fondo decorativo ni para celebrar.
- The Chart Rule. Los gráficos circulares de Inversiones (`.donut-*`) usan `--chart-1`..`--chart-6` (pizarra, verde, ciruela, ocre, oliva, taupe), todos ≥3:1 contra superficie en claro y ≥7:1 en oscuro.
- The Tabular Rule. Todo importe usa mono tabular y formato es-ES.
Don't:
- Don't meter fuentes web, iconos de librería o CDNs: la app es offline y del sistema (pilas serif/mono/sans locales).
- Don't usar sombras ad-hoc fuera del token `--shadow`, ni gradientes decorativos.
- Don't mostrar importes del backend sin mapear a español visible, ni duplicar el mismo error en campo y barra global.
- Don't usar la terracota ni el rojo de exceso para celebrar progreso (ahorrar más del objetivo es verde).
- Don't añadir cookies, almacenamiento web ni tracking: la confianza del producto es local.
Do:
- Do mantener toda cifra en mono tabular es-ES (The Tabular Rule).
- Do anclar cada cabecera de bucket a un único denominador visible (el objetivo); el plan, atenuado.
- Do usar el tema del sistema por defecto (`prefers-color-scheme`) y permitir forzar claro/oscuro desde Ajustes; la preferencia se guarda en el backend (`ui-settings.json` vía core), nunca en el webview.
- Do usar el rojo solo en el exceso/gasto/borrado (The Excess Rule).
- Do dejar que la hoja mande: una sola sombra de token, filetes en vez de tarjetas anidadas.
Full: .impeccable/design-full.md (read a section when you need its detail)
