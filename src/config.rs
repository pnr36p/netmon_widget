use crate::i18n::{Language, ThemeMode};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const CONFIG_HELP_HEADER_RU: &str = "\
# ============================================================================
# NetMon Widget — Конфигурация (изменения применяются автоматически)
# ============================================================================
# Доступные типы сенсоров (поле type):
#   ping          — ICMP Ping
#   tcp           — проверка подключения к TCP-порту (по умолчанию 80)
#   udp           — UDP-датаграмма с ожиданием ответа (только для отвечающих
#                   сервисов: DNS, QUIC, игровые серверы; НЕ подходит для
#                   тихих UDP-протоколов вроде WireGuard/AmneziaWG, Hysteria2)
#   http / https  — HTTP/HTTPS GET (ожидает ответ 2xx/3xx; порты 80 / 443)
#   dns           — живой DNS-запрос (к DNS-серверу по IP:53 или резолв домена)
#   minecraft     — статус Java-сервера Minecraft: игроки, версия (SRV-запись или порт 25565)
#   bedrock       — статус Bedrock-сервера Minecraft через NetherNet LAN discovery (UDP 7551;
#                   нужен enable-lan-visibility=true в server.properties)
#
# Некритичные сенсоры (при отключении показывают жёлтый минус вместо красного
# крестика и НЕ переводят иконку в трее в состояние сбоя):
#   ping_optional, tcp_optional, udp_optional, http_optional, https_optional, dns_optional,
#   minecraft_optional, bedrock_optional
#   (либо добавьте optional = true к любому обычному типу)
#
# Поля элемента [[sections.checks]]:
#   name            — отображаемое название
#   host            — IP-адрес, доменное имя или URL
#   type            — тип сенсора (см. выше)
#   port            — [опционально] порт (обязателен для udp; для остальных типов авто)
#   timeout_ms      — [опционально] таймаут в мс (по умолчанию 3000)
#   interval_sec    — [опционально] собственный интервал опроса в сек (по умолч. общий)
#   fail_threshold  — [опционально] сбоев подряд до ошибки (по умолчанию 1)
#   warn_ms         — [опционально] порог предупреждения по задержке в мс; без него при
#                     auto_warn = true (в начале файла) порог считается сам: 3× медианы
#                     задержки узла за 60 проверок, но не меньше +20 мс; 0 = не предупреждать
#   expect_status   — [опционально, http/https] ожидаемый HTTP-код (100..599)
#   expect_text     — [опционально, http/https/tcp] обязательная подстрока в теле ответа
#                     (tcp: в приветствии, которое сервис шлёт первым, напр. SSH-2.0)
#   detail_prefix   — [опционально, http/https] префикс строки из тела для причины сбоя
#   cert_warn_days  — [опционально, https] предупреждение за N дней до истечения сертификата
#   expect_ip       — [опционально, dns] ожидаемые IPv4/IPv6 через запятую
#   payload_hex     — [опционально, udp] hex-строка отправляемой датаграммы (пусто = 0 байт)
#   ping_count      — [опционально, ping] пакетов за проверку (2..10) для подсчёта потерь
#   depends_on      — [опционально] имя узла, через который доступен этот (роутер, VPN):
#                     пока он недоступен, сбои этого узла не считаются и не оповещаются
#   snoozed_until   — [опционально] unix-время конца паузы хоста (ставится из контекстного меню)
#   optional        — [опционально] true = некритичный узел (по умолчанию false)
#   notify          — [опционально] true = всплывающие оповещения при сбое/восстановлении
# ============================================================================

";

