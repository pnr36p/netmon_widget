use crate::config::{CheckConfig, SectionConfig};
use crate::i18n::{tr, Language};
use crate::state::{AppState, CheckState, EditHostState, SectionState};
use eframe::egui::{self, Color32, ViewportCommand, ViewportId};

fn kind_label(kind: &str, lang: Language) -> &'static str {
    match (kind, lang) {
        ("ping", _) => "ping (ICMP)",
        ("tcp", Language::Ru) => "tcp (TCP-порт)",
        ("tcp", Language::En) => "tcp (TCP port)",
        ("tcp", Language::Hr) => "tcp (TCP port)",
        ("udp", Language::Ru) => "udp (UDP-отклик)",
        ("udp", Language::En) => "udp (UDP reply)",
        ("udp", Language::Hr) => "udp (UDP odgovor)",
        ("https", _) => "https (HTTPS GET)",
        ("http", _) => "http (HTTP GET)",
        ("dns", Language::Ru) => "dns (DNS-запрос)",
        ("dns", Language::En) => "dns (DNS query)",
        ("dns", Language::Hr) => "dns (DNS upit)",
        ("minecraft", Language::Ru) => "minecraft (статус Java-сервера)",
        ("minecraft", Language::En) => "minecraft (Java server status)",
        ("minecraft", Language::Hr) => "minecraft (status Java poslužitelja)",
        ("bedrock", Language::Ru) => "bedrock (статус Bedrock-сервера)",
        ("bedrock", Language::En) => "bedrock (Bedrock server status)",
        ("bedrock", Language::Hr) => "bedrock (status Bedrock poslužitelja)",
        _ => "ping (ICMP)",
    }
}

fn track_edit_window_pos(ctx: &egui::Context, state: &mut AppState, first_frame: bool) {
    if !first_frame {
        if let Some(outer) = ctx.input(|i| i.viewport().outer_rect) {
            if outer.width() > 50.0 && outer.min.x.is_finite() && outer.min.y.is_finite() {
                state.config.edit_window_pos = Some([outer.min.x, outer.min.y]);
            }
        }
    }
}

