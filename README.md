# NeiFinance

<p align="center">
  <img src="packaging/icon.svg" alt="" width="96" height="96">
</p>

**A local-first desktop app for personal finances in euros.** Track income and
expenses, plan a monthly budget, and see at a glance how the month is going —
no account, no cloud, no server. Your data lives in a SQLite file on your own
disk.

The interface is in Spanish (the app is built for its author's daily use);
this README is in English so anyone can get started.

## Features

- **Monthly budget with editable percentage targets** — Needs / Wants /
  Savings percentages (default 50% · 30% · 20%, must sum to 100, editable in
  Settings), computed over your planned income. Each month gets its own plan;
  opening a new month copies the previous one.
- **Planned vs. actual, per concept** — salary and extra income, plus named
  concepts in each block, with real totals coming from your transactions.
- **Unassigned transactions stay visible** — anything not yet classified shows
  up in an "Unassigned" list you can assign to a concept (individually or in
  bulk). Assigning saves an equivalence for next time.
- **Equivalences** — map bank-statement text (e.g. `SEGCAIXA`) to a budget
  concept once, and let it apply on future assignments.
- **Movements with automatic deduplication** — re-importing the same
  transaction never creates a duplicate; invalid amounts are rejected, never
  silently rounded.
- **Portfolio tracking** — Savings / emergency fund and Investments blocks
  with per-row amounts, percentages, totals and donut charts.
- **"Convert actuals to plan"** — copy a month's real totals over its plan in
  one action (with undo).
- **Optional AI-agent access via MCP** — a local agent (any MCP client over
  stdio) can read and write the same database through 21 typed tools. The
  agent never runs SQL: the core library validates, converts amounts to
  integer cents and deduplicates deterministically.

## Interface

The interface is in Spanish; dark mode follows your system setting
automatically. The window is frameless — the header doubles as the title
bar (drag from the logo or the empty space next to it; minimize, maximize
and close sit at its right end) and stays pinned while you scroll. On
narrow windows the tabs fold into a dropdown button instead of
overflowing.

**Budget (Presupuesto)**

![Budget tab](docs/screenshots/presupuesto.png)

![Budget tab, dark mode](docs/screenshots/presupuesto-dark.png)

**Investments (Inversiones)**

![Investments tab](docs/screenshots/inversiones.png)

![Investments tab, dark mode](docs/screenshots/inversiones-dark.png)

**Equivalences (Equivalencias)**

![Equivalences tab](docs/screenshots/equivalencias.png)

![Equivalences tab, dark mode](docs/screenshots/equivalencias-dark.png)

**Transactions (Movimientos)**

![Transactions tab](docs/screenshots/movimientos.png)

![Transactions tab, dark mode](docs/screenshots/movimientos-dark.png)

## Installation

### Linux (Flatpak, recommended)

NeiFinance is published as a signed Flatpak repository on GitHub Pages:

```bash
flatpak remote-add --if-not-exists --from neifinance \
  https://neikon.github.io/neifinance/neifinance.flatpakrepo
flatpak install neifinance io.github.Neikon.NeiFinance
```

Then launch **NeiFinance** from your application menu, or run
`flatpak run io.github.Neikon.NeiFinance`. To update later:

```bash
flatpak update io.github.Neikon.NeiFinance
```

Prefer a single file? Every [GitHub Release](https://github.com/Neikon/neifinance/releases)
ships a standalone `neifinance.flatpak` bundle you can install directly with
`flatpak install ./neifinance.flatpak`.

### Windows

Each release also includes an NSIS installer
(`neifinance_<version>_x64-setup.exe`) for the current user — no administrator
rights required. Download it from
[Releases](https://github.com/Neikon/neifinance/releases) and run it.

## Getting started

1. Open **Presupuesto** and set this month's planned salary (and any extra
   income or concepts in the 50/30/20 blocks).
2. Add your real income and expenses in **Movimientos** (date, type, amount,
   statement category, optional note). Duplicates are detected automatically.
3. Back in **Presupuesto**, anything not matched to a concept appears under
   **Sin asignar** — assign it, and optionally save an equivalence in
   **Equivalencias** so the next statement classifies itself.
4. Track savings and investments in **Inversiones** by entity and concept.

> Tip: you don't have to type transactions by hand. Point an MCP-capable
> agent at the app (below) and ask it to enter or classify movements for you —
> it works on the same database through the same validation rules.

## Your data stays yours

- Everything is stored in one SQLite database on your disk — no accounts, no
  cloud sync, no analytics, no cookies.
- Database location: `~/.local/share/neifinance/neifinance.db` on Linux
  (`~/.var/app/io.github.Neikon.NeiFinance/data/neifinance/neifinance.db`
  under Flatpak), `%LOCALAPPDATA%\neifinance\neifinance.db` on Windows.
- Backups are just copies of that file.

## AI agent access (MCP)

NeiFinance ships a stdio MCP server alongside the app. Point any MCP client
at it (no arguments, no port to open — the client launches it and talks over
stdin/stdout). It exposes 21 tools (add, update, delete and restore
transactions; budget, equivalences and portfolio operations; summaries) over
the same local database the app uses. See [`AGENTS.md`](AGENTS.md) for the
full tool contract (in Spanish).

### Linux (Flatpak)

```bash
flatpak run --command=neifinance-mcp io.github.Neikon.NeiFinance
```

Use that as the command/argv of your MCP client.

### Windows

1. Install NeiFinance from the [Windows installer](#windows) in
   [Releases](https://github.com/Neikon/neifinance/releases). The installer is
   not code-signed, so Windows SmartScreen may show a warning — choose
   "More info" → "Run anyway" if you trust the download.
2. The MCP server is installed next to the app as a sidecar:

   ```text
   %LOCALAPPDATA%\neifinance\neifinance-mcp.exe
   ```

   i.e. `C:\Users\<your username>\AppData\Local\neifinance\neifinance-mcp.exe`.
   App and MCP server share `%LOCALAPPDATA%\neifinance\neifinance.db`.
3. Register that executable — with no arguments — as a stdio server in your
   MCP client. In a `mcpServers`-style configuration it looks like:

   ```json
   {
     "mcpServers": {
       "neifinance": {
         "command": "C:\\Users\\<your username>\\AppData\\Local\\neifinance\\neifinance-mcp.exe"
       }
     }
   }
   ```

   Use the absolute path for your own user folder; most clients do not expand
   `%LOCALAPPDATA%` inside the command.
4. Restart/reload the client and ask it to use NeiFinance (for example,
   "add an expense of 12,50 euros called lunch today"). Don't run the `.exe`
   by hand in a terminal: it is a stdio server and simply waits for JSON-RPC
   messages from the client.

## Development

The toolchain is intentionally **not** installed on the host: everything
builds and tests inside a Podman devcontainer.

```bash
./scripts/in-dev.sh 'cargo test --workspace'   # Rust core, MCP server, Tauri app
node --test tests/                              # UI contract tests
```

Architecture: `crates/neifinance-core` (the single business logic),
`crates/neifinance-mcp` (stdio MCP server), `src-tauri` (desktop shell), and
`ui/` (dependency-free HTML/CSS/JS frontend). [`AGENTS.md`](AGENTS.md) is the
project's operational memory: hard rules (integer cents, deterministic
deduplication, single database path), commands, and known debts.

## License

[MIT](LICENSE) © 2026 Ulises Robles.

## Contributing

Contributions are welcome — pull requests, improvements and translations
alike:

- **Pull requests** — bug fixes, improvements and new features. Please read
  [`AGENTS.md`](AGENTS.md) first: it lists the project's hard rules (integer
  cents, deterministic deduplication, the single core library) and the test
  commands to run before submitting.
- **Translations** — the interface is in Spanish today, so translated UI
  strings (`ui/index.html`), documentation and README versions into other
  languages are especially appreciated.
- **Issues** — found a bug or have an idea? Open an issue; for anything
  sizeable, a quick discussion first helps avoid duplicated work.
