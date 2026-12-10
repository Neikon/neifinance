# NeiFinance — Exportar, importar y copia automática (diseño)

> Estado: implementado y verificado el 2026-12-10 (suite completa en
> devcontainer, tests de node, e2e-ui, smoke del MCP y contra el Flatpak
> reinstalado con DB fresca, arranque de la app en vivo sin crash);
> portal Flatpak: pendiente de la comprobación manual del autor —el
> diálogo entre sesiones y la persistencia de la ruta externa de la
> copia automática no se verificaron por falta de automatización GUI
> fiable—; ver «Deuda conocida» en `AGENTS.md`.
> Rige [`AGENTS.md`](../../../AGENTS.md) completo (céntimos enteros, core
> único, devcontainer Podman, sin toolchain en el host, UI sin
> `localStorage`, oscuro automático, permisos Flatpak mínimos). Este
> documento decide solo lo nuevo.

## Intención

Que el autor pueda, sin cazar rutas de ficheros a mano:

- **Exportar** una copia completa de su base de datos a la ruta que elija.
- **Importar** una copia en otro PC o sistema operativo sin perder nada
  por accidente.
- Tener una **copia automática** al abrir/cerrar la app cuando toque,
  dejada en una carpeta que su nube ya sincroniza, sin acordarse.

Hoy los datos viven en un único SQLite (`db_path()`: sandbox Flatpak,
`%LOCALAPPDATA%` en Windows, `~/.local/share` en Linux nativo), así que
moverlos o respaldarlos obliga a ir a esa ruta con un explorador. El
fichero SQLite ya es portable entre Linux y Windows; el problema a
resolver es de interfaz y de seguridad, no de formato.

## Decisiones (del autor)

- **Un «Acerca de» dentro de lo típico:** un apartado de configuración o
  menú con lo habitual; dentro, un «Acerca de» con la versión de la app,
  enlaces de interés y las opciones de exportar/importar (y la
  configuración de la copia automática).
- **La ruta la elige el usuario, siempre:** el selector de archivos de
  Tauri/sistema, tanto en export manual como en el modo automático.
- **Importar pregunta antes de tocar nada.** Al detectar destino con
  datos, la app muestra qué trae la copia frente a lo que ya hay y el
  usuario elige: **fusionar**, **reemplazar todo** o **cancelar**.
- **Ningún escenario indeseable:** nunca se pisa lo actual sin permiso
  explícito, nunca se pierden movimientos, y una copia corrupta o de
  versión incompatible se rechaza sin escribir nada.
- **Modo automático sin demonios:** el usuario configura cada cuántos
  días quiere la copia; al **abrir** y al **cerrar** la app se comprueba
  si ya pasó ese intervalo desde la última copia con éxito y, solo en
  ese caso, se copia. Nada corriendo en segundo plano, nada de red desde
  la app: la nube del usuario sincroniza la carpeta que él eligió.

## Fuera de alcance (explícito)

- Subir la copia a ninguna nube desde la app (sin credenciales, sin red,
  sin `share=network`): la app deja el fichero; sincronizarlo es cosa de
  la herramienta del usuario.
- Servicios en segundo plano, temporizadores del sistema o copias con la
  app cerrada.
- Cifrado de la copia, histórico de copias con fecha en el nombre
  (la automática sobrescribe el mismo fichero de destino elegido), e
  importación CSV/JSON de otros programas.
- Herramientas MCP nuevas para esto: exportar/importar es acción de la
  UI, con diálogo del sistema. El agente no recibe una puerta para
  sobrescribir la base.

## Formato y seguridad de la copia

- **La copia es el fichero SQLite completo**, tal cual: portable entre
  SO y arquitectura, con las mismas reglas (céntimos enteros, huella).
  No es un volcado parcial: viajan movimientos, presupuesto,
  equivalencias y cartera.
- **Exportar es una instantánea consistente**, no un `cp` del fichero
  mientras el MCP puede estar escribiendo: el core copia la conexión
  abierta al destino (mecanismo de backup de SQLite vía rusqlite,
  decisión del constructor dentro del plan). Si la copia falla a
  medias, no se deja un fichero válido a medias presentado como bueno:
  error legible y destino sin dar por bueno.
- **Importar valida antes de escribir:** la copia se abre y se inspecciona
  sin tocar la DB actual —integridad OK y estructura mínima presente (hoy
  no hay `user_version`; la compatibilidad es estructural). Suelo fijado
  por el constructor (revisado con el `builder-check`): la tabla
  `transactions` con sus columnas esperadas es **obligatoria**; el resto
  de tablas (`budget_months`, `budget_items`, `equivalences`,
  `portfolio_items`), si están, deben tener las columnas esperadas, y si
  faltan se tratan como vacías (copias anteriores a Inversiones siguen
  siendo importables; `open_db` crea lo que falte). Tablas o columnas
  extra (de una versión posterior) se toleran: al fusionar se ignoran y
  al reemplazar viaja el fichero entero tal cual, sin inventar
  traducción. Fichero corrupto, no-SQLite o sin el mínimo ⇒ error, cero
  escrituras.