pub fn draw(ctx: &egui::Context, state: &mut AppState) {
    let Some(mut edit) = state.editing_check.take() else {
        return;
    };

    let lang = state.config.language;
    let s = tr(lang);
    let title = if edit.is_new {
        s.new_host_title
    } else {
        s.edit_host_title
    };

    let mut builder = egui::ViewportBuilder::default()
        .with_title(title)
        // Croatian and Russian labels are longer; keep the 215 px fields off the right edge.
        .with_inner_size([
            match lang {
                Language::En => 385.0,
                Language::Ru => 400.0,
                Language::Hr => 430.0,
            },
            585.0,
        ])
        .with_min_inner_size([350.0, 460.0])
        .with_resizable(true)
        .with_always_on_top();

    let applied_initial = state.edit_open_pos.take();
    if let Some(pos) = applied_initial {
        builder = builder.with_position(pos);
    }

    let mut keep_open = true;
    let section_names: Vec<String> = state
        .config
        .sections
        .iter()
        .map(|sec| sec.name.clone())
        .collect();
    // Candidates for "depends on": every other host, by name.
    let mut parent_names: Vec<String> = Vec::new();
    for (si, sec) in state.config.sections.iter().enumerate() {
        for (ci, chk) in sec.checks.iter().enumerate() {
            let is_self = !edit.is_new && (si, ci) == (edit.section_idx, edit.check_idx);
            if !is_self && !parent_names.contains(&chk.name) {
                parent_names.push(chk.name.clone());
            }
        }
    }
    let theme = state.config.theme.resolve();
    let visuals = theme.egui_visuals();

    ctx.show_viewport_immediate(
        ViewportId::from_hash_of("edit_host_dialog"),
        builder,
        |ctx, _class| {
            crate::theme::sync_title_bar(ctx, &theme);
            ctx.set_visuals(visuals.clone());
            track_edit_window_pos(ctx, state, applied_initial.is_some());

            if ctx.input(|i| i.viewport().close_requested()) {
                keep_open = false;
            }
            let enter_pressed = ctx.input(|i| i.key_pressed(egui::Key::Enter));
            let esc_pressed = ctx.input(|i| i.key_pressed(egui::Key::Escape));
            if esc_pressed {
                keep_open = false;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }

            egui::CentralPanel::default().show(ctx, |ui| {
                ui.spacing_mut().item_spacing = egui::Vec2::new(8.0, 7.0);
                ui.heading(s.host_params_heading);
                ui.add_space(2.0);

                let scroll_h = (ui.available_height() - 42.0).max(200.0);
                egui::ScrollArea::vertical()
                    .max_height(scroll_h)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        egui::Grid::new("edit_host_grid")
                            .num_columns(2)
                            .spacing([10.0, 8.0])
                            .show(ui, |ui| {
                                ui.label(s.field_section);
                                if !section_names.is_empty() {
                                    if edit.target_section_idx >= section_names.len() {
                                        edit.target_section_idx = section_names.len() - 1;
                                    }
                                    egui::ComboBox::from_id_salt("edit_host_section")
                                        .width(215.0)
                                        .selected_text(&section_names[edit.target_section_idx])
                                        .show_ui(ui, |ui| {
                                            for (idx, sec_name) in section_names.iter().enumerate()
                                            {
                                                ui.selectable_value(
                                                    &mut edit.target_section_idx,
                                                    idx,
                                                    sec_name,
                                                );
                                            }
                                        });
                                } else {
                                    ui.label("—");
                                }
                                ui.end_row();

                                ui.label(s.field_name);
                                ui.add(
                                    egui::TextEdit::singleline(&mut edit.name).desired_width(215.0),
                                );
                                ui.end_row();

                                ui.label(s.field_host);
                                let host_resp = ui.add(
                                    egui::TextEdit::singleline(&mut edit.host).desired_width(215.0),
                                );
                                if host_resp.changed() {
                                    detect_kind_from_host(&mut edit);
                                }
                                // Split only once the user is done typing, so the text is not
                                // rewritten under the cursor.
                                if !host_resp.has_focus() {
                                    split_host_port(&mut edit);
                                }
                                ui.end_row();

                                ui.label(s.field_kind);
                                egui::ComboBox::from_id_salt("edit_host_kind")
                                    .width(215.0)
                                    .selected_text(kind_label(&edit.base_kind, lang))
                                    .show_ui(ui, |ui| {
                                        for k in [
                                            "ping",
                                            "tcp",
                                            "udp",
                                            "https",
                                            "http",
                                            "dns",
                                            "minecraft",
                                            "bedrock",
                                        ] {
                                            ui.selectable_value(
                                                &mut edit.base_kind,
                                                k.to_string(),
                                                kind_label(k, lang),
                                            );
                                        }
                                    });
                                ui.end_row();

                                ui.label(s.field_port);
                                let port_from_url = port_comes_from_url(&edit);
                                ui.vertical(|ui| {
                                    if port_from_url {
                                        // Read-only view of the port the URL resolves to.
                                        let mut shown = url_port(&edit.host)
                                            .map(|p| p.to_string())
                                            .unwrap_or_default();
                                        ui.add_enabled(
                                            false,
                                            egui::TextEdit::singleline(&mut shown)
                                                .desired_width(120.0),
                                        );
                                    } else {
                                        ui.add(
                                            egui::TextEdit::singleline(&mut edit.port_str)
                                                .desired_width(120.0)
                                                .hint_text(s.hint_port_auto),
                                        );
                                    }
                                    ui.small(if port_from_url {
                                        s.hint_port_from_url
                                    } else {
                                        edit.default_port_hint(lang)
                                    });
                                });
                                ui.end_row();

                                ui.label(s.field_timeout);
                                ui.add(
                                    egui::TextEdit::singleline(&mut edit.timeout_str)
                                        .desired_width(120.0)
                                        .hint_text("2000"),
                                );
                                ui.end_row();

                                ui.label(s.field_host_interval);
                                ui.add(
                                    egui::TextEdit::singleline(&mut edit.interval_str)
                                        .desired_width(120.0)
                                        .hint_text(s.hint_interval_global),
                                );
                                ui.end_row();

                                ui.label(s.field_fail_threshold);
                                ui.add(
                                    egui::TextEdit::singleline(&mut edit.fail_threshold_str)
                                        .desired_width(120.0)
                                        .hint_text(s.hint_default_1),
                                );
                                ui.end_row();

                                ui.label(s.field_depends_on);
                                egui::ComboBox::from_id_salt("edit_host_depends_on")
                                    .width(215.0)
                                    .selected_text(if edit.depends_on.is_empty() {
                                        "—"
                                    } else {
                                        edit.depends_on.as_str()
                                    })
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(
                                            &mut edit.depends_on,
                                            String::new(),
                                            "—",
                                        );
                                        for name in &parent_names {
                                            ui.selectable_value(
                                                &mut edit.depends_on,
                                                name.clone(),
                                                name,
                                            );
                                        }
                                    });
                                ui.end_row();

                                ui.label(s.field_warn_ms);
                                ui.add(
                                    egui::TextEdit::singleline(&mut edit.warn_ms_str)
                                        .desired_width(120.0)
                                        .hint_text(s.hint_optional_ms),
                                );
                                ui.end_row();

                                if edit.base_kind == "tcp" {
                                    ui.label(s.field_expect_banner);
                                    ui.vertical(|ui| {
                                        ui.add(
                                            egui::TextEdit::singleline(&mut edit.expect_text)
                                                .desired_width(215.0)
                                                .hint_text("SSH-2.0"),
                                        );
                                        ui.small(s.note_expect_banner);
                                    });
                                    ui.end_row();
                                }

                                if edit.base_kind == "ping" {
                                    ui.label(s.field_ping_count);
                                    ui.add(
                                        egui::TextEdit::singleline(&mut edit.ping_count_str)
                                            .desired_width(120.0)
                                            .hint_text(s.hint_default_1),
                                    );
                                    ui.end_row();
                                }

                                if edit.base_kind == "dns" {
                                    ui.label(s.field_expect_ip);
                                    ui.add(
                                        egui::TextEdit::singleline(&mut edit.expect_ip)
                                            .desired_width(215.0)
                                            .hint_text("1.2.3.4, 2001:db8::1"),
                                    );
                                    ui.end_row();
                                }

                                if edit.base_kind == "http" || edit.base_kind == "https" {
                                    ui.label(s.field_expect_status);
                                    ui.add(
                                        egui::TextEdit::singleline(&mut edit.expect_status_str)
                                            .desired_width(120.0)
                                            .hint_text("2xx / 3xx"),
                                    );
                                    ui.end_row();

                                    ui.label(s.field_expect_text);
                                    ui.add(
                                        egui::TextEdit::singleline(&mut edit.expect_text)
                                            .desired_width(215.0)
                                            .hint_text(s.hint_optional_ms),
                                    );
                                    ui.end_row();

                                    ui.label(s.field_detail_prefix);
                                    ui.add(
                                        egui::TextEdit::singleline(&mut edit.detail_prefix)
                                            .desired_width(215.0)
                                            .hint_text("fail="),
                                    );
                                    ui.end_row();

                                    if edit.base_kind == "https"
                                        || edit.host.trim().starts_with("https://")
                                    {
                                        ui.label(s.field_cert_warn_days);
                                        ui.add(
                                            egui::TextEdit::singleline(
                                                &mut edit.cert_warn_days_str,
                                            )
                                            .desired_width(120.0)
                                            .hint_text(s.hint_optional_ms),
                                        );
                                        ui.end_row();
                                    }
                                }

                                if edit.base_kind == "udp" {
                                    ui.label(s.field_payload_hex);
                                    ui.vertical(|ui| {
                                        ui.add(
                                            egui::TextEdit::singleline(&mut edit.payload_hex)
                                                .desired_width(215.0)
                                                .hint_text(s.hint_payload_hex),
                                        );
                                        ui.small(s.note_udp_silent);
                                    });
                                    ui.end_row();
                                }
                            });

                        ui.add_space(4.0);
                        ui.checkbox(&mut edit.optional, s.check_optional);
                        ui.checkbox(&mut edit.notify, s.check_notify);

                        if let Some(err) = &edit.error_msg {
                            ui.colored_label(Color32::from_rgb(0xFF, 0x6B, 0x6B), err);
                        }
                    });

                ui.separator();

                ui.horizontal(|ui| {
                    if ui.button(s.btn_save).clicked() || (enter_pressed && !esc_pressed) {
                        // Enter may save in the same frame the host field still has focus.
                        split_host_port(&mut edit);
                        if state.config.sections.is_empty() {
                            edit.error_msg = Some(s.err_no_sections.to_string());
                        } else {
                            match build_updated_config(&edit, lang) {
                                Ok(new_chk) => {
                                    apply_edit(state, &edit, new_chk);
                                    if state.config.custom_height.is_none()
                                        && !state.minimized_to_tray
                                    {
                                        ui.ctx().send_viewport_cmd_to(
                                            egui::ViewportId::ROOT,
                                            ViewportCommand::InnerSize(
                                                crate::ui::widget::desired_widget_size(state),
                                            ),
                                        );
                                    }
                                    keep_open = false;
                                    ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                                }
                                Err(msg) => {
                                    edit.error_msg = Some(msg);
                                }
                            }
                        }
                    }

                    if !edit.is_new && ui.button(s.btn_delete).clicked() {
                        state.delete_check(edit.section_idx, edit.check_idx);
                        if state.config.custom_height.is_none() && !state.minimized_to_tray {
                            ui.ctx().send_viewport_cmd_to(
                                egui::ViewportId::ROOT,
                                ViewportCommand::InnerSize(crate::ui::widget::desired_widget_size(
                                    state,
                                )),
                            );
                        }
                        keep_open = false;
                        ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                    }

                    if ui.button(s.btn_cancel).clicked() {
                        keep_open = false;
                        ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                    }
                });
            });
        },
    );

    if keep_open {
        state.editing_check = Some(edit);
    }
}

