<p align="center">
  <img src="assets/icon.png" alt="RustyTerm Logo" width="96" height="96" />
</p>

<h1 align="center">RustyTerm</h1>

<p align="center">
  A lightweight, native Windows <strong>SSH, Local Terminal, and Dual-Pane SFTP</strong> desktop client built with <strong>Rust</strong> and <code>eframe</code> (<code>egui</code>) — zero Electron, zero WebView, ~20–30 MB RAM footprint, and GPU-accelerated UI.
</p>

---

## Features

### SSH & Security
- **Async SSH Engine (`russh` + shared Tokio runtime)**: Non-blocking SSH sessions running on a single shared background Tokio runtime.
- **Flexible Authentication**: Supports **Password**, **SSH Private Key** (OpenSSH / `.pem` + passphrase), and **Passwordless / Tailscale SSH** (`authenticate_none` + automatic fallback to `~/.ssh/id_ed25519` / `id_rsa`).
- **SSH Jump Host / ProxyJump**: Connect directly to internal/private VMs through a bastion host (`direct-tcpip` tunnel).
- **Known Hosts SHA-256 Verification**: Prompts to trust unknown host keys, detects MITM key mismatches, and includes a full **Known Hosts Manager** page with search, copy fingerprint, delete, and **Import from `~/.ssh/known_hosts`**.
- **Secure Credential Storage**: Saves passwords & passphrases natively in **Windows Credential Manager** (`keyring`), never in plaintext config files.

### Terminal & Split Panes
- **Multi-Tab & Multi-Split Groups**: Organize multiple independent split groups (`Split 1`, `Split 2`, …) alongside standalone tabs, up to **4 panes per split** (1, 2, 3, or 2×2 grid).
- **Live Dock Preview**: Drag pill tabs or pane headers onto any pane's Left, Right, Top, Bottom, or Center edge for animated ghost previews, swapping, or replacing panes.
- **Local Terminal (Windows ConPTY)**: Open native **PowerShell**, **CMD**, or **WSL** sessions right alongside SSH tabs via `portable-pty`.
- **Full Terminal Experience**: `xterm-256color` ANSI rendering with batched `LayoutJob`, **10,000-line scrollback**, text selection (drag-select & double-click word select), **Smart `Ctrl+C` / `Ctrl+V`**, blinking cursor (`Block` / `Bar` / `Underline`), font zoom (`Ctrl +` / `-` / `0`), and automatic PTY resize per pane.

### Dual-Pane SFTP
- **Edge-to-Edge Dual-Pane Browser**: Local Windows filesystem on the left (with drive switcher & breadcrumbs) and remote SFTP filesystem on the right, separated by a draggable splitter.
- **Non-Blocking Transfers**: Uploads and downloads run asynchronously on dedicated SFTP tasks so the SSH terminal stays responsive.

### Host Management & Themes
- **Workspaces & Saved Hosts**: Group hosts into collapsible workspaces, instant search, **drag-and-drop reorder** (single or multi-host), **marquee drag-select**, `Ctrl+Click` / `Shift+Click` bulk actions (*Connect All*, *Move to Workspace*, *Delete*), and *Duplicate Host*.
- **7 Built-In Theme Presets + Custom Accents**: *Soft Dark*, *Midnight (OLED)*, *Nord*, *Dracula*, *One Dark*, *Paper Light*, and *Warm Light*, plus 6 accent swatches and live preview.
- **Frameless Native Window**: Custom Termius-inspired title bar with horizontal-scrolling pill tabs, drag-to-move, double-click maximize, and custom window icon.

---

## Project Structure

```text
src/
├── main.rs                 # Entry point, window viewport & icon setup
├── app.rs                  # Core RustyTermApp state, connections, update() & unit tests
├── session.rs              # TabSession, SessionKind, SplitNode & SplitGroup
├── config.rs               # hosts.toml, settings.toml, known_hosts, atomic_write & keyring
├── ssh.rs                  # Shared Tokio runtime, SSH auth, Jump Host & async SFTP
├── local_pty.rs            # Windows ConPTY worker (PowerShell / CMD / WSL)
├── theme.rs                # Dark & Light theme palettes, fonts & ANSI-256 colors
└── ui/
    ├── mod.rs
    ├── titlebar.rs         # Frameless title bar, multi-split pill tabs & window controls
    ├── sidebar.rs          # Saved Hosts, search, workspaces, drag-select & footer
    ├── sftp.rs             # Dual-Pane SFTP browser & path helpers
    ├── known_hosts.rs      # Known Hosts manager page
    ├── settings.rs         # Appearance Settings & Keyboard Shortcuts pages
    ├── terminal/
    │   ├── mod.rs          # Single-pane terminal + shared grid/cursor/input renderer
    │   └── split.rs        # 1–4 pane split grid, header drag & Live Dock Preview
    └── modals/
        ├── mod.rs          # Shared modal components
        ├── connection.rs   # New Connection & Host Profile Editor modals
        ├── workspace.rs    # Workspace Create/Rename & Bulk Delete modals
        └── host_key.rs     # Host Key Trust & MITM Mismatch modals
```

---

## Build & Run (Windows)

### Prerequisites
- [Rust](https://rustup.rs/) (stable MSVC toolchain)
- Visual Studio Build Tools (C++ workload / `link.exe`)

### Build Release
```powershell
cargo build --release
```
The optimized native binary will be created at:
```text
target\release\rustyterm.exe
```

### Run Tests
```powershell
cargo test
```

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl + C` | Copy selected text (if selected) or send `SIGINT` (`^C`) |
| `Ctrl + Shift + C` | Copy selected text |
| `Ctrl + V` / `Ctrl + Shift + V` | Paste clipboard into active terminal |
| `Ctrl + +` / `Ctrl + -` / `Ctrl + 0` | Zoom in, zoom out, and reset terminal font size |
| `Double-Click` (Terminal) | Select word under cursor |
| `Drag Pill Tab / Pane Header` | Split pane (Left/Right/Top/Bottom), swap, or replace |
| `Click + Drag` (Sidebar empty area) | Multi-select hosts (marquee box) |
| `Ctrl + Click` / `Shift + Click` (Host) | Toggle or range-select hosts for bulk actions |
| `Esc` | Clear selection or close active modal |

---

## Configuration Paths

All user data is stored locally under `%APPDATA%\rustyterm\`:
- `hosts.toml` — Saved host profiles and workspaces
- `settings.toml` — Theme preset, accent color, font size, and cursor style
- `known_hosts` — Trusted SSH host SHA-256 fingerprints
- **Passwords / Passphrases** — Stored securely in **Windows Credential Manager** under service name `"rustyterm"`
