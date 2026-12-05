# NetMon Widget

> **English** | [Русский](README.ru.md) | [Hrvatski](README.hr.md)

A lightweight desktop network monitoring widget for Windows inspired by the classic Windows 7 **Network Monitor Gadget** by Sam Tucker. Built in Rust using `eframe` / `egui` and native Win32 APIs (system tray, balloon notifications, floating tooltip, owner-drawn dark/light context menu).

![UI Overview — Dark/Light themes, floating tooltip, and context menu](docs/screenshots/widget-overview.png)

## Features

- **6 sensor types:**
  - `ping` — native ICMP Echo via Win32 `IcmpSendEcho` (no external processes)
  - `tcp` — TCP port connect check (default port `80`)
  - `udp` — sends `payload_hex` (default empty) to `host:port` and succeeds if any datagram arrives before `timeout_ms`. **Important:** silent UDP services (such as WireGuard / AmneziaWG or Hysteria2 with obfuscation) drop unauthenticated packets without replying and **cannot** be probed this way; use `udp` only for services that reply (DNS, QUIC version negotiation, game servers, etc.).
  - `http` / `https` — HTTP/HTTPS GET expecting `2xx`/`3xx` (default ports `80`/`443`), with optional `expect_status`, `expect_text`, `detail_prefix` (appends the matching failure line up to 160 chars), and `cert_warn_days` (warns when the leaf TLS certificate expires in fewer than `N` days and fails if expired)
  - `dns` — live UDP DNS query to a DNS server IP or domain resolution (default port `53`), with optional `expect_ip` (comma-separated IPv4/IPv6 addresses) to catch stale DNS records
- **Non-critical hosts (`optional`):**
  - Use `*_optional` types (`ping_optional`, `tcp_optional`, `udp_optional`, `http_optional`, `https_optional`, `dns_optional`) or `optional = true`.
  - Displays a **yellow minus** instead of a red cross when offline and does **not** mark the system tray icon as failing (ideal for printers, laptops, etc.).
- **System / Dark / Light themes:**
  - Follows Windows light/dark personalization (`AppsUseLightTheme`) by default.
  - Applies consistently across the main widget, Settings/Edit dialogs, floating tooltip, and owner-drawn Win32 popup menus.
- **Floating tooltip & uptime history:**
  - Rendered in an independent Win32 popup window so it is never clipped by narrow widget widths.
  - Displays target, current status, latency (ms), last check time, plus **Session**, **Day**, **Week**, and **Month** uptime percentages (persisted in `netmon_history.dat`).
- **Per-host popup notifications (opt-in):**
  - Disabled by default (`notify = false`). When enabled, sends Windows tray balloon notifications on status transitions (host down / back online).
- **Fast interactive editing:**
  - Double-click any host row to edit it.
  - Right-click context menu: **Edit**, **Clone...**, **Add host / group**, **Refresh now**, **Global poll interval** submenu, **Always on top**.
  - Live drag-and-drop reordering for both hosts and groups.
  - Tray icon menu on left/right click, **Minimize to tray** (`—`) / **Close** (`×`) header buttons, and **Hide window from taskbar** option..
- **Per-host polling intervals & portable multi-instance support:**
  - Optional per-host `interval_sec` overriding the global polling interval.
  - Size presets (`XS`/`S`/`M`/`L`/`XL`), free mouse resizing from any border or corner, and background opacity slider.
  - Per-monitor position tracking with live magnetic edge snapping (can be disabled in Settings) and automatic restoration when a disconnected display returns.
  - **Weekly background auto-updates (Firefox-style):** Enabled by default (`auto_update = true`), checks GitHub Releases once a week, stages `netmon_widget.exe` in the background, and applies it on restart.
  - **Multilingual UI:** English, Russian (`Русский`), and Croatian (`Hrvatski`).
  - **Launch on Windows startup** (`HKCU\...\Run` keyed by per-executable path hash), allowing multiple isolated instances to run side-by-side from separate folders.
  - Hot-reload support when editing `netmon_widget.toml` externally.
  - Legacy `Network.csv` import (including Windows-1251 encoding).

![Settings and Edit Host dialogs](docs/screenshots/widget-dialogs.png)

## Getting Started

### Option 1: Prebuilt binary

1. Download `netmon_widget.exe` from [Releases](https://github.com/pnr36p/netmon_widget/releases).
2. Place `netmon_widget.exe` in its own folder and run it.
   - On first launch it creates a starter `netmon_widget.toml` automatically (or loads `netmon_widget.example.toml` / `Network.csv` if present alongside the executable).

### Option 2: Build from source

Requires Rust `1.85+` on Windows:

```powershell
git clone https://github.com/pnr36p/netmon_widget.git
cd netmon_widget
Copy-Item netmon_widget.example.toml netmon_widget.toml
cargo build --release
```

The binary will be built at `target\release\netmon_widget.exe`.

Run the unit test suite:

```powershell
cargo test
```

## Configuration (`netmon_widget.toml`)

Configuration is stored **alongside the `.exe`** and automatically hot-reloaded on changes. See [`netmon_widget.example.toml`](netmon_widget.example.toml) for a clean starter template:

```toml
interval_sec = 5
opacity = 0.88
always_on_top = true
language = "en"      # "ru" | "en" | "hr"
theme = "system"     # "system" | "dark" | "light"
size = "xs"          # "xs" | "s" | "m" | "l" | "xl"

[[sections]]
name = "Local Network"

[[sections.checks]]
name = "Router"
host = "192.168.1.1"
type = "ping"
timeout_ms = 1500
notify = true        # optional: popup notifications on status change (default false)

[[sections.checks]]
name = "Network Printer"
host = "192.168.1.50"
type = "ping_optional"

[[sections]]
name = "Internet"

[[sections.checks]]
name = "DNS Cloudflare"
host = "1.1.1.1"
type = "dns"         # default port: 53

[[sections.checks]]
name = "GitHub HTTPS"
host = "github.com"
type = "https"       # default port: 443
interval_sec = 15    # optional: custom poll interval (sec)
cert_warn_days = 14  # optional: yellow warning if leaf TLS cert expires in < 14 days
```

> **Privacy note:** `netmon_widget.toml`, `Network.csv`, and `netmon_history.dat` are excluded via [`.gitignore`](.gitignore) so personal hosts and IP addresses are never committed.

## License

Released under the [MIT License](LICENSE).