pub fn draw_group(ctx: &egui::Context, state: &mut AppState) {
    let Some(mut grp) = state.editing_group.take() else {
        return;
    };

    let lang = state.config.language;
    let s = tr(lang);
    let title = if grp.section_idx.is_some() {
        s.rename_group_title
    } else {
        s.new_group_title
    };

    let mut builder = egui::ViewportBuilder::default()
        .with_title(title)
        .with_inner_size([340.0, 155.0])
        .with_min_inner_size([300.0, 140.0])
        .with_resizable(false)
        .with_always_on_top();

    let applied_initial = state.edit_open_pos.take();
    if let Some(pos) = applied_initial {
        builder = builder.with_position(pos);
    }

    let mut keep_open = true;
    let theme = state.config.theme.resolve();
    let visuals = theme.egui_visuals();

    ctx.show_viewport_immediate(
        ViewportId::from_hash_of("edit_group_dialog"),
        builder,
        |ctx, _class| {
            crate::theme::sync_title_bar(ctx, &theme);
            ctx.set_visuals(visuals.clone());
            track_edit_window_pos(ctx, state, applied_initial.is_some());

            if ctx.input(|i| i.viewport().close_requested()) {
                keep_open = false;
            }
            let enter_pressed = ctx.input(|i| i.key_pressed(egui::Key::Enter));
            let esc_pressed = ctx.input(|i| i.key_pressed(egui::Key::Escape));
            if esc_pressed {
                keep_open = false;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }

            egui::CentralPanel::default().show(ctx, |ui| {
                ui.spacing_mut().item_spacing = egui::Vec2::new(8.0, 8.0);
                ui.label(s.field_group_name);
                ui.add(egui::TextEdit::singleline(&mut grp.name).desired_width(310.0));

                if let Some(err) = &grp.error_msg {
                    ui.colored_label(Color32::from_rgb(0xFF, 0x6B, 0x6B), err);
                }

                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(s.btn_save).clicked() || (enter_pressed && !esc_pressed) {
                        let trimmed = grp.name.trim().to_string();
                        if trimmed.is_empty() {
                            grp.error_msg = Some(s.err_enter_group_name.to_string());
                        } else {
                            if let Some(idx) = grp.section_idx {
                                if let Some(sec_cfg) = state.config.sections.get_mut(idx) {
                                    sec_cfg.name = trimmed.clone();
                                }
                                if let Some(sec_st) = state.sections.get_mut(idx) {
                                    sec_st.name = trimmed;
                                }
                            } else {
                                state.config.sections.push(SectionConfig {
                                    name: trimmed.clone(),
                                    checks: Vec::new(),
                                    collapsed: false,
                                });
                                state.sections.push(SectionState {
                                    name: trimmed,
                                    checks: Vec::new(),
                                    collapsed: false,
                                });
                            }
                            state.sync_config_to_disk();
                            if state.config.custom_height.is_none() && !state.minimized_to_tray {
                                ui.ctx().send_viewport_cmd_to(
                                    egui::ViewportId::ROOT,
                                    ViewportCommand::InnerSize(
                                        crate::ui::widget::desired_widget_size(state),
                                    ),
                                );
                            }
                            keep_open = false;
                            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                        }
                    }

                    if ui.button(s.btn_cancel).clicked() {
                        keep_open = false;
                        ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                    }
                });
            });
        },
    );

    if keep_open {
        state.editing_group = Some(grp);
    }
}

