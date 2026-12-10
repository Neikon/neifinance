---
name: NeiFinance
description: Libreta de cuentas personal sobria — presupuesto mensual 50/20/30 en escritorio Linux
colors:
  sage-primary: "#0d7a4d"
  sage-primary-dark: "#35b57c"
  sage-primary-hover: "#0a6540"
  sage-primary-hover-dark: "#2a9c6a"
  on-primary: "#ffffff"
  on-primary-dark: "#08130d"
  terracotta-expense: "#b13a24"
  terracotta-expense-dark: "#e0705a"
  income-dark: "#4cc38a"
  paper-bg: "#eef1ec"
  paper-surface: "#fdfefb"
  ink: "#182420"
  muted: "#5b6a62"
  line: "#d8dfd6"
  bg-dark: "#101613"
  surface-dark: "#171f1a"
  ink-dark: "#e8f0ea"
  muted-dark: "#9db3a6"
  line-dark: "#2b3a31"
  track: "#e7ece5"
  track-dark: "#26332b"
  selection: "#bfe3d2"
  selection-dark: "#1d5c3e"
  focus-ring: "#7cc7a5"
  focus-ring-light: "#0d7a4d"
  nav-selected: "#e3efe6"
  nav-selected-dark: "#223129"
  chart-1: "#0d7a4d"
  chart-2: "#a9c9b5"
  chart-3: "#4da077"
  chart-4: "#b3a284"
  chart-5: "#7fb294"
  chart-6: "#68796e"
  chart-1-dark: "#35b57c"
  chart-2-dark: "#9fd0b6"
  chart-3-dark: "#5cb98f"
  chart-4-dark: "#c9b18c"
  chart-5-dark: "#79ac8d"
  chart-6-dark: "#8fa398"
typography:
  display:
    fontFamily: "system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "1.5rem"
    fontWeight: 700
    letterSpacing: "-0.02em"
  headline:
    fontFamily: "system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "1.15rem"
    fontWeight: 700
    letterSpacing: "-0.02em"
  title:
    fontFamily: "system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "1.05rem"
    fontWeight: 700
  body:
    fontFamily: "system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "16px"
    lineHeight: 1.45
  label:
    fontFamily: "system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "0.9rem"
    fontWeight: 600
  balance:
    fontFamily: "system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "2.1rem"
    fontWeight: 750
    letterSpacing: "-0.02em"
  guidance:
    fontFamily: "system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "1.25rem"
    fontWeight: 750
    letterSpacing: "-0.02em"
  meta:
    fontFamily: "system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "0.82rem"
    fontWeight: 600
  body-sm:
    fontFamily: "system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "0.95rem"
    lineHeight: 1.45
  tag:
    fontFamily: "system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "0.78rem"
    fontWeight: 600
rounded:
  sm: "8px"
  md: "10px"
  lg: "14px"
  pill: "99px"
spacing:
  sm: "8px"
  md: "16px"
  lg: "20px"
  xl: "24px"
components:
  button-primary:
    backgroundColor: "{colors.sage-primary}"
    textColor: "{colors.on-primary}"
    rounded: "{rounded.md}"
    padding: "10px 18px"
  button-primary-hover:
    backgroundColor: "{colors.sage-primary-hover}"
    textColor: "{colors.on-primary}"
    rounded: "{rounded.md}"
    padding: "10px 18px"
  button-ghost:
    backgroundColor: "{colors.paper-surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    padding: "9px 16px"
  button-delete:
    backgroundColor: "transparent"
    textColor: "{colors.terracotta-expense}"
    rounded: "{rounded.sm}"
    padding: "6px 10px"
  card-panel:
    backgroundColor: "{colors.paper-surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.lg}"
    padding: "20px"
  input-text:
    backgroundColor: "{colors.paper-surface}"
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
  progress-track:
    backgroundColor: "{colors.track}"
    rounded: "{rounded.pill}"
    height: "10px"
  tag-pill:
    backgroundColor: "transparent"
    textColor: "{colors.muted}"
    rounded: "{rounded.pill}"
    padding: "1px 8px"
---

# Design System: NeiFinance

## Overview

**Creative North Star: "La libreta de cuentas"**