pub const CONFIG_HELP_HEADER_EN: &str = "\
# ============================================================================
# NetMon Widget — Configuration (changes are reloaded automatically)
# ============================================================================
# Available sensor types (field `type`):
#   ping          — ICMP Ping
#   tcp           — TCP port connect check (default port 80)
#   udp           — UDP probe awaiting any reply datagram (only for replying
#                   services like DNS, QUIC version negotiation, game servers;
#                   silent UDP services like WireGuard/AmneziaWG or Hysteria2
#                   with obfuscation CANNOT be probed this way)
#   http / https  — HTTP/HTTPS GET (expects 2xx/3xx; default ports 80 / 443)
#   dns           — live DNS query (UDP query to DNS server IP:53 or domain)
#   minecraft     — Minecraft Java server status: players, version (SRV record or port 25565)
#   bedrock       — Minecraft Bedrock server status via NetherNet LAN discovery (UDP 7551;
#                   needs enable-lan-visibility=true in server.properties)
#
# Non-critical sensors (show yellow minus instead of red cross when offline
# and do NOT mark the system tray icon as error):
#   ping_optional, tcp_optional, udp_optional, http_optional, https_optional, dns_optional,
#   minecraft_optional, bedrock_optional
#   (or add optional = true to any regular sensor type)
#
# Fields in [[sections.checks]]:
#   name            — display name
#   host            — IP address, domain name, or URL
#   type            — sensor type (see above)
#   port            — [optional] port (required for udp; auto for the other types)
#   timeout_ms      — [optional] timeout in ms (default 3000)
#   interval_sec    — [optional] custom poll interval in sec (default: global)
#   fail_threshold  — [optional] consecutive failures before marking offline (default 1)
#   warn_ms         — [optional] latency warning threshold in ms; without it and with
#                     auto_warn = true (top of the file) the threshold is automatic: 3× the
#                     host's median latency over 60 checks, at least +20 ms; 0 = no warning
#   expect_status   — [optional, http/https] exact HTTP status code (100..599)
#   expect_text     — [optional, http/https/tcp] required substring in response body
#                     (tcp: in the greeting the service sends first, e.g. SSH-2.0)
#   detail_prefix   — [optional, http/https] body line prefix appended on failure
#   cert_warn_days  — [optional, https] warn when TLS leaf cert expires in < N days
#   expect_ip       — [optional, dns] comma-separated expected IPv4/IPv6 addresses
#   payload_hex     — [optional, udp] hex datagram payload (default empty)
#   ping_count      — [optional, ping] echoes per check (2..10) to measure packet loss
#   depends_on      — [optional] name of the host this one is reached through (router, VPN):
#                     while that one is down, this host's failures are not counted or notified
#   snoozed_until   — [optional] unix time a host snooze ends (set from the context menu)
#   optional        — [optional] true = non-critical host (default false)
#   notify          — [optional] true = popup notifications on status change (default false)
# ============================================================================

";

pub const CONFIG_HELP_HEADER_HR: &str = "\
# ============================================================================
# NetMon Widget — Konfiguracija (promjene se primjenjuju automatski)
# ============================================================================
# Dostupne vrste senzora (polje type):
#   ping          — ICMP Ping
#   tcp           — provjera povezivanja na TCP port (zadani port 80)
#   udp           — UDP upit koji čeka bilo kakav odgovor (samo za servise koji
#                   odgovaraju poput DNS-a, QUIC-a, poslužitelja igara; tihi UDP
#                   servisi poput WireGuard/AmneziaWG ili Hysteria2 NE mogu se
#                   ovako provjeravati)
#   http / https  — HTTP/HTTPS GET (očekuje odgovor 2xx/3xx; zadani portovi 80 / 443)
#   dns           — UDP DNS upit prema DNS poslužitelju (IP:53) ili razrješavanje domene
#   minecraft     — status Minecraft Java poslužitelja: igrači, verzija (SRV zapis ili port 25565)
#   bedrock       — status Minecraft Bedrock poslužitelja putem NetherNet LAN discoveryja (UDP 7551;
#                   potreban enable-lan-visibility=true u server.properties)
#
# Nekritični senzori (pri nedostupnosti prikazuju žuti minus umjesto crvenog
# križića i NE označavaju ikonu u trayu kao grešku):
#   ping_optional, tcp_optional, udp_optional, http_optional, https_optional, dns_optional,
#   minecraft_optional, bedrock_optional
#   (ili dodajte optional = true bilo kojem standardnom tipu)
#
# Polja stavke [[sections.checks]]:
#   name            — prikazani naziv
#   host            — IP adresa, domena ili URL
#   type            — vrsta senzora (vidi gore)
#   port            — [neobvezno] port (obvezan za udp; za ostale vrste automatski)
#   timeout_ms      — [neobvezno] istek vremena u ms (zadano 3000)
#   interval_sec    — [neobvezno] vlastiti interval provjere u sek (zadano: opći)
#   fail_threshold  — [neobvezno] uzastopni padovi prije greške (zadano 1)
#   warn_ms         — [neobvezno] prag upozorenja kašnjenja u ms; bez njega i uz
#                     auto_warn = true (na vrhu datoteke) prag je automatski: 3× medijan
#                     kašnjenja čvora u 60 provjera, barem +20 ms; 0 = bez upozorenja
#   expect_status   — [neobvezno, http/https] očekivani HTTP kod (100..599)
#   expect_text     — [neobvezno, http/https/tcp] obvezni podniz u tijelu odgovora
#                     (tcp: u pozdravu koji servis prvi šalje, npr. SSH-2.0)
#   detail_prefix   — [neobvezno, http/https] prefiks retka tijela za detalj pada
#   cert_warn_days  — [neobvezno, https] upozorenje kad TLS certifikat istječe za < N dana
#   expect_ip       — [neobvezno, dns] očekivane IPv4/IPv6 adrese odvojene zarezom
#   payload_hex     — [neobvezno, udp] hex sadržaj UDP datagrama (zadano prazno)
#   ping_count      — [neobvezno, ping] paketa po provjeri (2..10) za gubitak paketa
#   depends_on      — [neobvezno] ime čvora preko kojeg je ovaj dostupan (usmjernik, VPN):
#                     dok je on nedostupan, padovi ovog čvora se ne broje i ne javljaju
#   snoozed_until   — [neobvezno] unix vrijeme kraja pauze hosta (iz kontekstnog izbornika)
#   optional        — [neobvezno] true = nekritični čvor (zadano false)
#   notify          — [neobvezno] true = skočne obavijesti pri promjeni stanja (zadano false)
# ============================================================================