fn is_http_kind(kind: &str) -> bool {
    kind == "http" || kind == "https"
}

/// Host and port split out of `http(s)://host[:port]/...` or `host:port`.
#[derive(Debug, PartialEq)]
struct TargetParts {
    /// `Some(true)` for `https://`, `Some(false)` for `http://`, `None` without a scheme.
    https: Option<bool>,
    /// IPv6 literals come without brackets, as the checks expect them.
    host: String,
    /// Port written explicitly; a scheme's default port is not reported.
    port: Option<u16>,
}

fn split_target(input: &str) -> Option<TargetParts> {
    let t = input.trim();
    if t.contains("://") {
        let url = reqwest::Url::parse(t).ok()?;
        let https = match url.scheme() {
            "http" => false,
            "https" => true,
            _ => return None,
        };
        let host = url
            .host_str()?
            .trim_start_matches('[')
            .trim_end_matches(']')
            .to_string();
        return Some(TargetParts {
            https: Some(https),
            host,
            port: url.port(),
        });
    }

    let (host, port) = if let Some(rest) = t.strip_prefix('[') {
        rest.split_once("]:")?
    } else {
        let (host, port) = t.split_once(':')?;
        if port.contains(':') {
            return None; // bare IPv6 literal
        }
        (host, port)
    };
    if host.is_empty() || !port.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let port = port.parse::<u16>().ok().filter(|&p| p > 0)?;
    Some(TargetParts {
        https: None,
        host: host.to_string(),
        port: Some(port),
    })
}