- **Reemplazar conserva una salida:** antes de sustituir, se guarda una
  copia de seguridad de la DB actual junto a ella (mismo directorio,
  nombre reconocible tipo `neifinance.db.pre-import-<fecha-hora>`) y la
  sustitución es por renombre atómico en el mismo sistema de archivos.
  Si algo falla, la DB original queda intacta y en su sitio.

  ⚠️ **Concurrencia del MCP al reemplazar (decisión del autor, 2026-12-10):**
  app y MCP abren `db_path()` por comando, sin cerrojo entre procesos, y
  este hito **no** añade uno: basta una **advertencia visible en la UI**
  antes de reemplazar («para el agente/MCP antes de continuar»). Riesgo
  residual aceptado por el autor: una escritura del agente que cayese entre
  la copia `pre-import` y el renombre quedaría en el fichero viejo —que es
  justo el `pre-import` conservado—, no en la DB reemplazada; nunca se
  pierde en silencio sin rastro en disco. Mitigación del constructor dentro
  del plan pequeño: la secuencia copia `pre-import` → comprobación de que
  el fichero no cambió → renombre va seguida y sin pausas; si el fichero
  cambió en esa ventana, se aborta sin sustituir y se avisa para reintentar
  con el agente parado.
- **Fusionar es una sola transacción:** o entra todo lo fusionable o no
  entra nada (rollback ⇒ destino intacto), con la deduplicación por
  tabla de abajo.

## Semántica de fusionar (decisión del constructor, revisable)

El destino manda: lo que ya existe no se sobrescribe; la copia solo
aporta lo que falta.

| Tabla | Clave de detección | Si ya existe en destino |
|---|---|---|
| `transactions` | `fingerprint`/`id` (huella determinista existente) | se salta (duplicado) |
| `budget_months` | `month` | se conserva el salario actual |
| `budget_items` | `month` + `section` + `name` | se conserva el actual |
| `equivalences` | `pattern` + `section` | se conserva la actual |
| `portfolio_items` | fila completa (`section`/`entity`/`concept`/`amount_cents`) | se salta |

Coste conocido, asumido aquí: dos partidas de cartera legítimamente
idénticas en origen se colapsan a una al fusionar (en reemplazar no pasa,
porque manda el fichero entero). Es el precio de no duplicar la cartera
entera al reimportar la misma copia dos veces.

## Dónde vive la configuración del modo automático

La configuración de la copia automática (ruta de destino, intervalo en
días, instante de la última copia con éxito) es **propia de esta máquina**:
no debe viajar dentro de la copia portable (una ruta de otro PC no dice
nada aquí, y reemplazar la DB no debe pisar el ajuste local). Por tanto
**no va en la SQLite ni en el navegador** (prohibido `localStorage`):
vive en un fichero de configuración junto a la DB
(`backup-settings` junto a `db_path()`, formato y nombre exactos los
decide el constructor en el plan), del que el core lee/escribe. Así,
`NEIFINANCE_DB` en tests aísla también la configuración.

Comportamiento:

- Sin ruta configurada o con el modo desactivado ⇒ no hay intento
  automático, sin avisos molestos.
- Al abrir y al cerrar: si `ahora − última_copia_ok ≥ intervalo`, se
  exporta a la ruta elegida. Solo se actualiza `última_copia_ok` tras
  una copia completa con éxito; un fallo deja el intento pendiente para
  la próxima apertura/cierre y se avisa en la UI sin bloquear (la app
  siempre abre y siempre cierra). Al cerrar no hay diálogo ni espera
  indefinida: el intento se hace en el hook de salida con un límite
  temporal corto y abandono seguro si la ruta (p. ej. una carpeta de
  nube lenta) no responde —la copia va a un temporal y solo el renombre
  final la presenta como buena, así el abandono no deja fichero parcial
 —. Decisión del constructor (revisada con el `builder-check`): la DB
  personal es pequeña y la copia local es de milisegundos; el límite
  corto acota el caso patológico sin convertir el cierre en una espera.
  El aviso del fallo se muestra en el siguiente arranque.
- Exportar a mano también cuenta como copia reciente: actualiza
  `última_copia_ok` (no tiene sentido duplicar esfuerzo ese día).
- La ruta del modo automático se elige con el selector de guardar del
  sistema una vez y queda fija hasta que el usuario la cambie; la copia
  automática sobrescribe ese mismo fichero.

⚠️ **Restricción a verificar en el plan (Flatpak):** la regla dura nº 8
prohíbe `filesystem=home` sin justificar. El acceso que concede el portal
de ficheros al elegir una ruta fuera del sandbox puede no persistir entre
sesiones, en cuyo caso la copia automática a una carpeta externa fallaría
al abrir la app en Linux/Flatpak (en Windows y Linux nativo no hay sandbox
y la ruta elegida vale tal cual). Este hito **no** amplía permisos por
defecto: el plan debe comprobar el comportamiento real en la máquina del
autor y, si el portal no basta, dejar fallo visible y accionable (re-elegir
ruta) en vez de conceder el home en silencio.

## API pública de core (nueva, a consumir tal cual)

