# NetMon Widget

> **English** | [Русский](README.ru.md) | [Hrvatski](README.hr.md)

A lightweight desktop network monitoring widget for Windows inspired by the classic Windows 7 **Network Monitor Gadget** by Sam Tucker. Built in Rust using `eframe` / `egui` and native Win32 APIs (system tray, balloon notifications, floating tooltip, owner-drawn dark/light context menu).

![UI overview — themes, floating tooltip, and context menu](docs/screenshots/widget-overview.png)

## Features

- **8 sensor types:**
  - `ping` — native ICMP Echo via Win32 `IcmpSendEcho` (no external processes); optional `ping_count` (2–10) sends a short series and shows packet loss in the tooltip, any loss marks the host with a yellow warning
  - `tcp` — TCP port connect check (default port `80`); with `expect_text` it also waits for the greeting a service sends first (SSH, SMTP, FTP, ...) and requires that text in it
  - `udp` — sends `payload_hex` (default empty) to `host:port` and succeeds if any datagram arrives before `timeout_ms`. **Important:** silent UDP services (such as WireGuard / AmneziaWG or Hysteria2 with obfuscation) drop unauthenticated packets without replying and **cannot** be probed this way; use `udp` only for services that reply (DNS, QUIC version negotiation, game servers, etc.).
  - `http` / `https` — HTTP/HTTPS GET expecting `2xx`/`3xx` (default ports `80`/`443`), with optional `expect_status`, `expect_text`, `detail_prefix` (appends the matching failure line up to 160 chars), and `cert_warn_days` (warns when the leaf TLS certificate expires in fewer than `N` days and fails if expired)
  - `dns` — live UDP DNS query to a DNS server IP or domain resolution (default port `53`), with optional `expect_ip` (comma-separated IPv4/IPv6 addresses) to catch stale DNS records
  - `minecraft` — Minecraft Java server status (Server List Ping): players online/max with up to 5 names and the version in the tooltip; without a port the `_minecraft._tcp` SRV record is used, else `25565`
  - `bedrock` — Minecraft Bedrock server status via NetherNet LAN discovery, the protocol dedicated servers answer since 1.26.70 (UDP `7551`, works unicast across subnets; needs `enable-lan-visibility=true` in `server.properties`): players, version and world name in the tooltip
- **Non-critical hosts (`optional`):**
  - Use `*_optional` types (`ping_optional`, `tcp_optional`, `udp_optional`, `http_optional`, `https_optional`, `dns_optional`, `minecraft_optional`, `bedrock_optional`) or `optional = true`.
  - Displays a **yellow minus** instead of a red cross when offline and does **not** mark the system tray icon as failing (ideal for printers, laptops, etc.).