";

pub fn help_header(lang: Language) -> &'static str {
    match lang {
        Language::Ru => CONFIG_HELP_HEADER_RU,
        Language::En => CONFIG_HELP_HEADER_EN,
        Language::Hr => CONFIG_HELP_HEADER_HR,
    }
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn deserialize_opt_port<'de, D>(deserializer: D) -> Result<Option<u16>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let opt: Option<u16> = serde::Deserialize::deserialize(deserializer)?;
    Ok(opt.filter(|&p| p > 0))
}

fn deserialize_opt_u32<'de, D>(deserializer: D) -> Result<Option<u32>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let opt: Option<u32> = serde::Deserialize::deserialize(deserializer)?;
    Ok(opt.filter(|&v| v > 0))
}

fn deserialize_opt_u64<'de, D>(deserializer: D) -> Result<Option<u64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let opt: Option<u64> = serde::Deserialize::deserialize(deserializer)?;
    Ok(opt.filter(|&v| v > 0))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckConfig {
    pub name: String,
    pub host: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(
        default,
        deserialize_with = "deserialize_opt_port",
        skip_serializing_if = "Option::is_none"
    )]
    pub port: Option<u16>,
    #[serde(default = "default_timeout")]
    pub timeout_ms: u64,
    #[serde(
        default,
        deserialize_with = "deserialize_opt_u64",
        skip_serializing_if = "Option::is_none"
    )]
    pub interval_sec: Option<u64>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub optional: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub notify: bool,
    #[serde(
        default,
        deserialize_with = "deserialize_opt_u32",
        skip_serializing_if = "Option::is_none"
    )]
    pub fail_threshold: Option<u32>,
    #[serde(
        default,
        deserialize_with = "deserialize_opt_u64",
        skip_serializing_if = "Option::is_none"
    )]
    pub warn_ms: Option<u64>,
    #[serde(
        default,
        deserialize_with = "deserialize_opt_port",
        skip_serializing_if = "Option::is_none"
    )]
    pub expect_status: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expect_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expect_ip: Option<String>,
    #[serde(
        default,
        deserialize_with = "deserialize_opt_u32",
        skip_serializing_if = "Option::is_none"
    )]
    pub cert_warn_days: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail_prefix: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload_hex: Option<String>,
    /// Echoes per ping check (2..=10) to measure packet loss; unset = one echo.
    #[serde(
        default,
        deserialize_with = "deserialize_opt_u32",
        skip_serializing_if = "Option::is_none"
    )]
    pub ping_count: Option<u32>,
    /// Name of the check this one is reached through (router, VPN, WAN): while that one
    /// is down, this check's failures are not reported as its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depends_on: Option<String>,
    /// Unix time until which the host is neither polled nor counted; `SNOOZE_FOREVER` = until resumed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snoozed_until: Option<i64>,
}

pub const SNOOZE_FOREVER: i64 = i64::MAX;