- `BackupSettings { enabled, destination: Option<PathBuf>, interval_days, last_success: Option<…> }`
  + `load_backup_settings()` / `save_backup_settings(&BackupSettings)`
  (fichero junto a `db_path()`; instante como texto ISO-8601 UTC).
- `export_db(&Connection, dest: &Path) -> Result<(), String>`:
  instantánea consistente destino; error sin dejar copia «buena» parcial.
- `inspect_backup(path: &Path) -> Result<BackupInfo, String>`:
  validación sin escribir + resumen para la vista previa (conteos por
  tabla y rango de fechas de movimientos de la copia).
- `merge_backup(&mut Connection, path: &Path) -> Result<MergeReport, String>`:
  una transacción, semántica de la tabla de arriba; `MergeReport` con
  insertados/saltados por tabla para enseñar el resultado.
- `replace_backup(path: &Path) -> Result<PathBuf, String>`: valida,
  conserva `pre-import` de la actual y renombra atómicamente sobre
  `db_path()`.
- `backup_if_due(&Connection, &mut BackupSettings, now) -> Result<BackupOutcome, String>`:
  `NotDue | SkippedNotConfigured | Done | Failed(msg)`; `now` inyectable
  para tests. Lo llaman la app al abrir y al cerrar.

Los comandos Tauri espejan estas operaciones para la UI; el diálogo de
archivos y la pregunta fusionar/reemplazar/cancelar son de la capa
Tauri/UI. Sin herramientas MCP nuevas ⇒ el contrato MCP no cambia
(salvo que el plan detecte otra cosa: entonces se actualiza `AGENTS.md`
en el mismo commit, como manda la regla del repo).

## UI («Acerca de» en el apartado de configuración)

Siguiendo el sistema vigente (sin `localStorage`, datos solo vía
`textContent`, oscuro automático, sin CDN, `DESIGN.md`/`PRODUCT.md`):

- Versión de la app (la del bundle Tauri, sin inventarla en el HTML).
- Enlaces de interés del proyecto (repo y descargas/release —decisión
  del constructor, son URLs ya públicas del proyecto—, abriendo el
  navegador del sistema, no dentro de la app).
- **Exportar:** botón ⇒ selector de guardar ⇒ copia; mensaje de éxito
  con la ruta o de error legible.
- **Importar:** botón ⇒ selector de abrir ⇒ vista previa (qué trae la
  copia: conteos y fechas) frente a lo actual ⇒ tres caminos:
  fusionar, reemplazar todo (con aviso de que se guarda la copia
  `pre-import` y de que se pare el agente/MCP antes de continuar),
  cancelar. Cancelar o cerrar la vista previa no escribe nada.
- **Copia automática:** ruta elegida (selector de guardar), intervalo en
  días (entero razonable, p. ej. 1–365; fuera de rango ⇒ error sin
  guardar), activar/desactivar, y «última copia» legible o «nunca».
  Cambiar ruta/intervalo guarda al momento vía el core.

## Decisiones del constructor (resueltas aquí, revisables por el autor)

- **Formato = fichero SQLite completo** (no JSON ni volcado SQL a
  medida): cero código nuevo de serialización, y es lo que ya viaja
  bien entre Linux y Windows.
- **Configuración automática fuera de la DB**, en un fichero hermano:
  importar/reemplazar no puede pisar los ajustes de esta máquina.
- **El destino manda al fusionar** (nada se sobrescribe en silencio) y
  la fusión es transaccional; **reemplazar** deja red de seguridad
  `pre-import` en vez de confiar solo en la confirmación.
- **Sin MCP para esto:** el agente sigue sin puerta de sobrescritura; la
  superficie de riesgo no crece.
- **Exportar a mano refresca el temporizador** automático.

## Verificación prevista

- Core (devcontainer, `cargo test --workspace`): exportar a fichero
  temporal y reabrirlo (conteos y totales intactos); importar copia
  corrupta/no-SQLite ⇒ error y destino byte a byte intacto (conteos);
  fusionar deduplica movimientos y no pisa salario/conceptos actuales;
  reemplazar deja la copia `pre-import` y los datos importados, y aborta
  sin sustituir si la DB cambió entre la copia `pre-import` y el renombre;
  `backup_if_due` con `now` inyectado: no-due, due, sin configurar y
  fallo que no actualiza `last_success`; configuración junto a la DB
  aislada por `NEIFINANCE_DB` en temporal.
- UI: `node --test tests/` con la forma de los invokes nuevos
  (exportar/importar/preguntas) y E2E con el puente mockeado si el
  selector lo permite (si no cubre el diálogo nativo, al menos el
  flujo de vista previa → elegir → mensaje).
- En vivo: Flatpak reinstalado, exportar a una ruta del portal, importar
  en una DB temporal/fresca y comprobar con `sqlite3` que los conteos
  cuadran, **sin tocar la DB del autor** ni dejar marcadores; la duda del
  portal entre sesiones (⚠️ arriba) verificada en la máquina del autor.
  Windows queda sin verificar aquí (mismo formato, sin sandbox): se anota
  como riesgo conocido, no como hecho.