/// Mirrors `checks::https::build_url`, which uses a full URL as is and ignores the port field.
fn port_comes_from_url(edit: &EditHostState) -> bool {
    let host = edit.host.trim();
    is_http_kind(&edit.base_kind) && (host.starts_with("http://") || host.starts_with("https://"))
}

/// Port a full URL connects to: the explicit one, or the scheme's default.
fn url_port(host: &str) -> Option<u16> {
    reqwest::Url::parse(host.trim())
        .ok()?
        .port_or_known_default()
}

/// Picks the check type that matches the typed host: a URL means an HTTP(S) check, and
/// `host:port` over the default ping means a TCP check. An explicit TCP/UDP/DNS choice is
/// kept: `split_host_port` adapts the host to it instead.
fn detect_kind_from_host(edit: &mut EditHostState) {
    let Some(parts) = split_target(&edit.host) else {
        return;
    };
    match (parts.https, edit.base_kind.as_str()) {
        (Some(https), "ping" | "http" | "https") => {
            edit.base_kind = if https { "https" } else { "http" }.to_string();
        }
        (None, "ping") => edit.base_kind = "tcp".to_string(),
        _ => {}
    }
}

/// Moves the port out of the host field. Non-HTTP checks get a bare host; HTTP(S) checks keep
/// a full URL as typed (its path matters) and split only a scheme-less `host:port`.
fn split_host_port(edit: &mut EditHostState) {
    let Some(parts) = split_target(&edit.host) else {
        return;
    };
    if parts.https.is_some() && is_http_kind(&edit.base_kind) {
        return;
    }
    edit.host = parts.host;
    if let Some(port) = parts.port {
        edit.port_str = port.to_string();
    } else if parts.https == Some(true)
        && edit.base_kind == "tcp"
        && edit.port_str.trim().is_empty()
    {
        // A TCP check defaults to port 80, which is wrong for an https:// URL.
        edit.port_str = "443".to_string();
    }
}