impl Default for CheckConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            host: String::new(),
            kind: "ping".into(),
            port: None,
            timeout_ms: default_timeout(),
            interval_sec: None,
            optional: false,
            notify: false,
            fail_threshold: None,
            warn_ms: None,
            expect_status: None,
            expect_text: None,
            expect_ip: None,
            cert_warn_days: None,
            detail_prefix: None,
            payload_hex: None,
            ping_count: None,
            depends_on: None,
            snoozed_until: None,
        }
    }
}

impl CheckConfig {
    /// End of an active snooze at unix time `now_ts` (`SNOOZE_FOREVER` when open-ended).
    pub fn snooze_end_at(&self, now_ts: i64) -> Option<i64> {
        self.snoozed_until.filter(|&t| t > now_ts)
    }

    pub fn is_snoozed(&self) -> bool {
        self.snooze_end_at(chrono::Local::now().timestamp())
            .is_some()
    }

    /// Некритичная проверка: при недоступности помечается жёлтым значком вместо красного креста
    /// и не переводит общую иконку трея в состояние ошибки.
    pub fn is_optional(&self) -> bool {
        self.optional
            || matches!(
                self.kind.as_str(),
                "ping_optional"
                    | "optional"
                    | "soft"
                    | "ping?"
                    | "tcp_optional"
                    | "udp_optional"
                    | "http_optional"
                    | "https_optional"
                    | "dns_optional"
                    | "minecraft_optional"
                    | "bedrock_optional"
            )
    }

    /// Базовый протокол проверки для маршрутизации в `checks::run_check`.
    pub fn base_kind(&self) -> &str {
        match self.kind.as_str() {
            "ping_optional" | "optional" | "soft" | "ping?" => "ping",
            "tcp_optional" => "tcp",
            "udp_optional" => "udp",
            "http_optional" => "http",
            "https_optional" => "https",
            "dns_optional" => "dns",
            "minecraft_optional" => "minecraft",
            "bedrock_optional" => "bedrock",
            other => other,
        }
    }

    /// Эффективный порт с учетом протокола (когда `port` не задан в TOML).
    pub fn effective_port(&self) -> u16 {
        match self.port.filter(|&p| p > 0) {
            Some(p) => p,
            None => match self.base_kind() {
                "https" => 443,
                "http" | "tcp" => 80,
                "dns" => 53,
                "minecraft" => crate::checks::minecraft::DEFAULT_PORT,
                "bedrock" => crate::checks::bedrock::DEFAULT_PORT,
                _ => 0,
            },
        }
    }

    pub fn effective_interval_sec(&self, global_interval_sec: u64) -> u64 {
        self.interval_sec
            .filter(|&v| v > 0)
            .unwrap_or(global_interval_sec)
            .max(1)
    }

    pub fn effective_fail_threshold(&self) -> u32 {
        self.fail_threshold.unwrap_or(1).max(1)
    }
}