- **Color themes:** 13 built-in themes — System (follows Windows light/dark), Classic Dark/Light, VS Code-inspired Dark Modern, Light Modern, Dark+, Light+, Monokai, Solarized Dark/Light, Tomorrow Night Blue, High Contrast, and Nord — plus your own themes from the `themes/` folder (native TOML or any base16/base24 scheme). See [Color themes](#color-themes).
  - Applies consistently across the main widget, Settings/Edit dialogs (including the window title bar), floating tooltip, and owner-drawn Win32 popup menus.
  - Text colors that fall below WCAG AA contrast are nudged automatically, so low-contrast palettes stay readable.
- **Floating tooltip & uptime history:**
  - Rendered in an independent Win32 popup window so it is never clipped by narrow widget widths.
  - Displays target, current status, latency (ms), last check time, plus **Session**, **Day**, **Week**, and **Month** uptime percentages (persisted in `netmon_history.dat`).
  - Says how long the status has held: "Offline • since 03:12 (2 h 15 min)", counted from the first failed check of the outage or from the recovery.
  - A small bar graph of the last 60 results: bar height is latency, yellow at or above `warn_ms`, a red full bar is a failed check; below it min, median and max latency. Kept in memory only.
- **Event log (`netmon_events.log`):**
  - Every status change is a line next to the config: `2026-12-13 03:12:05  DOWN   NAS (192.168.4.10, ping) — Timeout`, then `UP … — 4 ms, down 2 h 15 min`. Also network loss, sleep and resume. All hosts are logged, with or without `notify`.
  - Tray menu → **Open event log**. Past 1 MB the file moves to `netmon_events.log.1`.
- **Per-host popup notifications (opt-in):**
  - Disabled by default (`notify = false`). When enabled, sends Windows tray balloon notifications on status transitions (host down / back online).
  - Notices that arrive within 3 seconds of each other are merged into one balloon per direction: "3 hosts down: NAS, Proxmox, Pi-hole".
  - If this computer itself loses its network (Wi-Fi off, cable out: no adapter up with a gateway), host failures are held and one "No network" notice is shown instead; when the link is back, one "Network is back" notice and 30 seconds of grace for DHCP, DNS and tunnels. The tray tooltip says "No network" meanwhile.
- **Host dependencies (`depends_on`):**
  - Name the host this one is reached through (router, VPN gateway, WAN): `depends_on = "Router"`, or pick it in the host editor. Chains work: NAS → switch → router.
  - While that host is down, its dependents show a grey cross, do not turn the tray icon red and send no notifications of their own: one "Router is unreachable" notice says how many hosts depend on it. Their tooltip names the root cause.
  - A dependent's going-down notice waits for its parent's next result, so the order in which checks finish does not matter. Give the parent an interval no longer than its dependents', or such notices may wait up to one parent interval.
  - Notices withheld this way are not followed by a "back online" one. A host still down after its parent is back is reported then.
  - Hosts are referenced by name, so renaming a host in the editor updates the links to it.
- **Fast interactive editing:**
  - Double-click any host row to edit it.
  - Right-click context menu: **Edit**, **Clone...**, **Add host / group**, **Refresh now**, **Global poll interval** submenu, **Always on top**.
  - **Snooze host** (right-click a host): stop polling it for 1 / 4 / 12 hours or until resumed — for machines that are off at night. A snoozed host is greyed out with a pause icon and counts neither as up nor as down; the snooze survives restarts.
  - Live drag-and-drop reordering for both hosts and groups.
  - Tray icon menu on left/right click, **Minimize to tray** (`—`) / **Close** (`×`) header buttons, and **Hide window from taskbar** option..
- **Per-host polling intervals & portable multi-instance support:**
  - Optional per-host `interval_sec` overriding the global polling interval.
  - Size presets (`XS`/`S`/`M`/`L`/`XL`), free mouse resizing from any border or corner, and background opacity slider.
  - **Fade when all is OK** (`fade_when_ok`, off by default): the whole widget, with its window border and shadow, becomes nearly invisible (`faded_opacity`, 0.05–0.6), e.g. not to get in the way of a movie. It returns when a critical host is down, the network is lost, polling is paused or the pointer is over it.
  - Per-monitor position tracking with live magnetic edge snapping (can be disabled in Settings) and automatic restoration when a disconnected display returns. The position is kept relative to its monitor, so it survives a changed display layout (e.g. the primary display off at boot).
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
fade_when_ok = true  # optional: fade the whole widget while there are no errors (faded_opacity = 0.12)
always_on_top = true
auto_warn = true     # optional: hosts without warn_ms warn at 3× their median latency (at least +20 ms)
language = "en"      # "ru" | "en" | "hr"
theme = "system"     # "system" | "dark" | "light"
                     # "dark-modern" | "light-modern" | "dark-plus" | "light-plus" | "monokai" | "solarized-dark" | "solarized-light" | "tomorrow-night-blue" | "high-contrast" | "nord"
                     # or a custom theme file name from themes/, e.g. "gruvbox-dark"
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

## Color themes

![Built-in color themes](docs/screenshots/themes-gallery.png)

Pick a theme in **Settings → Theme** or set `theme` in `netmon_widget.toml`:

| `theme` | Theme |
|---|---|
| `system` | Classic Dark or Classic Light, following Windows |
| `dark` / `light` | Classic Dark / Classic Light (Windows 7 gadget look) |
| `dark-modern` / `light-modern` | Dark Modern / Light Modern (VS Code defaults) |
| `dark-plus` / `light-plus` | Dark+ / Light+ |
| `monokai` | Monokai |
| `solarized-dark` / `solarized-light` | Solarized Dark / Solarized Light |
| `tomorrow-night-blue` | Tomorrow Night Blue |
| `high-contrast` | High Contrast |
| `nord` | Nord |

### Custom themes

Put theme files into the `themes/` folder next to `netmon_widget.toml` (**Settings → Open themes folder** creates and opens it). They are listed in **Settings → Theme** below the built-in ones. The theme id is the file name without extension: `themes/gruvbox-dark.yaml` → `theme = "gruvbox-dark"`. The folder is re-read on startup, when Settings opens, and when `netmon_widget.toml` is hot-reloaded. File errors (unknown key, invalid color, missing base color) are shown in Settings under the theme selector. Two examples ship in `themes/`: `gruvbox-dark.yaml` and `nord-aurora.toml`.

**base16 / base24 schemes.** Drop any `.yaml` scheme from [tinted-theming/schemes](https://github.com/tinted-theming/schemes) into `themes/`: hundreds of ready palettes, including Nord, Dracula, Gruvbox, Catppuccin, Tokyo Night, and One Dark. Both the current (`palette:`) and the legacy flat (`scheme:` / `base00:`) layouts work. Mapping: `base00` background, `base01` popups and controls, `base02` selection, `base03` borders, `base04` secondary text, `base05` text, `base06` titles, `base0D` accent and section headers, `base0B` / `base0A` / `base08` online / warning / offline.

**Native TOML.** Start from a built-in theme and override any subset of colors:

```toml
# themes/nord-aurora.toml
name = "Nord Aurora"   # shown in Settings; defaults to the file name
extends = "nord"       # any built-in except system/dark/light; default: dark-modern
# dark = true          # false = light title bars and controls (default base: light-modern)

[colors]
accent    = "#B48EAD"
header_bg = "#B48EAD"
header_fg = "#2E3440"
```

| Key | Used for |
|---|---|
| `bg` | widget body, section cards in Settings |
| `surface` | dialog panels |
| `popup` | tooltip, context menu, drop-down lists |
| `control` | buttons, combo boxes, text fields, slider rails |
| `border` | widget and popup borders, separators |
| `fg` / `fg_strong` / `fg_muted` | text / titles / secondary text and idle icons |
| `accent` | widget title, links, menu checkmarks |
| `header_bg` / `header_fg` / `header_bg_hover` | section headers and the primary button (hover is derived when omitted) |
| `hover` / `selection` | row hover / dragged row and menu highlight |
| `ok` / `warn` / `err` | online / warning / offline status text |

## License

Released under the [MIT License](LICENSE).
