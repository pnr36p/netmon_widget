use crate::config::{AppConfig, CheckConfig, SectionConfig};
use chrono::{DateTime, Local};

#[derive(Debug, Clone)]
pub struct CheckResult {
    pub ok: bool,
    pub latency_ms: Option<u64>,
    pub cert_days_left: Option<u32>,
    /// Check-specific facts for the tooltip (players and version, banner line, ...).
    pub detail: Option<String>,
    /// `(received, sent)` when the check sent a ping series.
    pub packets: Option<(u32, u32)>,
    pub error: Option<String>,
    pub timestamp: DateTime<Local>,
}

#[derive(Debug, Clone)]
pub struct CheckState {
    pub config: CheckConfig,
    pub result: Option<CheckResult>,
    pub ok_count: u32,
    pub total_count: u32,
    pub last_ok_at: Option<DateTime<Local>>,
    pub consecutive_failures: u32,
    /// Topmost host of the `depends_on` chain that is down right now.
    pub blocked_by: Option<String>,
    /// The going-down notice was withheld because of a down parent: skip the recovery one too.
    pub down_notice_suppressed: bool,
    /// When the shown status began: the first failed check of an outage, or the recovery.
    pub status_since: Option<DateTime<Local>>,
    /// First failure of the current run of failures, before `fail_threshold` is reached.
    pub failing_since: Option<DateTime<Local>>,
    /// Latest results, oldest first: latency in ms, `None` for a failed check.
    pub latency_history: std::collections::VecDeque<Option<u32>>,
    /// Threshold from `auto_warn`, used when the host has no `warn_ms`.
    pub auto_warn_ms: Option<u64>,
}

/// How many recent results the tooltip graph shows.
pub const LATENCY_SAMPLES: usize = 60;

/// Answers needed before `auto_warn` trusts a host's median.
pub const AUTO_WARN_MIN_SAMPLES: usize = 20;

impl CheckState {
    pub fn new(config: CheckConfig) -> Self {
        Self {
            config,
            result: None,
            ok_count: 0,
            total_count: 0,
            last_ok_at: None,
            consecutive_failures: 0,
            blocked_by: None,
            down_notice_suppressed: false,
            status_since: None,
            failing_since: None,
            latency_history: std::collections::VecDeque::new(),
            auto_warn_ms: None,
        }
    }

    /// Down, but only because a host it is reached through is down.
    pub fn is_blocked(&self) -> bool {
        self.blocked_by.is_some() && self.result.as_ref().is_some_and(|r| !r.ok)
    }

    /// The last check failed, even if `fail_threshold` still shows the host as up.
    fn is_failing(&self) -> bool {
        !self.config.is_snoozed()
            && (self.consecutive_failures > 0 || self.result.as_ref().is_some_and(|r| !r.ok))
    }

    fn record_sample(&mut self, res: &CheckResult) {
        if self.latency_history.len() >= LATENCY_SAMPLES {
            self.latency_history.pop_front();
        }
        let sample = res
            .ok
            .then(|| res.latency_ms.unwrap_or(0).min(u32::MAX as u64) as u32);
        self.latency_history.push_back(sample);
    }

    /// Latency at or above which an answer counts as slow: `warn_ms`, else the automatic
    /// threshold. `warn_ms = 0` turns warnings off for the host.
    pub fn effective_warn_ms(&self) -> Option<u64> {
        match self.config.warn_ms {
            Some(0) => None,
            Some(w) => Some(w),
            None => self.auto_warn_ms,
        }
    }

    pub fn warn_is_auto(&self) -> bool {
        self.config.warn_ms.is_none() && self.auto_warn_ms.is_some()
    }

    /// 3× the median of recent answers, at least the median + 20 ms, so that a 1 ms LAN
    /// host does not turn yellow at 3 ms. Needs `AUTO_WARN_MIN_SAMPLES` answers first.
    fn update_auto_warn(&mut self, enabled: bool) {
        self.auto_warn_ms = None;
        if !enabled {
            return;
        }
        let mut v: Vec<u64> = self
            .latency_history
            .iter()
            .flatten()
            .map(|&ms| ms as u64)
            .collect();
        if v.len() < AUTO_WARN_MIN_SAMPLES {
            return;
        }
        v.sort_unstable();
        let median = v[v.len() / 2];
        self.auto_warn_ms = Some((median * 3).max(median + 20));
    }

    pub fn is_high_latency(&self) -> bool {
        let Some(warn) = self.effective_warn_ms() else {
            return false;
        };
        self.result
            .as_ref()
            .is_some_and(|r| r.ok && r.latency_ms.is_some_and(|ms| ms >= warn))
    }

    pub fn is_cert_expiring_soon(&self) -> bool {
        let Some(warn_days) = self.config.cert_warn_days.filter(|&d| d > 0) else {
            return false;
        };
        self.result
            .as_ref()
            .is_some_and(|r| r.ok && r.cert_days_left.is_some_and(|d| d < warn_days))
    }

    /// Some echoes of a ping series went unanswered while the host is still up.
    pub fn has_packet_loss(&self) -> bool {
        self.result
            .as_ref()
            .is_some_and(|r| r.ok && r.packets.is_some_and(|(rcv, sent)| rcv < sent))
    }

    pub fn has_warning(&self) -> bool {
        self.is_high_latency() || self.is_cert_expiring_soon() || self.has_packet_loss()
    }
}

#[derive(Debug, Clone)]
pub struct SectionState {
    pub name: String,
    pub checks: Vec<CheckState>,
    pub collapsed: bool,
}

#[derive(Debug, Clone)]
pub struct EditHostState {
    pub is_new: bool,
    pub section_idx: usize,
    pub check_idx: usize,
    pub target_section_idx: usize,
    pub name: String,
    pub host: String,
    pub base_kind: String,
    pub optional: bool,
    pub notify: bool,
    pub port_str: String,
    pub timeout_str: String,
    pub interval_str: String,
    pub fail_threshold_str: String,
    pub warn_ms_str: String,
    pub expect_status_str: String,
    pub expect_text: String,
    pub detail_prefix: String,
    pub cert_warn_days_str: String,
    pub expect_ip: String,
    pub payload_hex: String,
    pub ping_count_str: String,
    /// Name of the parent check; empty = none.
    pub depends_on: String,
    pub error_msg: Option<String>,
}

impl EditHostState {
    pub fn from_check(section_idx: usize, check_idx: usize, check: &CheckState) -> Self {
        Self {
            is_new: false,
            section_idx,
            check_idx,
            target_section_idx: section_idx,
            name: check.config.name.clone(),
            host: check.config.host.clone(),
            base_kind: check.config.base_kind().to_string(),
            optional: check.config.is_optional(),
            notify: check.config.notify,
            port_str: check.config.port.map(|p| p.to_string()).unwrap_or_default(),
            timeout_str: check.config.timeout_ms.to_string(),
            interval_str: check
                .config
                .interval_sec
                .map(|v| v.to_string())
                .unwrap_or_default(),
            fail_threshold_str: check
                .config
                .fail_threshold
                .map(|v| v.to_string())
                .unwrap_or_default(),
            warn_ms_str: check
                .config
                .warn_ms
                .map(|v| v.to_string())
                .unwrap_or_default(),
            expect_status_str: check
                .config
                .expect_status
                .map(|v| v.to_string())
                .unwrap_or_default(),
            expect_text: check.config.expect_text.clone().unwrap_or_default(),
            detail_prefix: check.config.detail_prefix.clone().unwrap_or_default(),
            cert_warn_days_str: check
                .config
                .cert_warn_days
                .map(|v| v.to_string())
                .unwrap_or_default(),
            expect_ip: check.config.expect_ip.clone().unwrap_or_default(),
            payload_hex: check.config.payload_hex.clone().unwrap_or_default(),
            ping_count_str: check
                .config
                .ping_count
                .map(|v| v.to_string())
                .unwrap_or_default(),
            depends_on: check.config.depends_on.clone().unwrap_or_default(),
            error_msg: None,
        }
    }

    pub fn clone_check(section_idx: usize, check: &CheckState, copy_suffix: &str) -> Self {
        let mut cloned = Self::from_check(section_idx, 0, check);
        cloned.is_new = true;
        cloned.name = format!("{}{}", check.config.name, copy_suffix);
        cloned
    }

    pub fn new_in_section(section_idx: usize) -> Self {
        Self {
            is_new: true,
            section_idx,
            check_idx: 0,
            target_section_idx: section_idx,
            name: String::new(),
            host: String::new(),
            base_kind: "ping".to_string(),
            optional: false,
            notify: false,
            port_str: String::new(),
            timeout_str: "2000".to_string(),
            interval_str: String::new(),
            fail_threshold_str: String::new(),
            warn_ms_str: String::new(),
            expect_status_str: String::new(),
            expect_text: String::new(),
            detail_prefix: String::new(),
            cert_warn_days_str: String::new(),
            expect_ip: String::new(),
            payload_hex: String::new(),
            ping_count_str: String::new(),
            depends_on: String::new(),
            error_msg: None,
        }
    }

    pub fn default_port_hint(&self, lang: crate::i18n::Language) -> &'static str {
        let s = crate::i18n::tr(lang);
        match self.base_kind.as_str() {
            "https" => s.hint_port_443,
            "http" | "tcp" => s.hint_port_80,
            "dns" => s.hint_port_53,
            "minecraft" => s.hint_port_minecraft,
            "bedrock" => s.hint_port_bedrock,
            "udp" => s.hint_port_required,
            _ => s.hint_port_none,
        }
    }
}