fn default_timeout() -> u64 {
    3000
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SectionConfig {
    pub name: String,
    #[serde(default)]
    pub checks: Vec<CheckConfig>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub collapsed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SizePreset {
    #[serde(rename = "xs")]
    Xs,
    #[serde(rename = "s")]
    #[default]
    S,
    #[serde(rename = "m")]
    M,
    #[serde(rename = "l")]
    L,
    #[serde(rename = "xl")]
    Xl,
}

impl SizePreset {
    pub fn width(&self) -> f32 {
        match self {
            SizePreset::Xs => 120.0,
            SizePreset::S => 130.0, // Стандартная ширина гаджета Windows Sidebar
            SizePreset::M => 150.0,
            SizePreset::L => 170.0,
            SizePreset::Xl => 200.0,
        }
    }

    pub fn font_size(&self) -> f32 {
        match self {
            SizePreset::Xs => 10.0,
            SizePreset::S => 11.0,
            SizePreset::M => 12.0,
            SizePreset::L => 13.0,
            SizePreset::Xl => 14.0,
        }
    }

    pub fn header_font_size(&self) -> f32 {
        match self {
            SizePreset::Xs => 9.5,
            SizePreset::S => 10.5,
            SizePreset::M => 11.5,
            SizePreset::L => 12.5,
            SizePreset::Xl => 13.5,
        }
    }

    pub fn row_height(&self) -> f32 {
        match self {
            SizePreset::Xs => 16.0,
            SizePreset::S => 18.0,
            SizePreset::M => 20.0,
            SizePreset::L => 22.0,
            SizePreset::Xl => 24.0,
        }
    }

    pub fn header_height(&self) -> f32 {
        self.row_height()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default = "default_interval")]
    pub interval_sec: u64,
    #[serde(default = "default_opacity")]
    pub opacity: f32,
    /// Fade the whole widget to `faded_opacity` while there is nothing to report.
    #[serde(default, skip_serializing_if = "is_false")]
    pub fade_when_ok: bool,
    #[serde(
        default = "default_faded_opacity",
        skip_serializing_if = "is_default_faded_opacity"
    )]
    pub faded_opacity: f32,
    #[serde(default = "default_true")]
    pub always_on_top: bool,
    #[serde(default = "default_true")]
    pub edge_snapping: bool,
    #[serde(default = "default_true")]
    pub auto_update: bool,
    #[serde(default)]
    pub last_update_check_ts: i64,
    #[serde(default, alias = "tray_only")]
    pub hide_taskbar: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub show_latency_in_list: bool,
    /// Hosts without `warn_ms` get a latency threshold from their own recent median.
    #[serde(default, skip_serializing_if = "is_false")]
    pub auto_warn: bool,
    #[serde(default)]
    pub language: Language,
    #[serde(default)]
    pub theme: ThemeMode,
    #[serde(default)]
    pub size: SizePreset,
    #[serde(default)]
    pub custom_width: Option<f32>,
    #[serde(default)]
    pub custom_height: Option<f32>,
    #[serde(default)]
    pub window_pos: Option<[f32; 2]>,
    #[serde(default)]
    pub settings_window_pos: Option<[f32; 2]>,
    #[serde(default)]
    pub edit_window_pos: Option<[f32; 2]>,
    #[serde(default)]
    pub monitor_id: Option<String>,
    #[serde(default)]
    pub rel_pos: Option<[f32; 2]>,
    /// Top-left of `monitor_id` when `window_pos` was saved: when the monitor later sits elsewhere
    /// in the virtual desktop, the position is shifted by the same amount.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monitor_origin: Option<[f32; 2]>,
    #[serde(default)]
    pub fallback_active: bool,
    #[serde(default)]
    pub sections: Vec<SectionConfig>,
}

fn default_interval() -> u64 {
    5
}
fn default_opacity() -> f32 {
    0.85
}
fn default_faded_opacity() -> f32 {
    0.12
}
fn is_default_faded_opacity(v: &f32) -> bool {
    *v == default_faded_opacity()
}
fn default_true() -> bool {
    true
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            interval_sec: 5,
            opacity: 0.85,
            fade_when_ok: false,
            faded_opacity: default_faded_opacity(),
            always_on_top: true,
            edge_snapping: true,
            auto_update: true,
            last_update_check_ts: 0,
            hide_taskbar: false,
            show_latency_in_list: false,
            auto_warn: false,
            language: Language::Ru,
            theme: ThemeMode::System,
            size: SizePreset::S,
            custom_width: None,
            custom_height: None,
            window_pos: None,
            settings_window_pos: None,
            edit_window_pos: None,
            monitor_id: None,
            rel_pos: None,
            monitor_origin: None,
            fallback_active: false,
            sections: vec![],
        }
    }
}

fn exe_dir() -> PathBuf {
    let mut p = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
    p.pop();
    p
}

fn is_cargo_target_dir(dir: &std::path::Path) -> bool {
    let s = dir.to_string_lossy().to_lowercase();
    s.ends_with("\\target\\debug")
        || s.ends_with("\\target\\release")
        || s.contains("\\target\\debug\\")
        || s.contains("\\target\\release\\")
}

/// Портативный путь к Network.csv: приоритет — папка exe (изоляция нескольких копий).
pub fn network_csv_path() -> PathBuf {
    let dir = exe_dir();
    let e1 = dir.join("Network.csv");
    if e1.exists() {
        return e1;
    }
    let e2 = dir.join("network.csv");
    if e2.exists() {
        return e2;
    }
    if is_cargo_target_dir(&dir) {
        let p1 = PathBuf::from("Network.csv");
        if p1.exists() {
            return p1;
        }
        let p2 = PathBuf::from("network.csv");
        if p2.exists() {
            return p2;
        }
    }
    e1
}