fn build_updated_config(edit: &EditHostState, lang: Language) -> Result<CheckConfig, String> {
    let s = tr(lang);
    let name = edit.name.trim().to_string();
    if name.is_empty() {
        return Err(s.err_enter_name.to_string());
    }

    let host = edit.host.trim().to_string();
    if host.is_empty() {
        return Err(s.err_enter_host.to_string());
    }

    let port_trim = edit.port_str.trim();
    // The port field is disabled for full URLs: `build_url` would ignore it anyway.
    let port = if port_comes_from_url(edit) || port_trim.is_empty() || port_trim == "0" {
        None
    } else {
        let p = port_trim
            .parse::<u16>()
            .map_err(|_| s.err_invalid_port.to_string())?;
        if p == 0 {
            None
        } else {
            Some(p)
        }
    };
    if edit.base_kind == "udp" && port.is_none() {
        return Err(s.err_invalid_port.to_string());
    }

    let timeout_trim = edit.timeout_str.trim();
    let timeout_ms = if timeout_trim.is_empty() {
        2000
    } else {
        timeout_trim
            .parse::<u64>()
            .map_err(|_| s.err_invalid_timeout.to_string())?
            .max(100)
    };

    let int_trim = edit.interval_str.trim();
    let interval_sec = if int_trim.is_empty() || int_trim == "0" {
        None
    } else {
        let v = int_trim
            .parse::<u64>()
            .map_err(|_| s.err_invalid_interval.to_string())?;
        if v == 0 {
            None
        } else {
            Some(v)
        }
    };

    let thr_trim = edit.fail_threshold_str.trim();
    let fail_threshold = if thr_trim.is_empty() {
        None
    } else {
        let v = thr_trim
            .parse::<u32>()
            .map_err(|_| s.err_invalid_threshold.to_string())?;
        if v == 0 {
            return Err(s.err_invalid_threshold.to_string());
        } else if v == 1 {
            None
        } else {
            Some(v)
        }
    };

    let warn_trim = edit.warn_ms_str.trim();
    let warn_ms = if warn_trim.is_empty() {
        None
    } else {
        let v = warn_trim
            .parse::<u64>()
            .map_err(|_| s.err_invalid_warn_ms.to_string())?;
        if v == 0 {
            return Err(s.err_invalid_warn_ms.to_string());
        }
        Some(v)
    };

    let is_http = edit.base_kind == "http" || edit.base_kind == "https";
    let expect_status = if !is_http {
        None
    } else {
        let st_trim = edit.expect_status_str.trim();
        if st_trim.is_empty() {
            None
        } else {
            let v = st_trim
                .parse::<u16>()
                .map_err(|_| s.err_invalid_status.to_string())?;
            if !(100..=599).contains(&v) {
                return Err(s.err_invalid_status.to_string());
            }
            Some(v)
        }
    };

    // HTTP: a substring of the body; TCP: a substring of the service greeting.
    let expect_text = if !is_http && edit.base_kind != "tcp" {
        None
    } else {
        let t = edit.expect_text.trim();
        if t.is_empty() {
            None
        } else {
            Some(t.to_string())
        }
    };

    let detail_prefix = if !is_http {
        None
    } else {
        let dp = edit.detail_prefix.trim_matches(['\r', '\n']);
        if dp.trim().is_empty() {
            None
        } else {
            Some(dp.to_string())
        }
    };

    let is_https = edit.base_kind == "https" || (is_http && host.starts_with("https://"));
    let cert_warn_days = if !is_https {
        None
    } else {
        let cw_trim = edit.cert_warn_days_str.trim();
        if cw_trim.is_empty() {
            None
        } else {
            let v = cw_trim
                .parse::<u32>()
                .map_err(|_| s.err_invalid_cert_days.to_string())?;
            if v == 0 {
                return Err(s.err_invalid_cert_days.to_string());
            }
            Some(v)
        }
    };

    let expect_ip = if edit.base_kind != "dns" {
        None
    } else {
        let ip_trim = edit.expect_ip.trim();
        if ip_trim.is_empty() {
            None
        } else {
            let parsed = crate::checks::dns::parse_expected_ips(ip_trim)
                .map_err(|_| s.err_invalid_expect_ip.to_string())?;
            if parsed.is_empty() {
                None
            } else {
                Some(ip_trim.to_string())
            }
        }
    };

    let payload_hex = if edit.base_kind != "udp" {
        None
    } else {
        let hex_trim = edit.payload_hex.trim();
        if hex_trim.is_empty() {
            None
        } else {
            crate::checks::udp::decode_payload_hex(Some(hex_trim))
                .map_err(|_| s.err_invalid_payload_hex.to_string())?;
            Some(hex_trim.to_string())
        }
    };

    let ping_count = if edit.base_kind != "ping" {
        None
    } else {
        let pc_trim = edit.ping_count_str.trim();
        if pc_trim.is_empty() {
            None
        } else {
            let v = pc_trim
                .parse::<u32>()
                .ok()
                .filter(|v| (1..=crate::checks::ping::MAX_PING_COUNT).contains(v))
                .ok_or_else(|| s.err_invalid_ping_count.to_string())?;
            Some(v).filter(|&v| v > 1)
        }
    };

    let kind = if edit.optional {
        format!("{}_optional", edit.base_kind)
    } else {
        edit.base_kind.clone()
    };

    Ok(CheckConfig {
        name,
        host,
        kind,
        port,
        timeout_ms,
        interval_sec,
        optional: false,
        notify: edit.notify,
        fail_threshold,
        warn_ms,
        expect_status,
        expect_text,
        expect_ip,
        cert_warn_days,
        detail_prefix,
        payload_hex,
        ping_count,
        depends_on: Some(edit.depends_on.trim().to_string()).filter(|d| !d.is_empty()),
        snoozed_until: None,
    })
}

fn apply_edit(state: &mut AppState, edit: &EditHostState, mut new_chk: CheckConfig) {
    let dest_idx = edit
        .target_section_idx
        .min(state.config.sections.len().saturating_sub(1));

    if edit.is_new {
        if let Some(sec_cfg) = state.config.sections.get_mut(dest_idx) {
            sec_cfg.checks.push(new_chk.clone());
        }
        if let Some(sec_st) = state.sections.get_mut(dest_idx) {
            sec_st.checks.push(CheckState::new(new_chk));
        }
        state.sync_config_to_disk();
        state.manual_refresh_requested = true;
        return;
    }

    let valid_src = edit.section_idx < state.config.sections.len()
        && edit.check_idx < state.config.sections[edit.section_idx].checks.len();
    if !valid_src {
        return;
    }

    let old_chk = &state.config.sections[edit.section_idx].checks[edit.check_idx];
    let target_changed = old_chk.host != new_chk.host
        || old_chk.base_kind() != new_chk.base_kind()
        || old_chk.effective_port() != new_chk.effective_port()
        || old_chk.expect_status != new_chk.expect_status
        || old_chk.expect_text != new_chk.expect_text
        || old_chk.expect_ip != new_chk.expect_ip
        || old_chk.cert_warn_days != new_chk.cert_warn_days
        || old_chk.detail_prefix != new_chk.detail_prefix
        || old_chk.payload_hex != new_chk.payload_hex;
    // The dialog does not show the snooze: editing a host keeps it.
    new_chk.snoozed_until = old_chk.snoozed_until;
    let renamed =
        (old_chk.name != new_chk.name).then(|| (old_chk.name.clone(), new_chk.name.clone()));

    if dest_idx == edit.section_idx {
        state.config.sections[edit.section_idx].checks[edit.check_idx] = new_chk.clone();
        if let Some(ch_state) = state
            .sections
            .get_mut(edit.section_idx)
            .and_then(|s| s.checks.get_mut(edit.check_idx))
        {
            ch_state.config = new_chk;
            if target_changed {
                ch_state.result = None;
                ch_state.ok_count = 0;
                ch_state.total_count = 0;
                ch_state.last_ok_at = None;
                ch_state.consecutive_failures = 0;
            }
        }
    } else {
        state.config.sections[edit.section_idx]
            .checks
            .remove(edit.check_idx);
        state.config.sections[dest_idx].checks.push(new_chk.clone());

        let moved_state = if edit.section_idx < state.sections.len()
            && edit.check_idx < state.sections[edit.section_idx].checks.len()
        {
            let mut st = state.sections[edit.section_idx]
                .checks
                .remove(edit.check_idx);
            st.config = new_chk;
            if target_changed {
                st.result = None;
                st.ok_count = 0;
                st.total_count = 0;
                st.consecutive_failures = 0;
                ch_reset_opt(&mut st);
            }
            st
        } else {
            CheckState::new(new_chk)
        };

        if let Some(dest_sec) = state.sections.get_mut(dest_idx) {
            dest_sec.checks.push(moved_state);
        }
    }

    if let Some((old_name, new_name)) = renamed {
        rename_parent_refs(state, &old_name, &new_name);
    }
    state.sync_config_to_disk();
    state.manual_refresh_requested = true;
}