#[derive(Debug, Clone)]
pub struct EditGroupState {
    /// `None` — создание новой группы, `Some(idx)` — переименование существующей.
    pub section_idx: Option<usize>,
    pub name: String,
    pub error_msg: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragPayload {
    Check { sec_idx: usize, chk_idx: usize },
    Section { sec_idx: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayNotifyLevel {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayNotification {
    pub title: String,
    pub body: String,
    pub level: TrayNotifyLevel,
    /// The host a status notice is about; such notices are gathered and merged.
    pub subject: Option<String>,
}

pub struct AppState {
    pub config: AppConfig,
    pub sections: Vec<SectionState>,
    pub opacity: f32,
    pub show_settings: bool,
    pub settings_open_pos: Option<eframe::egui::Pos2>,
    pub editing_check: Option<EditHostState>,
    pub edit_open_pos: Option<eframe::egui::Pos2>,
    pub editing_group: Option<EditGroupState>,
    pub drag_state: Option<DragPayload>,
    pub main_outer_rect: Option<eframe::egui::Rect>,
    pub window_pos: Option<[f32; 2]>,
    pub is_checking: bool,
    pub manual_refresh_requested: bool,
    pub scheduler_needs_sync: bool,
    pub config_modified: Option<std::time::SystemTime>,
    pub active_resize: Option<crate::platform::WindowResizeSession>,
    pub is_user_dragging_window: bool,
    pub last_monitor_check: std::time::Instant,
    pub uptime_history: crate::history::UptimeHistory,
    pub last_history_save: std::time::Instant,
    pub autostart_enabled: bool,
    pub autostart_error: Option<String>,
    pub minimized_to_tray: bool,
    pub update_status: crate::updater::UpdateStatus,
    pub manual_update_check_requested: bool,
    pub restart_for_update_requested: bool,
    pub polling_paused: bool,
    pub notifications_muted: bool,
    pub notifications_muted_until: Option<std::time::Instant>,
    pub pending_notifications: std::collections::VecDeque<TrayNotification>,
    /// Between a system suspend and the resume notice: results are dropped.
    pub power_suspended: bool,
    /// After resume, failures are ignored until the network has come back up.
    pub resume_grace_until: Option<std::time::Instant>,
    /// Going-down notices of dependent hosts, held until their parent has been checked.
    pub staged_down_notices: Vec<StagedDownNotice>,
    /// When the tray first saw the host notices it is gathering into one balloon.
    pub notify_gather_since: Option<std::time::Instant>,
    /// This computer has no working link: no adapter is up with a gateway.
    pub local_net_down: bool,
    /// A link has been seen since start; only losing one is worth a notice.
    pub local_net_seen_up: bool,
    /// Where status transitions are written; `None` in tests.
    pub event_log: Option<std::path::PathBuf>,
    /// `fade_when_ok` may not fade the widget before this moment.
    pub awake_until: std::time::Instant,
    /// Share of the dark window backing to keep: 1 normally, 0 when fully faded.
    pub backdrop: f32,
    /// The system window border is currently switched off.
    pub frame_hidden: bool,
}

#[derive(Debug, Clone)]
pub struct StagedDownNotice {
    pub check_name: String,
    pub check_key: String,
    pub notification: TrayNotification,
    /// A parent result at least this recent saw the network when this host failed.
    pub parent_fresh_after: DateTime<Local>,
    /// Sent anyway by then, should the parent not report.
    pub deadline: std::time::Instant,
}

/// How long host status notices are gathered before they are shown as one.
pub const NOTIFY_GATHER: std::time::Duration = std::time::Duration::from_secs(3);

/// How long failures are ignored after the system resumes from sleep or hibernation.
pub const RESUME_GRACE: std::time::Duration = std::time::Duration::from_secs(60);

/// How long failures are ignored once the local link is back: DHCP, DNS and tunnels settle.
pub const NET_BACK_GRACE: std::time::Duration = std::time::Duration::from_secs(30);

/// How long the widget stays opaque after the last alarm is gone.
pub const FADE_HOLD_ALARM: std::time::Duration = std::time::Duration::from_secs(30);

/// How long the widget stays opaque after the pointer leaves it.
pub const FADE_HOLD_POINTER: std::time::Duration = std::time::Duration::from_secs(2);

impl AppState {
    pub fn from_config(cfg: &AppConfig) -> Self {
        let sections = cfg
            .sections
            .iter()
            .map(|s: &SectionConfig| SectionState {
                name: s.name.clone(),
                checks: s
                    .checks
                    .iter()
                    .map(|c| CheckState::new(c.clone()))
                    .collect(),
                collapsed: s.collapsed,
            })
            .collect();

        let config_modified = std::fs::metadata(crate::config::config_path())
            .and_then(|m| m.modified())
            .ok();

        Self {
            opacity: cfg.opacity,
            config: cfg.clone(),
            sections,
            show_settings: false,
            settings_open_pos: None,
            editing_check: None,
            edit_open_pos: None,
            editing_group: None,
            drag_state: None,
            main_outer_rect: None,
            window_pos: cfg.window_pos,
            is_checking: false,
            manual_refresh_requested: false,
            scheduler_needs_sync: false,
            config_modified,
            active_resize: None,
            is_user_dragging_window: false,
            last_monitor_check: std::time::Instant::now(),
            uptime_history: crate::history::UptimeHistory::load(),
            last_history_save: std::time::Instant::now(),
            autostart_enabled: crate::platform::is_autostart_enabled(),
            autostart_error: None,
            minimized_to_tray: false,
            update_status: crate::updater::UpdateStatus::Idle,
            manual_update_check_requested: false,
            restart_for_update_requested: false,
            polling_paused: false,
            notifications_muted: false,
            notifications_muted_until: None,
            pending_notifications: std::collections::VecDeque::new(),
            power_suspended: false,
            resume_grace_until: None,
            staged_down_notices: Vec::new(),
            notify_gather_since: None,
            local_net_down: false,
            local_net_seen_up: false,
            event_log: (!cfg!(test)).then(crate::eventlog::log_path),
            awake_until: std::time::Instant::now(),
            backdrop: 1.0,
            frame_hidden: false,
        }
        .with_dependencies()
    }

    fn with_dependencies(mut self) -> Self {
        self.refresh_dependencies();
        self
    }

    fn position_of(&self, name: &str, key: &str) -> Option<(usize, usize)> {
        self.sections.iter().enumerate().find_map(|(si, sec)| {
            sec.checks
                .iter()
                .position(|ch| {
                    ch.config.name == name && crate::history::check_history_key(&ch.config) == key
                })
                .map(|ci| (si, ci))
        })
    }

    /// The check `depends_on` names; the first match wins and a check never depends on itself.
    fn parent_of(&self, si: usize, ci: usize) -> Option<(usize, usize)> {
        let name = self
            .sections
            .get(si)?
            .checks
            .get(ci)?
            .config
            .depends_on
            .as_deref()?;
        let name = name.trim();
        self.sections.iter().enumerate().find_map(|(psi, sec)| {
            sec.checks
                .iter()
                .enumerate()
                .find(|&(pci, ch)| (psi, pci) != (si, ci) && ch.config.name.trim() == name)
                .map(|(pci, _)| (psi, pci))
        })
    }

    /// Recomputes `blocked_by` for every check from the current parent states.
    pub fn refresh_dependencies(&mut self) {
        let mut blocked = Vec::new();
        for (si, sec) in self.sections.iter().enumerate() {
            for ci in 0..sec.checks.len() {
                let mut seen = vec![(si, ci)];
                let mut top_down = None;
                let mut cur = (si, ci);
                while let Some(p) = self.parent_of(cur.0, cur.1) {
                    if seen.contains(&p) {
                        break;
                    }
                    seen.push(p);
                    let parent = &self.sections[p.0].checks[p.1];
                    if parent.is_failing() {
                        top_down = Some(parent.config.name.clone());
                    }
                    cur = p;
                }
                blocked.push((si, ci, top_down));
            }
        }
        for (si, ci, b) in blocked {
            self.sections[si].checks[ci].blocked_by = b;
        }
    }

    /// Number of checks reached, directly or not, through the check at `(si, ci)`.
    fn dependents_count(&self, si: usize, ci: usize) -> usize {
        let mut count = 0;
        for (csi, sec) in self.sections.iter().enumerate() {
            for cci in 0..sec.checks.len() {
                let mut seen = vec![(csi, cci)];
                let mut cur = (csi, cci);
                while let Some(p) = self.parent_of(cur.0, cur.1) {
                    if seen.contains(&p) {
                        break;
                    }
                    if p == (si, ci) {
                        count += 1;
                        break;
                    }
                    seen.push(p);
                    cur = p;
                }
            }
        }
        count
    }

    /// Sends or drops held going-down notices once their parent's state is known.
    pub fn flush_staged_notices(&mut self) {
        self.refresh_dependencies();
        let now = std::time::Instant::now();
        for notice in std::mem::take(&mut self.staged_down_notices) {
            let Some((si, ci)) = self.position_of(&notice.check_name, &notice.check_key) else {
                continue;
            };
            let parent_answered = self.parent_of(si, ci).is_none_or(|(psi, pci)| {
                let p = &self.sections[psi].checks[pci];
                p.config.is_snoozed()
                    || p.result
                        .as_ref()
                        .is_some_and(|r| r.timestamp >= notice.parent_fresh_after)
            });
            let ch = &mut self.sections[si].checks[ci];
            if ch.result.as_ref().is_none_or(|r| r.ok) {
                continue;
            }
            if ch.blocked_by.is_some() {
                ch.down_notice_suppressed = true;
                continue;
            }
            if parent_answered || now >= notice.deadline {
                self.push_notification(notice.notification);
            } else {
                self.staged_down_notices.push(notice);
            }
        }
    }

    /// Next balloon to show. Host status notices wait `NOTIFY_GATHER` so that a burst
    /// of them becomes one balloon per direction (down, back online).
    pub fn take_notification(&mut self) -> Option<TrayNotification> {
        self.take_notification_at(std::time::Instant::now())
    }

    fn take_notification_at(&mut self, now: std::time::Instant) -> Option<TrayNotification> {
        let Some(front) = self.pending_notifications.front() else {
            self.notify_gather_since = None;
            return None;
        };
        if front.subject.is_none() {
            return self.pending_notifications.pop_front();
        }
        let since = *self.notify_gather_since.get_or_insert(now);
        if now.duration_since(since) < NOTIFY_GATHER {
            return None;
        }
        self.notify_gather_since = None;

        let mut down = Vec::new();
        let mut up = Vec::new();
        let mut rest = std::collections::VecDeque::new();
        for n in self.pending_notifications.drain(..) {
            match (&n.subject, n.level) {
                (None, _) => rest.push_back(n),
                (Some(_), TrayNotifyLevel::Info) => up.push(n),
                (Some(_), _) => down.push(n),
            }
        }
        let lang = self.config.language;
        let merged = [merge_notices(down, lang), merge_notices(up, lang)];
        for n in merged.into_iter().flatten().rev() {
            rest.push_front(n);
        }
        self.pending_notifications = rest;
        self.pending_notifications.pop_front()
    }

    fn log_event(&self, line: &str) {
        if let Some(path) = &self.event_log {
            crate::eventlog::append(path, line);
        }
    }

    fn push_notification(&mut self, notif: TrayNotification) {
        if self.pending_notifications.len() >= 32 {
            self.pending_notifications.pop_front();
        }
        self.pending_notifications.push_back(notif);
    }

    /// Проверяет, изменился ли файл .toml на диске, и при необходимости перезагружает хосты.
    pub fn reload_if_modified(&mut self) -> bool {
        let path = crate::config::config_path();
        self.reload_from_path_if_modified(&path)
    }

    pub fn reload_from_path_if_modified(&mut self, path: &std::path::Path) -> bool {
        if let Ok(meta) = std::fs::metadata(path) {
            if let Ok(mtime) = meta.modified() {
                if self.config_modified.is_none() {
                    self.config_modified = Some(mtime);
                    return false;
                }
                if Some(mtime) != self.config_modified {
                    self.config_modified = Some(mtime);
                    if let Ok(mut new_cfg) = crate::config::try_load_config_from(path) {
                        crate::theme::custom::reload();
                        if new_cfg.sections.is_empty() && !self.config.sections.is_empty() {
                            new_cfg.sections = self.config.sections.clone();
                        }
                        self.apply_new_config(new_cfg);
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Применяет новый конфиг, сохраняя уже полученные статусы проверок для существующих хостов.
    pub fn apply_new_config(&mut self, new_cfg: AppConfig) {
        self.config = new_cfg.clone();
        self.opacity = new_cfg.opacity;

        let mut new_sections = Vec::new();
        for s in &new_cfg.sections {
            let mut checks = Vec::new();
            for c in &s.checks {
                let existing = self
                    .sections
                    .iter()
                    .flat_map(|sec| sec.checks.iter())
                    .find(|ch| {
                        ch.config.name == c.name
                            && ch.config.host == c.host
                            && ch.config.base_kind() == c.base_kind()
                            && ch.config.effective_port() == c.effective_port()
                    })
                    .or_else(|| {
                        self.sections
                            .iter()
                            .flat_map(|sec| sec.checks.iter())
                            .find(|ch| {
                                ch.config.host == c.host
                                    && ch.config.base_kind() == c.base_kind()
                                    && ch.config.effective_port() == c.effective_port()
                            })
                    });

                checks.push(CheckState {
                    config: c.clone(),
                    result: existing.and_then(|ch| ch.result.clone()),
                    ok_count: existing.map(|ch| ch.ok_count).unwrap_or(0),
                    total_count: existing.map(|ch| ch.total_count).unwrap_or(0),
                    last_ok_at: existing.and_then(|ch| ch.last_ok_at),
                    consecutive_failures: existing.map(|ch| ch.consecutive_failures).unwrap_or(0),
                    blocked_by: None,
                    down_notice_suppressed: existing.is_some_and(|ch| ch.down_notice_suppressed),
                    status_since: existing.and_then(|ch| ch.status_since),
                    failing_since: existing.and_then(|ch| ch.failing_since),
                    latency_history: existing
                        .map(|ch| ch.latency_history.clone())
                        .unwrap_or_default(),
                    auto_warn_ms: None,
                });
            }
            new_sections.push(SectionState {
                name: s.name.clone(),
                checks,
                collapsed: s.collapsed,
            });
        }
        self.sections = new_sections;
        for ch in self
            .sections
            .iter_mut()
            .flat_map(|sec| sec.checks.iter_mut())
        {
            ch.update_auto_warn(new_cfg.auto_warn);
        }
        self.refresh_dependencies();
    }

    pub fn is_notifications_muted(&mut self) -> bool {
        if let Some(until) = self.notifications_muted_until {
            if std::time::Instant::now() >= until {
                self.notifications_muted_until = None;
            } else {
                return true;
            }
        }
        self.notifications_muted
    }

    pub fn on_system_suspend(&mut self) {
        self.power_suspended = true;
        self.log_event("SLEEP  system suspend");
    }

    pub fn on_system_resume(&mut self) {
        self.log_event("WAKE   system resume");
        self.power_suspended = false;
        self.resume_grace_until = Some(std::time::Instant::now() + RESUME_GRACE);
    }

    /// Called by the link watcher. Losing the link holds host failures and their notices
    /// (one "no network" notice instead); getting it back starts a short grace period.
    pub fn set_local_network(&mut self, up: bool) {
        let s = crate::i18n::tr(self.config.language);
        let quiet = self.ignores_failures_for_power() || self.is_notifications_muted();
        if up {
            self.local_net_seen_up = true;
            if !self.local_net_down {
                return;
            }
            self.local_net_down = false;
            self.log_event("NET    network is back");
            let until = std::time::Instant::now() + NET_BACK_GRACE;
            self.resume_grace_until = Some(self.resume_grace_until.map_or(until, |u| u.max(until)));
            if !quiet {
                self.push_notification(TrayNotification {
                    title: s.notify_net_back_title.to_string(),
                    body: s.notify_net_back_body.to_string(),
                    level: TrayNotifyLevel::Info,
                    subject: None,
                });
            }
            return;
        }
        if self.local_net_down || !self.local_net_seen_up {
            return;
        }
        self.local_net_down = true;
        self.log_event("NET    no network: no adapter is up with a gateway");
        // Hosts that failed just before the loss was noticed failed because of it:
        // drop their queued notices, and with them the "back online" ones to come.
        let mut dropped: Vec<String> = self
            .staged_down_notices
            .drain(..)
            .map(|n| n.check_name)
            .collect();
        self.pending_notifications.retain(|n| match &n.subject {
            Some(name) if n.level != TrayNotifyLevel::Info => {
                dropped.push(name.clone());
                false
            }
            _ => true,
        });
        for ch in self
            .sections
            .iter_mut()
            .flat_map(|sec| sec.checks.iter_mut())
        {
            if dropped.contains(&ch.config.name) {
                ch.down_notice_suppressed = true;
            }
        }
        if !quiet {
            self.push_notification(TrayNotification {
                title: s.notify_net_lost_title.to_string(),
                body: s.notify_net_lost_body.to_string(),
                level: TrayNotifyLevel::Warning,
                subject: None,
            });
        }
    }

    /// True while results would only reflect the machine's own network being down.
    fn ignores_failures_for_power(&mut self) -> bool {
        if self.power_suspended {
            return true;
        }
        match self.resume_grace_until {
            Some(until) if std::time::Instant::now() < until => true,
            Some(_) => {
                self.resume_grace_until = None;
                false
            }
            None => false,
        }
    }

    pub fn toggle_section_collapsed(&mut self, sec_idx: usize) {
        if let Some(sec) = self.sections.get_mut(sec_idx) {
            sec.collapsed = !sec.collapsed;
            if let Some(cfg_sec) = self.config.sections.get_mut(sec_idx) {
                cfg_sec.collapsed = sec.collapsed;
            }
            crate::config::save_config_with_sections(&self.config);
            self.config_modified = std::fs::metadata(crate::config::config_path())
                .and_then(|m| m.modified())
                .ok();
        }
    }

    pub fn apply_result_checked(
        &mut self,
        section_idx: usize,
        check_idx: usize,
        check_key: &str,
        res: CheckResult,
    ) {
        let matches_at_idx = self
            .sections
            .get(section_idx)
            .and_then(|sec| sec.checks.get(check_idx))
            .is_some_and(|ch| crate::history::check_history_key(&ch.config) == check_key);

        if matches_at_idx {
            self.apply_result(section_idx, check_idx, res);
            return;
        }

        for (si, sec) in self.sections.iter().enumerate() {
            for (ci, ch) in sec.checks.iter().enumerate() {
                if crate::history::check_history_key(&ch.config) == check_key {
                    self.apply_result(si, ci, res);
                    return;
                }
            }
        }
    }

    pub fn apply_result(&mut self, section_idx: usize, check_idx: usize, res: CheckResult) {
        self.apply_result_inner(section_idx, check_idx, res);
        // Even a failure below `fail_threshold` can block dependents or release held notices.
        self.flush_staged_notices();
    }

    fn apply_result_inner(&mut self, section_idx: usize, check_idx: usize, res: CheckResult) {
        // Around sleep the local link is down: a failure says nothing about the host.
        if self.power_suspended
            || (!res.ok && (self.local_net_down || self.ignores_failures_for_power()))
        {
            return;
        }
        let lang = self.config.language;
        let muted = self.is_notifications_muted();
        let global_interval = self.config.interval_sec;
        let auto_warn = self.config.auto_warn;
        let parent = self
            .parent_of(section_idx, check_idx)
            .map(|(psi, pci)| self.sections[psi].checks[pci].config.clone());
        let dependents = self.dependents_count(section_idx, check_idx);
        let mut staged = None;
        if let Some(sec) = self.sections.get_mut(section_idx) {
            if let Some(ch) = sec.checks.get_mut(check_idx) {
                // A check snoozed while it was in flight: its result is no longer wanted.
                if ch.config.is_snoozed() {
                    return;
                }
                let prev_ok = ch.result.as_ref().map(|r| r.ok);
                ch.record_sample(&res);
                ch.update_auto_warn(auto_warn);
                let threshold = ch.config.effective_fail_threshold();
                ch.total_count = ch.total_count.saturating_add(1);

                let effective_ok = if res.ok {
                    ch.consecutive_failures = 0;
                    ch.failing_since = None;
                    ch.ok_count = ch.ok_count.saturating_add(1);
                    ch.last_ok_at = Some(res.timestamp);
                    true
                } else {
                    ch.consecutive_failures = ch.consecutive_failures.saturating_add(1);
                    ch.failing_since.get_or_insert(res.timestamp);
                    ch.consecutive_failures < threshold
                };

                if !res.ok && effective_ok {
                    if let Some(prev) = ch.result.as_mut() {
                        prev.timestamp = res.timestamp;
                        prev.error = res.error;
                    }
                    self.uptime_history
                        .record(&ch.config, res.timestamp.timestamp(), true);
                    return;
                }

                self.uptime_history
                    .record(&ch.config, res.timestamp.timestamp(), res.ok);
                let log_line = transition_log_line(&ch.config, prev_ok, &res, ch.status_since);
                // A host up at start has no known "since"; one down at start is down
                // at least since its first failure.
                if !res.ok && prev_ok != Some(false) {
                    ch.status_since = ch.failing_since.or(Some(res.timestamp));
                } else if res.ok && prev_ok == Some(false) {
                    ch.status_since = Some(res.timestamp);
                }
                // A host whose going-down notice was withheld and is still down gets
                // another chance once its parent is back: its failure is then its own.
                let renotify = !res.ok && ch.down_notice_suppressed;
                if renotify {
                    ch.down_notice_suppressed = false;
                }
                let notice_prev_ok = if renotify { None } else { prev_ok };
                let notif = if ch.config.notify && !muted {
                    build_status_notification(&ch.config, notice_prev_ok, &res, dependents, lang)
                } else {
                    None
                };
                if res.ok {
                    let check_name = ch.config.name.clone();
                    let was_staged = self.staged_down_notices.len();
                    self.staged_down_notices
                        .retain(|n| n.check_name != check_name);
                    let withheld = std::mem::take(&mut ch.down_notice_suppressed)
                        || self.staged_down_notices.len() != was_staged;
                    if let Some(n) = notif.filter(|_| !withheld) {
                        self.pending_notifications.push_back(n);
                    }
                } else if let Some(n) = notif {
                    match &parent {
                        // Hold it: the parent may turn out to be the one that is down.
                        Some(p) => {
                            let slack =
                                chrono::Duration::milliseconds(ch.config.timeout_ms as i64 + 1000);
                            let wait = std::time::Duration::from_millis(
                                p.effective_interval_sec(global_interval) * 1000
                                    + p.timeout_ms
                                    + 2000,
                            );
                            staged = Some(StagedDownNotice {
                                check_name: ch.config.name.clone(),
                                check_key: crate::history::check_history_key(&ch.config),
                                notification: n,
                                parent_fresh_after: res.timestamp - slack,
                                deadline: std::time::Instant::now() + wait,
                            });
                        }
                        None => self.pending_notifications.push_back(n),
                    }
                }
                ch.result = Some(res);
                if let (Some(line), Some(path)) = (log_line, &self.event_log) {
                    crate::eventlog::append(path, &line);
                }
            }
        }
        while self.pending_notifications.len() > 32 {
            self.pending_notifications.pop_front();
        }
        if let Some(n) = staged {
            self.staged_down_notices.push(n);
        }
    }

    /// Stops polling a host for `minutes` (`u64::MAX` = until resumed, `0` = resume now).
    /// A snoozed host is shown greyed out and counts neither as up nor as down.
    pub fn snooze_check(&mut self, sec_idx: usize, chk_idx: usize, minutes: u64) {
        let until = match minutes {
            0 => None,
            u64::MAX => Some(crate::config::SNOOZE_FOREVER),
            m => Some(Local::now().timestamp() + (m.min(60 * 24 * 365) as i64) * 60),
        };
        let Some(cfg) = self
            .config
            .sections
            .get_mut(sec_idx)
            .and_then(|s| s.checks.get_mut(chk_idx))
        else {
            return;
        };
        cfg.snoozed_until = until;
        if let Some(ch) = self
            .sections
            .get_mut(sec_idx)
            .and_then(|s| s.checks.get_mut(chk_idx))
        {
            ch.config.snoozed_until = until;
            ch.consecutive_failures = 0;
            ch.failing_since = None;
            ch.status_since = None;
            ch.latency_history.clear();
            ch.auto_warn_ms = None;
            // After a pause the old status is stale: show "pending" until the next check.
            ch.result = None;
        }
        self.sync_config_to_disk();
    }

    pub fn save_settings_to_disk(&mut self) {
        self.config.opacity = self.opacity;
        crate::config::save_config(&self.config);
        self.config_modified = std::fs::metadata(crate::config::config_path())
            .and_then(|m| m.modified())
            .ok();
    }

    pub fn sync_config_to_disk(&mut self) {
        self.config.opacity = self.opacity;
        crate::config::save_config_with_sections(&self.config);
        self.config_modified = std::fs::metadata(crate::config::config_path())
            .and_then(|m| m.modified())
            .ok();
        self.scheduler_needs_sync = true;
        self.refresh_dependencies();
    }

    pub fn open_settings(&mut self) {
        if !self.show_settings {
            // Pick up theme files added or edited while the app was running.
            crate::theme::custom::reload();
            let size = crate::ui::settings::clamped_window_size(
                self.config.language,
                self.main_outer_rect,
            );
            self.settings_open_pos = crate::monitor::place_child_near_main(
                self.main_outer_rect,
                size,
                self.config.settings_window_pos,
            );
            self.show_settings = true;
        }
    }

    pub fn open_edit_host(&mut self, edit: EditHostState) {
        if self.editing_check.is_none() && self.editing_group.is_none() {
            self.edit_open_pos = crate::monitor::place_child_near_main(
                self.main_outer_rect,
                eframe::egui::Vec2::new(385.0, 585.0),
                self.config.edit_window_pos,
            );
        }
        self.editing_group = None;
        self.editing_check = Some(edit);
    }

    pub fn open_edit_group(&mut self, group: EditGroupState) {
        if self.editing_check.is_none() && self.editing_group.is_none() {
            self.edit_open_pos = crate::monitor::place_child_near_main(
                self.main_outer_rect,
                eframe::egui::Vec2::new(340.0, 155.0),
                self.config.edit_window_pos,
            );
        }
        self.editing_check = None;
        self.editing_group = Some(group);
    }

    pub fn delete_check(&mut self, sec_idx: usize, chk_idx: usize) {
        if sec_idx < self.config.sections.len()
            && chk_idx < self.config.sections[sec_idx].checks.len()
        {
            self.config.sections[sec_idx].checks.remove(chk_idx);
        }
        if sec_idx < self.sections.len() && chk_idx < self.sections[sec_idx].checks.len() {
            self.sections[sec_idx].checks.remove(chk_idx);
        }
        self.sync_config_to_disk();
    }

    pub fn delete_section(&mut self, sec_idx: usize) {
        if sec_idx < self.config.sections.len() {
            self.config.sections.remove(sec_idx);
        }
        if sec_idx < self.sections.len() {
            self.sections.remove(sec_idx);
        }
        self.sync_config_to_disk();
    }

    pub fn move_check(&mut self, from: (usize, usize), to: (usize, usize)) -> (usize, usize) {
        let (fs, fc) = from;
        let (ts, mut tc) = to;
        if fs >= self.sections.len()
            || ts >= self.sections.len()
            || fc >= self.sections[fs].checks.len()
            || fs >= self.config.sections.len()
            || ts >= self.config.sections.len()
            || fc >= self.config.sections[fs].checks.len()
        {
            return from;
        }
        let cfg_item = self.config.sections[fs].checks.remove(fc);
        let st_item = self.sections[fs].checks.remove(fc);

        let dest_len = self.sections[ts].checks.len();
        if fs == ts && tc > dest_len {
            tc = dest_len;
        } else {
            tc = tc.min(dest_len);
        }
        self.config.sections[ts].checks.insert(tc, cfg_item);
        self.sections[ts].checks.insert(tc, st_item);
        (ts, tc)
    }

    pub fn swap_sections(&mut self, a: usize, b: usize) {
        if a < self.sections.len()
            && b < self.sections.len()
            && a < self.config.sections.len()
            && b < self.config.sections.len()
            && a != b
        {
            self.config.sections.swap(a, b);
            self.sections.swap(a, b);
        }
    }

    #[allow(dead_code)]
    pub fn error_count(&self) -> usize {
        let mut count = 0;
        for sec in &self.sections {
            for ch in &sec.checks {
                if !ch.config.is_optional() {
                    if let Some(r) = &ch.result {
                        if !r.ok {
                            count += 1;
                        }
                    }
                }
            }
        }
        count
    }
}

/// Сообщение от планировщика к UI.
#[derive(Debug)]
pub enum CheckUpdate {
    Started,
    Result {
        section_idx: usize,
        check_idx: usize,
        check_key: String,
        result: CheckResult,
    },
    Finished,
}

/// Агрегированное состояние всех узлов для иконки трея.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverallStatus {
    Ok,
    Pending,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusSummary {
    pub overall: OverallStatus,
    pub online_count: usize,
    pub total_count: usize,
    pub optional_down_count: usize,
    pub down_critical_names: Vec<String>,
    pub paused: bool,
    pub offline: bool,
}

impl AppState {
    pub fn overall_status(&self) -> OverallStatus {
        let mut any_err = false;
        let mut any_pending = false;
        for sec in &self.sections {
            for ch in sec.checks.iter().filter(|c| !c.config.is_snoozed()) {
                let opt = ch.config.is_optional();
                match &ch.result {
                    Some(r) if r.ok => {}
                    Some(_) if ch.is_blocked() => {}
                    Some(_) => {
                        if !opt {
                            any_err = true;
                        }
                    }
                    None => {
                        if !opt {
                            any_pending = true;
                        }
                    }
                }
            }
        }
        if any_err {
            OverallStatus::Error
        } else if any_pending {
            OverallStatus::Pending
        } else {
            OverallStatus::Ok
        }
    }

    /// Something to look at: a critical host is down or not checked yet, there is no
    /// network, or polling is paused. Warnings and optional hosts do not count.
    pub fn needs_attention(&self) -> bool {
        self.local_net_down || self.polling_paused || self.overall_status() != OverallStatus::Ok
    }

    /// Time left before the widget may fade; zero means fade now.
    pub fn awake_for(
        &mut self,
        now: std::time::Instant,
        pointer_busy: bool,
    ) -> std::time::Duration {
        let hold = if self.needs_attention() {
            Some(FADE_HOLD_ALARM)
        } else {
            pointer_busy.then_some(FADE_HOLD_POINTER)
        };
        if let Some(hold) = hold {
            self.awake_until = self.awake_until.max(now + hold);
        }
        self.awake_until.saturating_duration_since(now)
    }

    pub fn status_summary(&self) -> StatusSummary {
        let mut online_count = 0usize;
        let mut total_count = 0usize;
        let mut optional_down_count = 0usize;
        let mut down_critical_names = Vec::new();

        for sec in &self.sections {
            for ch in sec.checks.iter().filter(|c| !c.config.is_snoozed()) {
                total_count += 1;
                let opt = ch.config.is_optional();
                if let Some(r) = &ch.result {
                    if r.ok {
                        online_count += 1;
                    } else if ch.is_blocked() {
                        // Already accounted for by the host it is reached through.
                    } else if opt {
                        optional_down_count += 1;
                    } else {
                        down_critical_names.push(ch.config.name.clone());
                    }
                }
            }
        }

        StatusSummary {
            overall: self.overall_status(),
            online_count,
            total_count,
            optional_down_count,
            down_critical_names,
            paused: self.polling_paused,
            offline: self.local_net_down,
        }
    }
}

fn build_status_notification(
    cfg: &CheckConfig,
    prev_ok: Option<bool>,
    res: &CheckResult,
    dependents: usize,
    lang: crate::i18n::Language,
) -> Option<TrayNotification> {
    let s = crate::i18n::tr(lang);
    if !res.ok && prev_ok != Some(false) {
        let title = if cfg.is_optional() {
            s.notify_title_opt_down
        } else {
            s.notify_title_down
        };
        let reason = res
            .error
            .as_deref()
            .filter(|e| !e.is_empty())
            .map(|e| format!(" — {}", e))
            .unwrap_or_default();
        let mut body = format!(
            "{} ({}) {}{}",
            cfg.name, cfg.host, s.notify_unreachable, reason
        );
        if dependents > 0 {
            body.push('\n');
            body.push_str(&s.notify_dependents.replace("{}", &dependents.to_string()));
        }
        let level = if cfg.is_optional() {
            TrayNotifyLevel::Warning
        } else {
            TrayNotifyLevel::Error
        };
        return Some(TrayNotification {
            title: title.to_string(),
            body,
            level,
            subject: Some(cfg.name.clone()),
        });
    }
    if res.ok && prev_ok == Some(false) {
        let latency = res
            .latency_ms
            .map(|ms| format!(" ({} {})", ms, s.tt_ms))
            .unwrap_or_default();
        let body = format!(
            "{} ({}) {}{}",
            cfg.name, cfg.host, s.notify_back_online, latency
        );
        return Some(TrayNotification {
            title: s.notify_title_up.to_string(),
            body,
            level: TrayNotifyLevel::Info,
            subject: Some(cfg.name.clone()),
        });
    }
    None
}

/// `DOWN   NAS (192.168.4.10, ping) — Timeout` or `UP     NAS (…) — 4 ms, down 2 h 15 min`.
/// Hosts found up at start are not logged, those found down are.
fn transition_log_line(
    cfg: &CheckConfig,
    prev_ok: Option<bool>,
    res: &CheckResult,
    since: Option<DateTime<Local>>,
) -> Option<String> {
    let host = format!("{} ({}, {})", cfg.name, cfg.host, cfg.base_kind());
    if !res.ok && prev_ok != Some(false) {
        let reason = res.error.as_deref().filter(|e| !e.trim().is_empty());
        return Some(match reason {
            Some(e) => format!("DOWN   {} — {}", host, e.trim()),
            None => format!("DOWN   {}", host),
        });
    }
    if res.ok && prev_ok == Some(false) {
        let mut parts = Vec::new();
        if let Some(ms) = res.latency_ms {
            parts.push(format!("{} ms", ms));
        }
        if let Some(t) = since {
            let secs = (res.timestamp - t).num_seconds();
            let dur = crate::ui::tooltip::fmt_duration(secs, crate::i18n::Language::En);
            parts.push(format!("down {}", dur));
        }
        return Some(if parts.is_empty() {
            format!("UP     {}", host)
        } else {
            format!("UP     {} — {}", host, parts.join(", "))
        });
    }
    None
}

/// One notice stays as it is; several become "N hosts down: A, B, C…".
/// The result has no subject, so it is shown without another gathering delay.
fn merge_notices(
    mut notices: Vec<TrayNotification>,
    lang: crate::i18n::Language,
) -> Option<TrayNotification> {
    if notices.len() <= 1 {
        return notices
            .pop()
            .map(|n| TrayNotification { subject: None, ..n });
    }
    let s = crate::i18n::tr(lang);
    let is_up = notices[0].level == TrayNotifyLevel::Info;
    let level = if is_up {
        TrayNotifyLevel::Info
    } else if notices.iter().any(|n| n.level == TrayNotifyLevel::Error) {
        TrayNotifyLevel::Error
    } else {
        TrayNotifyLevel::Warning
    };
    let title = if is_up {
        s.notify_title_up_many
    } else {
        s.notify_title_down_many
    };
    let mut names: Vec<String> = Vec::new();
    for n in &notices {
        if let Some(name) = n.subject.as_ref().filter(|name| !names.contains(name)) {
            names.push(name.clone());
        }
    }
    // The balloon text holds 255 UTF-16 units: list what fits, then "…".
    let mut body = String::new();
    for (i, name) in names.iter().enumerate() {
        let sep = if i == 0 { "" } else { ", " };
        if body.encode_utf16().count() + sep.len() + name.encode_utf16().count() > 250 {
            body.push('…');
            break;
        }
        body.push_str(sep);
        body.push_str(name);
    }
    Some(TrayNotification {
        title: title.replace("{}", &names.len().to_string()),
        body,
        level,
        subject: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{AppConfig, CheckConfig, SectionConfig};

    fn make_check(name: &str, kind: &str, optional: bool) -> CheckConfig {
        CheckConfig {
            name: name.into(),
            host: "127.0.0.1".into(),
            kind: kind.into(),
            timeout_ms: 1000,
            optional,
            ..Default::default()
        }
    }

    fn make_section(name: &str, checks: Vec<CheckConfig>) -> SectionConfig {
        SectionConfig {
            name: name.into(),
            checks,
            collapsed: false,
        }
    }

    fn make_res(ok: bool) -> CheckResult {
        CheckResult {
            ok,
            latency_ms: if ok { Some(2) } else { None },
            cert_days_left: None,
            detail: None,
            packets: None,
            error: if ok { None } else { Some("Timeout".into()) },
            timestamp: Local::now(),
        }
    }

    #[test]
    fn optional_check_offline_keeps_overall_ok() {
        let cfg = AppConfig {
            sections: vec![make_section(
                "LAN",
                vec![
                    make_check("Router", "ping", false),
                    make_check("Canon MFD", "ping_optional", false),
                ],
            )],
            ..Default::default()
        };
        let mut st = AppState::from_config(&cfg);
        st.apply_result(0, 0, make_res(true));
        st.apply_result(0, 1, make_res(false));

        let summary = st.status_summary();
        assert_eq!(summary.overall, OverallStatus::Ok);
        assert_eq!(summary.online_count, 1);
        assert_eq!(summary.total_count, 2);
        assert_eq!(summary.optional_down_count, 1);
        assert!(summary.down_critical_names.is_empty());
        assert_eq!(st.error_count(), 0);
    }

    #[test]
    fn snoozed_check_is_ignored_until_resumed() {
        let cfg = AppConfig {
            sections: vec![make_section(
                "LAN",
                vec![
                    make_check("Router", "ping", false),
                    make_check("Desktop", "ping", false),
                ],
            )],
            ..Default::default()
        };
        let mut st = AppState::from_config(&cfg);
        st.apply_result(0, 0, make_res(true));
        st.apply_result(0, 1, make_res(false));
        assert_eq!(st.overall_status(), OverallStatus::Error);

        // Snoozed: neither down nor counted, and late results are dropped
        st.snooze_check(0, 1, 60);
        assert!(st.sections[0].checks[1].config.is_snoozed());
        assert!(st.config.sections[0].checks[1].snoozed_until.is_some());
        st.apply_result(0, 1, make_res(false));
        assert!(st.sections[0].checks[1].result.is_none());
        let summary = st.status_summary();
        assert_eq!(summary.overall, OverallStatus::Ok);
        assert_eq!((summary.online_count, summary.total_count), (1, 1));

        st.snooze_check(0, 1, u64::MAX);
        assert_eq!(
            st.config.sections[0].checks[1].snoozed_until,
            Some(crate::config::SNOOZE_FOREVER)
        );

        // Resumed: pending until the next result, then counted again
        st.snooze_check(0, 1, 0);
        assert!(!st.sections[0].checks[1].config.is_snoozed());
        assert_eq!(st.overall_status(), OverallStatus::Pending);
        st.apply_result(0, 1, make_res(false));
        assert_eq!(st.overall_status(), OverallStatus::Error);
    }

    #[test]
    fn expired_snooze_no_longer_applies() {
        let mut chk = make_check("Desktop", "ping", false);
        chk.snoozed_until = Some(Local::now().timestamp() - 1);
        assert!(!chk.is_snoozed());
        let toml_src = toml::to_string(&chk).unwrap();
        assert!(toml_src.contains("snoozed_until"));
        chk.snoozed_until = None;
        assert!(!toml::to_string(&chk).unwrap().contains("snoozed_until"));
    }

    #[test]
    fn critical_check_offline_triggers_error() {
        let cfg = AppConfig {
            sections: vec![make_section(
                "Internet",
                vec![
                    make_check("DNS", "ping", false),
                    make_check("Canon MFD", "ping", true),
                ],
            )],
            ..Default::default()
        };
        let mut st = AppState::from_config(&cfg);
        st.apply_result(0, 0, make_res(false));
        st.apply_result(0, 1, make_res(false));

        let summary = st.status_summary();
        assert_eq!(summary.overall, OverallStatus::Error);
        assert_eq!(summary.down_critical_names, vec!["DNS".to_string()]);
        assert_eq!(summary.optional_down_count, 1);
        assert_eq!(st.error_count(), 1);
    }

    #[test]
    fn optional_port_defaults_and_toml_roundtrip() {
        let toml_src = r#"
[[sections]]
name = "Test"

[[sections.checks]]
name = "Router"
host = "192.168.1.1"
type = "ping"

[[sections.checks]]
name = "Legacy Zero Port"
host = "ya.ru"
type = "https"
port = 0

[[sections.checks]]
name = "Custom HTTP"
host = "192.168.1.10"
type = "http"
port = 8080
"#;
        let parsed: AppConfig = toml::from_str(toml_src).unwrap();
        let checks = &parsed.sections[0].checks;
        assert_eq!(checks[0].port, None);
        assert_eq!(checks[0].effective_port(), 0);
        assert_eq!(checks[1].port, None);
        assert_eq!(checks[1].effective_port(), 443);
        assert_eq!(checks[2].port, Some(8080));
        assert_eq!(checks[2].effective_port(), 8080);

        let serialized = toml::to_string_pretty(&parsed).unwrap();
        assert!(!serialized.contains("port = 0"));
        assert!(serialized.contains("port = 8080"));
    }

    #[test]
    fn move_checks_and_swap_sections_keep_config_and_state_in_sync() {
        let cfg = AppConfig {
            sections: vec![
                make_section(
                    "G1",
                    vec![
                        make_check("A", "ping", false),
                        make_check("B", "ping", false),
                    ],
                ),
                make_section("G2", vec![make_check("C", "ping", false)]),
            ],
            ..Default::default()
        };
        let mut st = AppState::from_config(&cfg);
        // Перемещение внутри группы
        assert_eq!(st.move_check((0, 0), (0, 1)), (0, 1));
        assert_eq!(st.sections[0].checks[0].config.name, "B");
        assert_eq!(st.config.sections[0].checks[1].name, "A");

        // Перемещение в другую группу
        assert_eq!(st.move_check((0, 1), (1, 0)), (1, 0));
        assert_eq!(st.sections[0].checks.len(), 1);
        assert_eq!(st.sections[1].checks[0].config.name, "A");
        assert_eq!(st.config.sections[1].checks[0].name, "A");

        // Перестановка групп
        st.swap_sections(0, 1);
        assert_eq!(st.sections[0].name, "G2");
        assert_eq!(st.config.sections[0].name, "G2");
        assert_eq!(st.sections[1].name, "G1");
    }

    #[test]
    fn custom_host_interval_and_theme_toml() {
        let toml_src = r#"
interval_sec = 10
theme = "light"

[[sections]]
name = "Test"

[[sections.checks]]
name = "Slow"
host = "1.1.1.1"
type = "dns"
interval_sec = 45

[[sections.checks]]
name = "Default"
host = "8.8.8.8"
type = "ping"
"#;
        let parsed: AppConfig = toml::from_str(toml_src).unwrap();
        assert_eq!(parsed.theme, crate::i18n::ThemeMode::Light);
        let c0 = &parsed.sections[0].checks[0];
        let c1 = &parsed.sections[0].checks[1];
        assert_eq!(c0.interval_sec, Some(45));
        assert_eq!(c0.effective_interval_sec(parsed.interval_sec), 45);
        assert_eq!(c1.interval_sec, None);
        assert_eq!(c1.effective_interval_sec(parsed.interval_sec), 10);
    }

    #[test]
    fn notifications_fire_only_on_transitions_when_enabled() {
        let mut silent = make_check("Silent", "ping", false);
        silent.notify = false;
        let mut loud = make_check("Router", "ping", false);
        loud.notify = true;

        let cfg = AppConfig {
            language: crate::i18n::Language::En,
            sections: vec![make_section("LAN", vec![silent, loud])],
            ..Default::default()
        };
        let mut st = AppState::from_config(&cfg);

        // Silent host stays quiet even on offline/recovery
        st.apply_result(0, 0, make_res(false));
        st.apply_result(0, 0, make_res(true));
        assert!(st.pending_notifications.is_empty());

        // Loud host: Unknown -> Online is silent
        st.apply_result(0, 1, make_res(true));
        assert!(st.pending_notifications.is_empty());

        // Online -> Offline emits Error
        st.apply_result(0, 1, make_res(false));
        assert_eq!(st.pending_notifications.len(), 1);
        let n1 = st.pending_notifications.pop_front().unwrap();
        assert_eq!(n1.level, TrayNotifyLevel::Error);

        // Repeated Offline does not duplicate
        st.apply_result(0, 1, make_res(false));
        assert!(st.pending_notifications.is_empty());

        // Offline -> Online emits Info
        st.apply_result(0, 1, make_res(true));
        assert_eq!(st.pending_notifications.len(), 1);
        let n2 = st.pending_notifications.pop_front().unwrap();
        assert_eq!(n2.level, TrayNotifyLevel::Info);
    }

    fn dependency_state() -> AppState {
        let mut router = make_check("Router", "ping", false);
        router.notify = true;
        let mut nas = make_check("NAS", "ping", false);
        nas.notify = true;
        nas.depends_on = Some("Router".into());
        let mut backup = make_check("Backup", "ping", false);
        backup.notify = true;
        backup.depends_on = Some("NAS".into());
        let cfg = AppConfig {
            language: crate::i18n::Language::En,
            sections: vec![make_section("LAN", vec![router, nas, backup])],
            ..Default::default()
        };
        let mut st = AppState::from_config(&cfg);
        // Last round's results, one interval ago
        for ci in 0..3 {
            let mut res = make_res(true);
            res.timestamp = Local::now() - chrono::Duration::seconds(60);
            st.apply_result(0, ci, res);
        }
        st
    }

    #[test]
    fn dependents_of_a_down_parent_stay_quiet_either_order() {
        let mut st = dependency_state();

        // A child's failure arrives before its parent's: it is held, then dropped
        st.apply_result(0, 2, make_res(false));
        assert!(st.pending_notifications.is_empty());
        assert_eq!(st.staged_down_notices.len(), 1);
        st.apply_result(0, 0, make_res(false));
        st.apply_result(0, 1, make_res(false));
        assert!(st.staged_down_notices.is_empty());

        let notices: Vec<_> = st.pending_notifications.drain(..).collect();
        assert_eq!(notices.len(), 1, "{notices:?}");
        assert!(notices[0].body.starts_with("Router"));
        assert!(notices[0].body.contains("Dependent hosts: 2"));

        // Blocked hosts point at the root cause and do not count as down
        assert_eq!(
            st.sections[0].checks[2].blocked_by.as_deref(),
            Some("Router")
        );
        assert!(st.sections[0].checks[1].is_blocked());
        let summary = st.status_summary();
        assert_eq!(summary.down_critical_names, vec!["Router".to_string()]);

        // Parent back, NAS still down on its own: now it is reported
        st.apply_result(0, 0, make_res(true));
        st.pending_notifications.clear();
        st.apply_result(0, 1, make_res(false));
        let notices: Vec<_> = st.pending_notifications.drain(..).collect();
        assert_eq!(notices.len(), 1, "{notices:?}");
        assert!(notices[0].body.starts_with("NAS"));
        st.apply_result(0, 1, make_res(true));
        st.pending_notifications.clear();
        st.apply_result(0, 0, make_res(false));
        st.pending_notifications.clear();

        // Recovery: only the parent reports back
        for ci in 0..3 {
            st.apply_result(0, ci, make_res(true));
        }
        let notices: Vec<_> = st.pending_notifications.drain(..).collect();
        assert_eq!(notices.len(), 1, "{notices:?}");
        assert!(notices[0].body.starts_with("Router"));
        assert!(st.sections[0].checks.iter().all(|c| c.blocked_by.is_none()));
    }

    #[test]
    fn dependent_failure_is_reported_once_the_parent_is_known_up() {
        let mut st = dependency_state();

        // Parent answered in the same round: the child is down on its own
        st.apply_result(0, 0, make_res(true));
        st.apply_result(0, 1, make_res(false));
        assert_eq!(st.pending_notifications.len(), 1);
        assert!(st.pending_notifications[0].body.starts_with("NAS"));
        st.pending_notifications.clear();
        st.apply_result(0, 1, make_res(true));
        st.pending_notifications.clear();

        // Parent last seen long ago: held until it reports or the wait runs out
        let mut stale = make_res(true);
        stale.timestamp = Local::now() - chrono::Duration::seconds(120);
        st.sections[0].checks[0].result = Some(stale);
        st.apply_result(0, 1, make_res(false));
        assert!(st.pending_notifications.is_empty());
        st.staged_down_notices[0].deadline = std::time::Instant::now();
        st.flush_staged_notices();
        assert_eq!(st.pending_notifications.len(), 1);
        assert!(st.staged_down_notices.is_empty());
    }

    #[test]
    fn dependency_cycles_and_unknown_parents_are_harmless() {
        let mut a = make_check("A", "ping", false);
        a.depends_on = Some("B".into());
        a.notify = true;
        let mut b = make_check("B", "ping", false);
        b.depends_on = Some("A".into());
        let mut c = make_check("C", "ping", false);
        c.depends_on = Some("Missing".into());
        c.notify = true;
        let cfg = AppConfig {
            language: crate::i18n::Language::En,
            sections: vec![make_section("X", vec![a, b, c])],
            ..Default::default()
        };
        let mut st = AppState::from_config(&cfg);
        st.apply_result(0, 0, make_res(true));
        st.apply_result(0, 2, make_res(true));
        st.apply_result(0, 2, make_res(false));
        assert_eq!(st.pending_notifications.len(), 1);
        st.apply_result(0, 1, make_res(false));
        assert_eq!(st.sections[0].checks[0].blocked_by.as_deref(), Some("B"));
        assert_eq!(st.sections[0].checks[1].blocked_by, None);
    }

    #[test]
    fn host_notices_are_gathered_into_one_balloon() {
        let mut checks = Vec::new();
        for name in ["NAS", "Proxmox", "Pi-hole"] {
            let mut c = make_check(name, "ping", false);
            c.notify = true;
            checks.push(c);
        }
        let cfg = AppConfig {
            language: crate::i18n::Language::En,
            sections: vec![make_section("LAN", checks)],
            ..Default::default()
        };
        let mut st = AppState::from_config(&cfg);
        for ci in 0..3 {
            st.apply_result(0, ci, make_res(true));
        }
        for ci in 0..3 {
            st.apply_result(0, ci, make_res(false));
        }
        st.pending_notifications.push_back(TrayNotification {
            title: "Update".into(),
            body: String::new(),
            level: TrayNotifyLevel::Info,
            subject: None,
        });
        assert_eq!(st.pending_notifications.len(), 4);

        let t0 = std::time::Instant::now();
        assert!(st.take_notification_at(t0).is_none(), "host notices wait");
        assert!(st
            .take_notification_at(t0 + std::time::Duration::from_secs(1))
            .is_none());
        let merged = st.take_notification_at(t0 + NOTIFY_GATHER).unwrap();
        assert_eq!(merged.title, "Netmon Widget — 3 hosts down");
        assert_eq!(merged.body, "NAS, Proxmox, Pi-hole");
        assert_eq!(merged.level, TrayNotifyLevel::Error);
        // Anything else that was queued follows without another delay
        let next = st.take_notification_at(t0 + NOTIFY_GATHER).unwrap();
        assert_eq!(next.title, "Update");
        assert!(st.take_notification_at(t0 + NOTIFY_GATHER).is_none());

        // A lone host notice keeps its own wording
        st.apply_result(0, 1, make_res(true));
        let t1 = std::time::Instant::now();
        assert!(st.take_notification_at(t1).is_none());
        let single = st.take_notification_at(t1 + NOTIFY_GATHER).unwrap();
        assert!(single.body.starts_with("Proxmox"), "{}", single.body);
        assert!(st.pending_notifications.is_empty());
    }

    #[test]
    fn losing_the_local_link_gives_one_notice_instead_of_many() {
        let mut checks = Vec::new();
        for name in ["NAS", "Proxmox"] {
            let mut c = make_check(name, "ping", false);
            c.notify = true;
            checks.push(c);
        }
        let cfg = AppConfig {
            language: crate::i18n::Language::En,
            sections: vec![make_section("LAN", checks)],
            ..Default::default()
        };
        let mut st = AppState::from_config(&cfg);
        // No link seen yet: a missing one at start is not news
        st.set_local_network(false);
        assert!(!st.local_net_down);
        st.set_local_network(true);
        st.apply_result(0, 0, make_res(true));
        st.apply_result(0, 1, make_res(true));

        // NAS fails a moment before the watcher notices the link is gone
        st.apply_result(0, 0, make_res(false));
        assert_eq!(st.pending_notifications.len(), 1);
        st.set_local_network(false);
        assert!(st.local_net_down && st.status_summary().offline);
        let notices: Vec<_> = st.pending_notifications.drain(..).collect();
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].title, "Netmon Widget — No network");

        // While offline, failures change nothing
        st.apply_result(0, 1, make_res(false));
        assert!(st.sections[0].checks[1].result.as_ref().unwrap().ok);
        assert!(st.pending_notifications.is_empty());

        // Back: one notice, a grace period, and no "NAS back online"
        st.set_local_network(true);
        let notices: Vec<_> = st.pending_notifications.drain(..).collect();
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].title, "Netmon Widget — Network is back");
        st.apply_result(0, 1, make_res(false));
        assert!(st.sections[0].checks[1].result.as_ref().unwrap().ok);
        st.apply_result(0, 0, make_res(true));
        assert!(st.pending_notifications.is_empty());
    }

    #[test]
    fn status_since_starts_at_the_first_failure_of_an_outage() {
        let mut nas = make_check("NAS", "ping", false);
        nas.fail_threshold = Some(2);
        let cfg = AppConfig {
            sections: vec![make_section("LAN", vec![nas])],
            ..Default::default()
        };
        let mut st = AppState::from_config(&cfg);
        st.apply_result(0, 0, make_res(true));
        assert!(st.sections[0].checks[0].status_since.is_none());

        let first = make_res(false);
        let first_at = first.timestamp;
        st.apply_result(0, 0, first);
        assert!(
            st.sections[0].checks[0].status_since.is_none(),
            "below threshold"
        );
        st.apply_result(0, 0, make_res(false));
        assert_eq!(st.sections[0].checks[0].status_since, Some(first_at));

        let back = make_res(true);
        let back_at = back.timestamp;
        st.apply_result(0, 0, back);
        assert_eq!(st.sections[0].checks[0].status_since, Some(back_at));
    }

    #[test]
    fn transitions_are_written_to_the_event_log() {
        let mut nas = make_check("NAS", "ping", false);
        nas.host = "192.168.4.10".into();
        let cfg = AppConfig {
            sections: vec![make_section("LAN", vec![nas])],
            ..Default::default()
        };
        let mut st = AppState::from_config(&cfg);
        assert!(st.event_log.is_none(), "tests never write the real log");
        let path =
            std::env::temp_dir().join(format!("netmon_events_test_{}.log", std::process::id()));
        let _ = std::fs::remove_file(&path);
        st.event_log = Some(path.clone());

        st.apply_result(0, 0, make_res(true)); // up at start: not logged
        st.apply_result(0, 0, make_res(false));
        st.apply_result(0, 0, make_res(false)); // still down: not logged again
        let mut back = make_res(true);
        back.timestamp = Local::now() + chrono::Duration::seconds(125);
        st.apply_result(0, 0, back);

        let log = std::fs::read_to_string(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        let lines: Vec<&str> = log.lines().map(|l| &l[21..]).collect();
        assert_eq!(
            lines,
            vec![
                "DOWN   NAS (192.168.4.10, ping) — Timeout",
                "UP     NAS (192.168.4.10, ping) — 2 ms, down 2 min",
            ]
        );
    }

    #[test]
    fn fade_waits_for_alarms_and_pointer() {
        let cfg = AppConfig {
            sections: vec![make_section(
                "All",
                vec![
                    make_check("Router", "ping", false),
                    make_check("Printer", "ping", true),
                ],
            )],
            ..Default::default()
        };
        let mut st = AppState::from_config(&cfg);
        let t0 = st.awake_until;
        let sec = std::time::Duration::from_secs;

        assert!(st.needs_attention(), "not checked yet");
        st.apply_result(0, 0, make_res(true));
        st.apply_result(0, 1, make_res(false));
        assert!(!st.needs_attention(), "an optional host is not an alarm");
        assert!(st.awake_for(t0, false).is_zero());

        st.apply_result(0, 0, make_res(false));
        assert_eq!(st.awake_for(t0, false), FADE_HOLD_ALARM);

        st.apply_result(0, 0, make_res(true));
        assert_eq!(st.awake_for(t0 + sec(10), false), FADE_HOLD_ALARM - sec(10));
        assert!(st.awake_for(t0 + sec(31), false).is_zero());
        assert_eq!(st.awake_for(t0 + sec(40), true), FADE_HOLD_POINTER);
    }

    #[test]
    fn auto_warn_flags_answers_far_above_the_hosts_median() {
        let mut lan = make_check("Switch", "ping", false);
        lan.host = "192.168.4.2".into();
        let mut wan = make_check("VPS", "ping", false);
        wan.host = "203.0.113.5".into();
        let mut fixed = make_check("NAS", "ping", false);
        fixed.warn_ms = Some(0);
        let cfg = AppConfig {
            auto_warn: true,
            sections: vec![make_section("All", vec![lan, wan, fixed])],
            ..Default::default()
        };
        let mut st = AppState::from_config(&cfg);
        let answer = |ms: u64| CheckResult {
            latency_ms: Some(ms),
            ..make_res(true)
        };
        for _ in 0..AUTO_WARN_MIN_SAMPLES - 2 {
            st.apply_result(0, 0, answer(1));
            st.apply_result(0, 1, answer(40));
            st.apply_result(0, 2, answer(1));
        }
        st.apply_result(0, 0, answer(15));
        st.apply_result(0, 1, answer(40));
        assert!(
            st.sections[0].checks[0].auto_warn_ms.is_none(),
            "too few answers yet"
        );

        st.apply_result(0, 0, answer(1));
        st.apply_result(0, 1, answer(40));
        st.apply_result(0, 2, answer(1));
        // 1 ms median: +20 ms beats 3×
        assert_eq!(st.sections[0].checks[0].effective_warn_ms(), Some(21));
        // 40 ms median: 3× beats +20 ms
        assert_eq!(st.sections[0].checks[1].effective_warn_ms(), Some(120));
        // warn_ms = 0 opts out
        assert_eq!(st.sections[0].checks[2].effective_warn_ms(), None);

        st.apply_result(0, 0, answer(15));
        assert!(!st.sections[0].checks[0].is_high_latency());
        st.apply_result(0, 1, answer(130));
        assert!(st.sections[0].checks[1].is_high_latency());
        assert!(st.sections[0].checks[1].warn_is_auto());

        let mut off = st.config.clone();
        off.auto_warn = false;
        st.apply_new_config(off);
        assert!(!st.sections[0].checks[1].is_high_latency());
    }

    #[test]
    fn failures_around_sleep_neither_flip_status_nor_notify() {
        let mut chk = make_check("Router", "ping", false);
        chk.notify = true;
        let cfg = AppConfig {
            language: crate::i18n::Language::En,
            sections: vec![make_section("LAN", vec![chk])],
            ..Default::default()
        };
        let mut st = AppState::from_config(&cfg);
        st.apply_result(0, 0, make_res(true));

        // Results while suspending are dropped, whatever they are
        st.on_system_suspend();
        st.apply_result(0, 0, make_res(false));
        st.apply_result(0, 0, make_res(false));
        assert!(st.sections[0].checks[0].result.as_ref().unwrap().ok);
        assert_eq!(st.sections[0].checks[0].consecutive_failures, 0);

        // During the resume grace failures are ignored, successes still count
        st.on_system_resume();
        st.apply_result(0, 0, make_res(false));
        st.apply_result(0, 0, make_res(true));
        assert!(st.sections[0].checks[0].result.as_ref().unwrap().ok);
        assert!(st.pending_notifications.is_empty());

        // Once the grace is over, a failure is a failure again
        st.resume_grace_until = Some(std::time::Instant::now());
        st.apply_result(0, 0, make_res(false));
        assert!(!st.sections[0].checks[0].result.as_ref().unwrap().ok);
        assert_eq!(st.pending_notifications.len(), 1);
        assert!(st.resume_grace_until.is_none());
    }

    #[test]
    fn reload_ignores_corrupted_toml_and_preserves_state() {
        let mut path = std::env::temp_dir();
        let unique = format!(
            "netmon_widget_reload_test_{}_{}.toml",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        path.push(unique);

        let initial_cfg = AppConfig {
            interval_sec: 15,
            sections: vec![make_section("Core", vec![make_check("GW", "ping", false)])],
            ..Default::default()
        };
        std::fs::write(&path, toml::to_string_pretty(&initial_cfg).unwrap()).unwrap();

        let mut st = AppState::from_config(&initial_cfg);
        st.config_modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        assert!(!st.reload_from_path_if_modified(&path));
        assert!(st.config_modified.is_some());

        // Overwrite with invalid TOML and advance mtime so hot-reload triggers.
        std::fs::write(&path, "interval_sec = [broken toml").unwrap();
        if let Ok(file) = std::fs::OpenOptions::new().write(true).open(&path) {
            let _ =
                file.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(5));
        }

        let reloaded = st.reload_from_path_if_modified(&path);
        let _ = std::fs::remove_file(&path);
        let mut bak = path.clone();
        bak.set_extension("toml.bak");
        let _ = std::fs::remove_file(&bak);

        assert!(!reloaded);
        assert_eq!(st.config.interval_sec, 15);
        assert_eq!(st.sections.len(), 1);
        assert_eq!(st.sections[0].name, "Core");
        assert_eq!(st.sections[0].checks.len(), 1);
        assert_eq!(st.sections[0].checks[0].config.name, "GW");
    }

    #[test]
    fn fail_threshold_suppresses_transient_drops_until_reached() {
        let mut chk = make_check("Flaky", "ping", false);
        chk.fail_threshold = Some(2);
        chk.notify = true;

        let cfg = AppConfig {
            language: crate::i18n::Language::En,
            sections: vec![make_section("WAN", vec![chk])],
            ..Default::default()
        };
        let mut st = AppState::from_config(&cfg);

        // Goes online first
        st.apply_result(0, 0, make_res(true));
        assert!(st.sections[0].checks[0].result.as_ref().unwrap().ok);

        // 1st failure stays online and does not notify
        st.apply_result(0, 0, make_res(false));
        assert!(st.sections[0].checks[0].result.as_ref().unwrap().ok);
        assert_eq!(st.sections[0].checks[0].consecutive_failures, 1);
        assert!(st.pending_notifications.is_empty());

        // 2nd consecutive failure transitions to offline and notifies
        st.apply_result(0, 0, make_res(false));
        assert!(!st.sections[0].checks[0].result.as_ref().unwrap().ok);
        assert_eq!(st.sections[0].checks[0].consecutive_failures, 2);
        assert_eq!(st.pending_notifications.len(), 1);

        // Success resets consecutive_failures
        st.apply_result(0, 0, make_res(true));
        assert_eq!(st.sections[0].checks[0].consecutive_failures, 0);
        assert!(st.sections[0].checks[0].result.as_ref().unwrap().ok);
    }

    #[test]
    fn warn_ms_and_csv_export_import_roundtrip() {
        let mut chk = make_check("SlowHost", "ping", false);
        chk.warn_ms = Some(100);
        let cfg = AppConfig {
            sections: vec![make_section("LAN", vec![chk])],
            ..Default::default()
        };
        let mut st = AppState::from_config(&cfg);
        st.apply_result(
            0,
            0,
            CheckResult {
                ok: true,
                latency_ms: Some(150),
                cert_days_left: None,
                detail: None,
                packets: None,
                error: None,
                timestamp: Local::now(),
            },
        );
        assert!(st.sections[0].checks[0].is_high_latency());

        let mut csv_path = std::env::temp_dir();
        csv_path.push(format!("netmon_csv_roundtrip_{}.csv", std::process::id()));
        crate::config::export_network_csv(&csv_path, &cfg.sections).unwrap();
        let imported = crate::config::import_network_csv(&csv_path).unwrap();
        let _ = std::fs::remove_file(&csv_path);

        assert_eq!(imported.len(), 1);
        assert_eq!(imported[0].name, "LAN");
        assert_eq!(imported[0].checks.len(), 1);
        assert_eq!(imported[0].checks[0].name, "SlowHost");
        assert_eq!(imported[0].checks[0].host, "127.0.0.1");
    }
}