/// Декодирует байты в строку с поддержкой как UTF-8, так и Windows-1251 (CP1251)
pub fn decode_text_lossy_cp1251(bytes: &[u8]) -> String {
    if let Ok(utf8) = std::str::from_utf8(bytes) {
        return utf8.to_string();
    }
    bytes
        .iter()
        .map(|&b| match b {
            0x00..=0x7F => b as char,
            0xA8 => 'Ё',
            0xB8 => 'ё',
            0xAA => 'Є',
            0xBA => 'є',
            0xAF => 'Ї',
            0xBF => 'ї',
            0xB2 => 'І',
            0xB3 => 'і',
            0xA5 => 'Ґ',
            0xB4 => 'ґ',
            0xA0 => '\u{00A0}',
            0xC0..=0xDF => char::from_u32(0x0410 + (b - 0xC0) as u32).unwrap_or('?'),
            0xE0..=0xFF => char::from_u32(0x0430 + (b - 0xE0) as u32).unwrap_or('?'),
            _ => '?',
        })
        .collect()
}

/// Импортирует секции и хосты из формата Network.csv оригинального Windows 7 Gadget
pub fn import_network_csv(path: &std::path::Path) -> Result<Vec<SectionConfig>, String> {
    let bytes = std::fs::read(path)
        .map_err(|e| format!("Не удалось прочитать {}: {}", path.display(), e))?;
    let text = decode_text_lossy_cp1251(&bytes);

    let mut sections: Vec<SectionConfig> = Vec::new();
    let mut current_sec: Option<SectionConfig> = None;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }

        if line.starts_with('<') {
            if let Some(sec) = current_sec.take() {
                sections.push(sec);
            }
            let name = line
                .trim_start_matches('<')
                .split('>')
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            current_sec = Some(SectionConfig {
                name,
                checks: Vec::new(),
                collapsed: false,
            });
        } else if let Some(ref mut sec) = current_sec {
            if let Some((name_part, host_part)) = line.split_once(',') {
                let name = name_part.trim().to_string();
                let host = host_part.trim().trim_end_matches(',').trim().to_string();
                if !name.is_empty() && !host.is_empty() {
                    sec.checks.push(CheckConfig {
                        name,
                        host,
                        kind: "ping".into(),
                        timeout_ms: 2000,
                        ..Default::default()
                    });
                }
            }
        }
    }

    if let Some(sec) = current_sec {
        sections.push(sec);
    }

    if sections.is_empty() {
        return Err("В файле не найдено секций <ИмяСекции>".into());
    }

    Ok(sections)
}

/// Экспортирует секции и хосты в формат Network.csv.
pub fn export_network_csv(
    path: &std::path::Path,
    sections: &[SectionConfig],
) -> Result<(), String> {
    let mut out = String::new();
    for (idx, sec) in sections.iter().enumerate() {
        if idx > 0 {
            out.push_str("\r\n");
        }
        out.push('<');
        out.push_str(sec.name.trim());
        out.push_str(">\r\n");
        for chk in &sec.checks {
            out.push_str(chk.name.trim());
            out.push_str(", ");
            out.push_str(chk.host.trim());
            out.push_str("\r\n");
        }
    }
    atomic_write(path, out.as_bytes())
        .map_err(|e| format!("Failed to write {}: {}", path.display(), e))
}

/// Портативный путь к конфигу: всегда рядом с exe (чтобы две копии из разных папок не мешали друг другу).
/// При запуске из target/(debug|release) через cargo допускается чтение из рабочей директории.
pub fn config_path() -> PathBuf {
    // Tests run from target/ and would otherwise find the real config in the working directory.
    if cfg!(test) {
        return std::env::temp_dir()
            .join(format!("netmon_widget_test_{}.toml", std::process::id()));
    }
    let dir = exe_dir();
    let exe_cfg = dir.join("netmon_widget.toml");
    if exe_cfg.exists() {
        return exe_cfg;
    }
    if is_cargo_target_dir(&dir) {
        let cwd_path = PathBuf::from("netmon_widget.toml");
        if cwd_path.exists() {
            return cwd_path;
        }
    }
    exe_cfg
}

pub fn atomic_write(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    let mut tmp_os = path.as_os_str().to_os_string();
    tmp_os.push(".tmp");
    let tmp_path = PathBuf::from(tmp_os);
    std::fs::write(&tmp_path, data)?;
    if std::fs::rename(&tmp_path, path).is_err() {
        let res = std::fs::write(path, data);
        let _ = std::fs::remove_file(&tmp_path);
        return res;
    }
    Ok(())
}