NeiFinance es una libreta de cuentas digital: sobria, serena y personal. La interfaz imita un cuaderno bien llevado — papel claro u oscuro según el sistema, tinta verde salvia como único acento, cifras alineadas que se leen como una tabla de contabilidad doméstica. Nada de fintech corporativo ni de dashboards estridentes: la aplicación vive en el escritorio del autor, guarda todo en su disco y se abre para responder una pregunta («¿cómo va este mes?»).

El sistema es deliberadamente mínimo: una fuente del sistema, dos temas (claro papel / oscuro tinta) conmutados solo por la preferencia del sistema operativo, tarjetas planas separadas por tono y borde, y el color reservado para el significado (verde = entra/positivo/acción primaria, terracota = sale/exceso). La personalidad está en el modelo (plan contra realidad, 50/20/30, «Sin asignar») más que en el adorno.

**Key Characteristics:**

- Papel y tinta: fondos verdosos casi blancos en claro, verdes-tinta en oscuro; un solo acento verde.
- Cifras protagonistas: numerales tabulares, formato es-ES (1.500,00 €) en todas partes.
- Tarjetas planas con borde fino y radio generoso (14px); sin sombras en el CSS actual (ver Elevation).
- Densidad de herramienta de escritorio: contenedor de 1600px máximo, filas compactas, todo escaneable sin scroll horizontal.
- Texto siempre en español, directo, sin jerga bancaria ni marketing.

## Colors

Un verde y un terracota hacen todo el trabajo semántico; el resto es papel, tinta y líneas. En claro el ingreso y la acción primaria comparten el mismo verde; en oscuro el ingreso se aclara ligeramente (`income-dark`) para mantener contraste sobre la tinta.

### Primary

- **Verde Salvia Apagado** (`{colors.sage-primary}` / `{colors.sage-primary-dark}`): el acento único — botón primario, barras de progreso dentro del objetivo, importes positivos, logo, foco de selección. Nombre descriptivo elegido por el autor; el valor es un verde bosque profundo en claro y menta viva en oscuro.

### Secondary

- **Terracota Cálido** (`{colors.terracotta-expense}` / `{colors.terracotta-expense-dark}`): el color del gasto y del exceso — importes negativos, barras sobre el objetivo, botón de borrado. Dialoga con el salvia sin tono de alarma bancaria.

### Neutral

- **Papel** (`{colors.paper-bg}` / `{colors.bg-dark}`): fondo de la ventana.
- **Superficie** (`{colors.paper-surface}` / `{colors.surface-dark}`): tarjetas, cabecera e inputs; apenas un paso por encima del papel en claro, un paso más claro en oscuro.
- **Tinta** (`{colors.ink}` / `{colors.ink-dark}`): texto principal y valores.
- **Apagado** (`{colors.muted}` / `{colors.muted-dark}`): etiquetas, metadatos y texto secundario.
- **Línea** (`{colors.line}` / `{colors.line-dark}`): bordes de tarjeta, separadores de fila, bordes de input.
- **Vía** (`{colors.track}` / `{colors.track-dark}`): fondo de las barras de progreso. Ojo: en oscuro debe ganar siempre sobre la regla base (bug histórico F3 de la crítica 2026-12-09).
- **Selección y foco**: selección de texto (`{colors.selection}` / `{colors.selection-dark}`) y anillo de foco en ambos temas — claro `{colors.focus-ring-light}` (`#0d7a4d`) y oscuro `{colors.focus-ring}` (`#7cc7a5`), vía la variable CSS `--focus-ring`.

### Named Rules

**The Sage Rule.** El verde salvia significa exactamente dos cosas: acción primaria e ingreso/positivo. Si un elemento no es ninguna de las dos, no va en salvia. Su escasez es lo que lo hace legible.

**The Terracotta Rule.** La terracota significa «sale o sobra»: gasto, exceso sobre objetivo, acción destructiva. Nunca decora y nunca marca progreso bueno (ahorrar de más no es terracota: es salvia).

**The Chart Rule.** Los gráficos circulares de Inversiones (`.donut-*`, en `ui/index.html`) son la única excepción al acento único: usan `--chart-1`..`--chart-6`, una escala de verdes salvia con un neutro cálido (taupe), sin azules ni gradientes. En la app no se lee acción/ingreso en esos tonos: solo distinguen trozos. Máximo 5 trozos propios + «Otros».

