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
    let is_dark = state.config.theme.resolve_is_dark();

    ctx.show_viewport_immediate(
        ViewportId::from_hash_of("edit_host_dialog"),
        builder,
        |ctx, _class| {
            ctx.set_visuals(if is_dark {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            });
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
                                ui.add(
                                    egui::TextEdit::singleline(&mut edit.host).desired_width(215.0),
                                );
                                ui.end_row();

                                ui.label(s.field_kind);
                                egui::ComboBox::from_id_salt("edit_host_kind")
                                    .width(215.0)
                                    .selected_text(kind_label(&edit.base_kind, lang))
                                    .show_ui(ui, |ui| {
                                        for k in ["ping", "tcp", "udp", "https", "http", "dns"] {
                                            ui.selectable_value(
                                                &mut edit.base_kind,
                                                k.to_string(),
                                                kind_label(k, lang),
                                            );
                                        }
                                    });
                                ui.end_row();

                                ui.label(s.field_port);
                                ui.vertical(|ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut edit.port_str)
                                            .desired_width(120.0)
                                            .hint_text(s.hint_port_auto),
                                    );
                                    ui.small(edit.default_port_hint(lang));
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

                                ui.label(s.field_warn_ms);
                                ui.add(
                                    egui::TextEdit::singleline(&mut edit.warn_ms_str)
                                        .desired_width(120.0)
                                        .hint_text(s.hint_optional_ms),
                                );
                                ui.end_row();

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
    let is_dark = state.config.theme.resolve_is_dark();

    ctx.show_viewport_immediate(
        ViewportId::from_hash_of("edit_group_dialog"),
        builder,
        |ctx, _class| {
            ctx.set_visuals(if is_dark {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            });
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
    let port = if port_trim.is_empty() || port_trim == "0" {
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

    let expect_text = if !is_http {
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
    })
}

fn apply_edit(state: &mut AppState, edit: &EditHostState, new_chk: CheckConfig) {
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

    state.sync_config_to_disk();
    state.manual_refresh_requested = true;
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
}