/// Keeps `depends_on` links pointing at a host after it is renamed.
fn rename_parent_refs(state: &mut AppState, old_name: &str, new_name: &str) {
    let points_at_old = |d: &Option<String>| d.as_deref().is_some_and(|d| d.trim() == old_name);
    for chk in state
        .config
        .sections
        .iter_mut()
        .flat_map(|s| s.checks.iter_mut())
    {
        if points_at_old(&chk.depends_on) {
            chk.depends_on = Some(new_name.to_string());
        }
    }
    for ch in state.sections.iter_mut().flat_map(|s| s.checks.iter_mut()) {
        if points_at_old(&ch.config.depends_on) {
            ch.config.depends_on = Some(new_name.to_string());
        }
    }
}

fn ch_reset_opt(st: &mut CheckState) {
    st.last_ok_at = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_updated_config_validates_dns_https_and_udp_fields() {
        let mut dns_edit = EditHostState::new_in_section(0);
        dns_edit.name = "HDF DNS".into();
        dns_edit.host = "debian.386dx40.net".into();
        dns_edit.base_kind = "dns".into();
        dns_edit.expect_ip = "bad-ip".into();
        assert!(build_updated_config(&dns_edit, Language::En).is_err());

        dns_edit.expect_ip = "179.254.146.230, 2001:db8::1".into();
        let dns_cfg = build_updated_config(&dns_edit, Language::En).unwrap();
        assert_eq!(
            dns_cfg.expect_ip.as_deref(),
            Some("179.254.146.230, 2001:db8::1")
        );

        let mut https_edit = EditHostState::new_in_section(0);
        https_edit.name = "Health".into();
        https_edit.host = "https://example.net/health.txt".into();
        https_edit.base_kind = "https".into();
        https_edit.expect_text = "status=OK".into();
        https_edit.detail_prefix = "fail=".into();
        https_edit.cert_warn_days_str = "14".into();
        let https_cfg = build_updated_config(&https_edit, Language::En).unwrap();
        assert_eq!(https_cfg.detail_prefix.as_deref(), Some("fail="));
        assert_eq!(https_cfg.cert_warn_days, Some(14));

        let mut udp_edit = EditHostState::new_in_section(0);
        udp_edit.name = "UDP Probe".into();
        udp_edit.host = "1.1.1.1".into();
        udp_edit.base_kind = "udp".into();
        udp_edit.optional = true;
        // Missing port must fail for UDP
        assert!(build_updated_config(&udp_edit, Language::Hr).is_err());

        udp_edit.port_str = "53".into();
        udp_edit.payload_hex = "odd".into();
        assert!(build_updated_config(&udp_edit, Language::Ru).is_err());

        udp_edit.payload_hex = "00 01".into();
        let udp_cfg = build_updated_config(&udp_edit, Language::Ru).unwrap();
        assert_eq!(udp_cfg.kind, "udp_optional");
        assert_eq!(udp_cfg.port, Some(53));
        assert_eq!(udp_cfg.payload_hex.as_deref(), Some("00 01"));
    }

    #[test]
    fn ping_count_is_validated_and_one_means_unset() {
        let mut edit = EditHostState::new_in_section(0);
        edit.name = "GW".into();
        edit.host = "192.168.4.1".into();
        for bad in ["0", "11", "x"] {
            edit.ping_count_str = bad.into();
            assert!(build_updated_config(&edit, Language::En).is_err(), "{bad}");
        }
        edit.ping_count_str = "1".into();
        assert_eq!(
            build_updated_config(&edit, Language::En)
                .unwrap()
                .ping_count,
            None
        );
        edit.ping_count_str = "4".into();
        assert_eq!(
            build_updated_config(&edit, Language::En)
                .unwrap()
                .ping_count,
            Some(4)
        );

        // Not a ping check: the field is ignored
        edit.base_kind = "tcp".into();
        edit.ping_count_str = "x".into();
        assert_eq!(
            build_updated_config(&edit, Language::En)
                .unwrap()
                .ping_count,
            None
        );
    }

    #[test]
    fn expect_text_is_kept_for_tcp_greeting_but_not_for_ping() {
        let mut edit = EditHostState::new_in_section(0);
        edit.name = "SSH".into();
        edit.host = "192.168.4.150".into();
        edit.port_str = "22".into();
        edit.expect_text = " SSH-2.0 ".into();
        edit.base_kind = "tcp".into();
        let cfg = build_updated_config(&edit, Language::En).unwrap();
        assert_eq!(cfg.expect_text.as_deref(), Some("SSH-2.0"));
        edit.base_kind = "ping".into();
        assert_eq!(
            build_updated_config(&edit, Language::En)
                .unwrap()
                .expect_text,
            None
        );
    }

    fn parts(https: Option<bool>, host: &str, port: Option<u16>) -> Option<TargetParts> {
        Some(TargetParts {
            https,
            host: host.into(),
            port,
        })
    }

    #[test]
    fn split_target_handles_urls_host_port_and_ipv6() {
        assert_eq!(
            split_target(" http://127.0.0.1:8080 "),
            parts(Some(false), "127.0.0.1", Some(8080))
        );
        assert_eq!(
            split_target("https://example.net/health?x=1"),
            parts(Some(true), "example.net", None)
        );
        assert_eq!(
            split_target("http://[::1]:8080/"),
            parts(Some(false), "::1", Some(8080))
        );
        assert_eq!(
            split_target("nas.lan:5000"),
            parts(None, "nas.lan", Some(5000))
        );
        assert_eq!(
            split_target("[2001:db8::1]:53"),
            parts(None, "2001:db8::1", Some(53))
        );
        assert_eq!(split_target("2001:db8::1"), None);
        assert_eq!(split_target("nas.lan"), None);
        assert_eq!(split_target("nas.lan:0"), None);
        assert_eq!(split_target("nas.lan:http"), None);
        assert_eq!(split_target("ftp://nas.lan:21"), None);
    }

    #[test]
    fn pasted_url_picks_kind_and_port() {
        // Default ping + URL -> HTTP check with the URL kept whole.
        let mut edit = EditHostState::new_in_section(0);
        edit.host = "http://127.0.0.1:8080".into();
        detect_kind_from_host(&mut edit);
        split_host_port(&mut edit);
        assert_eq!(edit.base_kind, "http");
        assert_eq!(edit.host, "http://127.0.0.1:8080");
        assert!(port_comes_from_url(&edit));
        assert_eq!(url_port("http://127.0.0.1:8080/"), Some(8080));
        assert_eq!(url_port("https://example.net/health"), Some(443));
        assert_eq!(url_port("http://"), None);

        // Default ping + host:port -> TCP check.
        let mut edit = EditHostState::new_in_section(0);
        edit.host = "nas.lan:5000".into();
        detect_kind_from_host(&mut edit);
        split_host_port(&mut edit);
        assert_eq!(edit.base_kind, "tcp");
        assert_eq!(edit.host, "nas.lan");
        assert_eq!(edit.port_str, "5000");

        // Explicit TCP + URL -> bare host, port from the URL or the scheme.
        let mut edit = EditHostState::new_in_section(0);
        edit.base_kind = "tcp".into();
        edit.host = "https://example.net/health".into();
        detect_kind_from_host(&mut edit);
        split_host_port(&mut edit);
        assert_eq!(edit.base_kind, "tcp");
        assert_eq!(edit.host, "example.net");
        assert_eq!(edit.port_str, "443");
    }

    #[test]
    fn full_url_ignores_stale_port_field() {
        let mut edit = EditHostState::new_in_section(0);
        edit.name = "Local".into();
        edit.base_kind = "http".into();
        edit.host = "http://127.0.0.1:8080".into();
        edit.port_str = "garbage".into();
        let cfg = build_updated_config(&edit, Language::En).unwrap();
        assert_eq!(cfg.port, None);
        assert_eq!(
            crate::checks::https::build_url(&cfg.host, cfg.effective_port(), false),
            "http://127.0.0.1:8080"
        );
    }
}