## Typography

**Display Font:** system-ui, -apple-system, "Segoe UI", sans-serif (fuente del sistema, sin descargas)
**Body Font:** system-ui, -apple-system, "Segoe UI", sans-serif

**Character:** La tipografía no se ve: es la del sistema operativo anfitrión. La personalidad tipográfica está en el tracking (-0,02em en titulares) y en las cifras tabulares, no en una familia exótica. Cero fuentes web: la app funciona offline en un webview.

### Hierarchy

- **Display** (700, 1.5rem, interletraje −0,02em): título de página (h1) y la cifra grande cuando exista.
- **Balance** (750, 2.1rem, interletraje −0,02em): la cifra del saldo en el encabezado de Presupuesto (`.balance`).
- **Guidance** (750, 1.25rem): variante guía del saldo cuando aún no hay plan (`.balance.guidance`).
- **Headline** (700, 1.15rem, interletraje −0,02em): wordmark y etiqueta de mes.
- **Title** (700, 1.05rem): encabezados de tarjeta (h2).
- **Body** (400, 16px, altura 1.45): texto general y filas de datos.
- **Body-sm** (400, 0,95rem): tablas y filas de datos compactas.
- **Label** (600, 0,9rem): navegación y botones fantasma.
- **Meta / label-xs** (600, 0,82rem): metadatos, cabeceras de tabla y líneas secundarias.
- **Tag** (600, 0,78rem): píldoras de etiqueta y origen.

### Named Rules

**The Tabular Rule.** Todo importe usa numerales tabulares (`.num` / `font-variant-numeric: tabular-nums`) y formato es-ES. Las columnas de cifras deben alinear dígitos como una libreta de cuentas, nunca bailar al refrescar.

## Layout

Contenedor centrado de máximo 1600px con 20px laterales; la cabecera es una barra de superficie a todo ancho con el wordmark a la izquierda y la navegación a la derecha (a una fila también a 800px: navegación compacta bajo 1180px y píldora «Datos en tu equipo» oculta bajo 900px). El contenido es una pila vertical con hueco de 12px entre paneles. Presupuesto pone el titular junto al plan desde 961px y las tres tarjetas de objetivos (Necesidades/Caprichos/Ahorro) en tres columnas desde 1280px (a menos anchura partirían los nombres de concepto), una columna bajo eso. La ventana de escritorio por defecto es 800×600 (Tauri), así que el diseño debe respirar a ese ancho: tarjetas estrechas pero legibles, filas con wrap permitido. Ritmo de espaciado: 8px base (filas), 12px entre bloques y paneles, 14px vertical / 16px horizontal de padding en tarjetas.

## Elevation & Depth

Hoy el sistema es **plano por tono y borde**: no hay ningún `box-shadow` en el CSS — la profundidad la dan el paso de superficie sobre fondo y el borde fino de línea. La filosofía elegida por el autor para el sistema es **sombra ambiental siempre** al adoptar profundidad; mientras no exista token de sombra en el código, no se inventan sombras ad-hoc por pantalla: o se define el token (en el sidecar) y se aplica en todas las superficies, o se sigue plano.

### Named Rules

**The Flat-By-Default Rule.** En reposo manda el plano por tono/borde. Ninguna pantalla añade una sombra que no venga del vocabulario común del sidecar.

## Shapes

Radio generoso y constante: 14px en tarjetas, 10px en botones y navegación, 8px en inputs, píldora completa (99px) en barras de progreso y etiquetas. Bordes siempre de 1px en color de línea. Las barras recortan su relleno con `overflow: hidden` sobre la vía en píldora. Nada de esquinas rectas: lo redondeado es la firma blanda de la libreta.

## Components

### Buttons