fn backup_corrupted_config(path: &std::path::Path) {
    let mut bak_os = path.as_os_str().to_os_string();
    bak_os.push(".bak");
    let _ = std::fs::copy(path, PathBuf::from(bak_os));
}

fn write_toml_with_header(path: &std::path::Path, cfg: &AppConfig) {
    if let Ok(s) = toml::to_string_pretty(cfg) {
        let content = format!("{}{}", help_header(cfg.language), s);
        let _ = atomic_write(path, content.as_bytes());
    }
}

pub fn try_load_config_from(path: &std::path::Path) -> Result<AppConfig, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("Failed to read {}: {}", path.display(), e))?;
    toml::from_str::<AppConfig>(&text).map_err(|e| format!("TOML parse error: {}", e))
}

fn example_config_path() -> Option<PathBuf> {
    let dir = exe_dir();
    let exe_ex = dir.join("netmon_widget.example.toml");
    if exe_ex.exists() {
        return Some(exe_ex);
    }
    if is_cargo_target_dir(&dir) {
        let cwd_ex = PathBuf::from("netmon_widget.example.toml");
        if cwd_ex.exists() {
            return Some(cwd_ex);
        }
    }
    None
}

pub fn load_config() -> AppConfig {
    let path = config_path();
    let mut cfg: AppConfig = if let Ok(text) = std::fs::read_to_string(&path) {
        match toml::from_str::<AppConfig>(&text) {
            Ok(c) => c,
            Err(_) => {
                backup_corrupted_config(&path);
                AppConfig::default()
            }
        }
    } else if let Some(ex_path) = example_config_path() {
        std::fs::read_to_string(&ex_path)
            .ok()
            .and_then(|t| toml::from_str(&t).ok())
            .unwrap_or_default()
    } else {
        AppConfig::default()
    };

    // Если секции отсутствуют или пусты, проверяем наличие Network.csv
    if cfg.sections.is_empty() {
        let csv_p = network_csv_path();
        if csv_p.exists() {
            if let Ok(imported) = import_network_csv(&csv_p) {
                cfg.sections = imported;
            }
        }
    }

    // Если и Network.csv нет, создаем базовый пример
    if cfg.sections.is_empty() {
        cfg.sections = vec![SectionConfig {
            name: "Internet".into(),
            collapsed: false,
            checks: vec![
                CheckConfig {
                    name: "DNS Cloudflare".into(),
                    host: "1.1.1.1".into(),
                    kind: "ping".into(),
                    timeout_ms: 2000,
                    ..Default::default()
                },
                CheckConfig {
                    name: "Google DNS".into(),
                    host: "8.8.8.8".into(),
                    kind: "dns".into(),
                    timeout_ms: 2000,
                    ..Default::default()
                },
                CheckConfig {
                    name: "Google HTTPS".into(),
                    host: "www.google.com".into(),
                    kind: "https".into(),
                    port: Some(443),
                    timeout_ms: 3000,
                    ..Default::default()
                },
            ],
        }];
    }

    if !path.exists() {
        write_toml_with_header(&path, &cfg);
    }

    cfg
}

/// Сохраняет настройки гаджета, НЕ затирая вручную отредактированные хосты и секции.
pub fn save_config(cfg: &AppConfig) {
    let path = config_path();
    if let Ok(text) = std::fs::read_to_string(&path) {
        match toml::from_str::<AppConfig>(&text) {
            Ok(mut disk_cfg) => {
                disk_cfg.interval_sec = cfg.interval_sec;
                disk_cfg.opacity = cfg.opacity;
                disk_cfg.fade_when_ok = cfg.fade_when_ok;
                disk_cfg.faded_opacity = cfg.faded_opacity;
                disk_cfg.always_on_top = cfg.always_on_top;
                disk_cfg.edge_snapping = cfg.edge_snapping;
                disk_cfg.auto_update = cfg.auto_update;
                disk_cfg.last_update_check_ts = cfg.last_update_check_ts;
                disk_cfg.hide_taskbar = cfg.hide_taskbar;
                disk_cfg.show_latency_in_list = cfg.show_latency_in_list;
                disk_cfg.language = cfg.language;
                disk_cfg.theme = cfg.theme.clone();
                disk_cfg.size = cfg.size;
                disk_cfg.custom_width = cfg.custom_width;
                disk_cfg.custom_height = cfg.custom_height;
                disk_cfg.window_pos = cfg.window_pos;
                disk_cfg.settings_window_pos = cfg.settings_window_pos;
                disk_cfg.edit_window_pos = cfg.edit_window_pos;
                disk_cfg.monitor_id = cfg.monitor_id.clone();
                disk_cfg.rel_pos = cfg.rel_pos;
                disk_cfg.monitor_origin = cfg.monitor_origin;
                disk_cfg.fallback_active = cfg.fallback_active;
                if disk_cfg.sections.is_empty() && !cfg.sections.is_empty() {
                    disk_cfg.sections = cfg.sections.clone();
                }
                write_toml_with_header(&path, &disk_cfg);
                return;
            }
            Err(_) => {
                backup_corrupted_config(&path);
            }
        }
    }
    write_toml_with_header(&path, cfg);
}