- **Shape:** radio medio (10px), sin sombra, texto heredado con peso 600–700.
- **Primary:** fondo salvia, texto blanco (tinta oscura en modo oscuro), padding 10px 18px. Es el verbo principal de cada pantalla: «Convertir a plan» (Presupuesto), «Fusionar» y «Guardar copia automática» (Ajustes), «Guardar» en las ediciones inline. Los submits de alta («Añadir») son ghost. Debe ser escaso: una sola acción primaria visible por pantalla.
- **Hover / Focus:** el primario oscurece al pasar el ratón (`{components.button-primary-hover}`, salvia más oscuro en claro y más vivo en oscuro); el fantasma se tiñe con la vía. El foco visible es un anillo exterior de 3px en `{colors.focus-ring}` (oscuro) / `{colors.focus-ring-light}` (claro) con 2px de desplazamiento, en todo elemento interactivo.
- **Ghost:** superficie con borde de línea, para navegación de mes (+ concepto) y acciones secundarias.
- **Delete (×):** sin fondo ni borde, glifo en terracota, peso 700, padding 6px 10px y altura mínima de 36px como objetivo táctil accesible.
- **Borrado por radio de impacto:** una sola fila reversible (movimiento, concepto, equivalencia) borra al instante con «Deshacer» en la barra de mensajes; sin undo, varias filas o la base entera exigen confirmación inline con el foco en Cancelar y restauración del foco al volver. El mismo gesto nunca significa dos alcances sin decirlo.

### Chips

- **Style:** píldora transparente con borde de línea y texto apagado en 0,78rem.
- **State:** informativas (píldoras de cabecera del mockup); sin variante seleccionable propia — el estado activo vive en la navegación.

### Cards / Containers

- **Corner Style:** radio grande (14px).
- **Background:** superficie sobre papel en ambos temas.
- **Shadow Strategy:** ninguna (plano por tono/borde; ver Elevation).
- **Border:** 1px sólido en color de línea.
- **Internal Padding:** 14px vertical / 16px horizontal.

### Progress Bars (componente firma)

La vía en píldora (10px) con relleno salvia dentro del objetivo y terracota en exceso; el relleno nunca supera el 100% visual aunque el % consumido sí pueda pasar de ahí (la cifra manda sobre la barra).

### Inputs / Fields

- **Style:** fondo de superficie, borde de línea, radio pequeño (8px), padding 0,35rem 0,5rem. Los importes (`.amt`) van a 7,5rem, alineados a la derecha, tabulares.
- **Focus:** el mismo anillo exterior de 3px del sistema (`--focus-ring`: `#0d7a4d` en claro, `#7cc7a5` en oscuro); sin glow.
- **Error:** el error se comunica con el mensaje de estado global y el campo que falló lleva `aria-invalid="true"`; el valor tecleado se conserva (sin repintar el panel) y el marcado se limpia al volver a escribir en ese campo.

### Navigation

- **Style:** pestañas de texto (Presupuesto/Equivalencias/Movimientos) a la derecha del wordmark; inactiva en apagado sin fondo, activa con pastilla de fondo suave (`{colors.nav-selected}`) y texto en tinta. Sin iconos: la etiqueta es la navegación.
- **Mobile:** no aplica (app de escritorio); a 800px de ventana la navegación convive con el wordmark en cabecera flexible.

### Rows (listas de conceptos y movimientos)

- Filas separadas por borde superior de línea, etiqueta a la izquierda en apagado y valores a la derecha; el nombre del concepto nunca lleva acción implícita: editar = input de importe, borrar = ×, añadir = fila nueva con botón fantasma «+ concepto».

## Do's and Don'ts

### Do:

- **Do** usar el salvia solo para acción primaria e ingreso/positivo (The Sage Rule).
- **Do** mantener todo importe en tabular y formato es-ES (The Tabular Rule).
- **Do** conmutar el tema solo con `prefers-color-scheme`; claro y oscuro comparten estructura.
- **Do** reservar la terracota para gasto, exceso y borrado (The Terracotta Rule).
- **Do** dejar que las tarjetas manden: un color de acento por pantalla como mucho compitiendo.

### Don't:

- **Don't** introducir un segundo color de acento (azules, morados) ni gradientes: rompen la libreta.
- **Don't** usar sombras ad-hoc por pantalla: o token común en el sidecar o plano por tono/borde.
- **Don't** meter fuentes web, iconos de librería o CDNs: la app es offline y del sistema.
- **Don't** usar la terracota para celebrar progreso (ahorrar más del objetivo es salvia, no exceso).
- **Don't** añadir cookies, almacenamiento web ni tracking: la confianza del producto es local.