/// Полное сохранение конфига (включая секции/хосты) при редактировании через UI или импорте CSV.
pub fn save_config_with_sections(cfg: &AppConfig) {
    let path = config_path();
    write_toml_with_header(&path, cfg);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_config_without_new_fields_parses_and_omits_unset_keys() {
        let legacy_toml = r#"
interval_sec = 5
opacity = 0.85
always_on_top = true

[[sections]]
name = "Internet"

[[sections.checks]]
name = "DNS"
host = "1.1.1.1"
type = "dns"
timeout_ms = 2000

[[sections.checks]]
name = "Web"
host = "https://example.com/"
type = "https"
expect_status = 200
expect_text = "Example"
"#;

        let parsed: AppConfig = toml::from_str(legacy_toml).unwrap();
        assert_eq!(parsed.sections.len(), 1);
        let checks = &parsed.sections[0].checks;
        assert_eq!(checks.len(), 2);

        for chk in checks {
            assert_eq!(chk.expect_ip, None);
            assert_eq!(chk.cert_warn_days, None);
            assert_eq!(chk.detail_prefix, None);
            assert_eq!(chk.payload_hex, None);
        }

        let serialized = toml::to_string_pretty(&parsed).unwrap();
        assert!(!serialized.contains("expect_ip"));
        assert!(!serialized.contains("cert_warn_days"));
        assert!(!serialized.contains("detail_prefix"));
        assert!(!serialized.contains("payload_hex"));
    }

    #[test]
    fn extended_config_fields_and_udp_types_parse_and_roundtrip() {
        let new_toml = r#"
[[sections]]
name = "VPS"

[[sections.checks]]
name = "Node DNS"
host = "debian.example.net"
type = "dns"
expect_ip = "179.254.146.230, 2001:db8::1"

[[sections.checks]]
name = "Node Health"
host = "https://example.net/health.txt"
type = "https"
expect_text = "status=OK"
detail_prefix = "fail="
cert_warn_days = 14

[[sections.checks]]
name = "Zero Cert Days Ignored"
host = "https://example.net/"
type = "https"
cert_warn_days = 0

[[sections.checks]]
name = "QUIC Probe"
host = "example.net"
type = "udp_optional"
port = 443
payload_hex = "c000000001088394c8f03e51570800"
"#;

        let parsed: AppConfig = toml::from_str(new_toml).unwrap();
        let checks = &parsed.sections[0].checks;
        assert_eq!(checks.len(), 4);

        assert_eq!(
            checks[0].expect_ip.as_deref(),
            Some("179.254.146.230, 2001:db8::1")
        );
        assert_eq!(checks[1].detail_prefix.as_deref(), Some("fail="));
        assert_eq!(checks[1].cert_warn_days, Some(14));
        assert_eq!(checks[2].cert_warn_days, None);

        assert!(checks[3].is_optional());
        assert_eq!(checks[3].base_kind(), "udp");
        assert_eq!(checks[3].effective_port(), 443);
        assert_eq!(
            checks[3].payload_hex.as_deref(),
            Some("c000000001088394c8f03e51570800")
        );

        let serialized = toml::to_string_pretty(&parsed).unwrap();
        let reparsed: AppConfig = toml::from_str(&serialized).unwrap();
        assert_eq!(
            reparsed.sections[0].checks[0].expect_ip,
            checks[0].expect_ip
        );
        assert_eq!(reparsed.sections[0].checks[1].cert_warn_days, Some(14));
        assert_eq!(
            reparsed.sections[0].checks[1].detail_prefix.as_deref(),
            Some("fail=")
        );
        assert_eq!(
            reparsed.sections[0].checks[3].payload_hex,
            checks[3].payload_hex
        );
    }
}
