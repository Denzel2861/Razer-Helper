use crate::fan_curve::{
    snap_rpm, CurvePreset, CurveSource, FanCurve, CURVE_POINTS, MAX_TEMP_C, MIN_TEMP_C,
};
use crate::theme;
use crate::ui::ghelper;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, Pos2, Rect, RichText, Sense,
    Shape, Stroke, StrokeKind, Vec2,
};

const MIN_RPM_FOR_COLOR: f32 = 1900.0;
const MAX_RPM_FOR_COLOR: f32 = 5000.0;
const MIN_MANUAL_RPM: u16 = 2000;
pub const MAX_MANUAL_RPM: u16 = 5500;
const RPM_STEP: f64 = 100.0;
const DARK_GREEN_MAX: u8 = 120;
const ORANGE_MAX: u8 = 100;

#[derive(Debug, Clone, PartialEq)]
pub enum FanAction {
    None,
    SetAutoMode,
    SetManualMode(u16),
    /// Enable the software temperature-driven fan curve.
    SetCurveMode,
    /// Manual mode with the slider pushed to its maximum.
    SetMaxManual,
    SetManualRpm(u16),
    SliderDragging(u16),
    /// User edited the curve points, source, or hysteresis (caller saves config).
    CurveChanged,
    /// User clicked "Start Sensors" inside the curve panel so live temperatures become available.
    StartSensors,
}

#[allow(clippy::too_many_arguments)]
pub fn render_fan_section(
    ui: &mut egui::Ui,
    fan_speed: &str,
    fan_actual_rpm: Option<u16>,
    fan_set_rpm: Option<u16>,
    manual_fan_rpm: &mut u16,
    show_status_messages: bool,
    custom_mode_active: bool,
    max_fan_speed_enabled: bool,
    ghelper_layout: bool,
    curve_enabled: bool,
    curve: &mut FanCurve,
    live_temp: Option<f32>,
    sensors_running: bool,
) -> (FanAction, bool) {
    if ghelper_layout {
        return render_fan_ghelper(
            ui,
            fan_speed,
            fan_actual_rpm,
            fan_set_rpm,
            manual_fan_rpm,
            show_status_messages,
            custom_mode_active,
            max_fan_speed_enabled,
            curve_enabled,
            curve,
            live_temp,
            sensors_running,
        );
    }

    let mut action = FanAction::None;
    let mut toggle_max = max_fan_speed_enabled;

    crate::theme::card(ui, |ui| {
        let mode = if curve_enabled {
            "Curve"
        } else if fan_speed.eq_ignore_ascii_case("manual") {
            "Manual"
        } else {
            "Auto"
        };
        let rpm = fan_actual_rpm.map_or("N/A".to_string(), |r| format!("{} RPM", r));
        let title = format!("\u{1f300} Fan Control  \u{b7}  {}  \u{b7}  {}", mode, rpm);
        crate::theme::collapsing(ui, "fan_card", crate::theme::section_title(&title), true, |ui| {
            if show_status_messages {
                let set =
                    fan_set_rpm.map_or("Set: Auto".to_string(), |r| format!("Set: {} RPM", r));
                ui.add(
                    egui::Label::new(RichText::new(set).small().color(Color32::LIGHT_GRAY))
                        .selectable(false),
                );
            }
            let available_width = ui.available_width();
            ui.allocate_ui_with_layout(
                egui::Vec2::new(available_width, ui.spacing().interact_size.y),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.columns(2, |cols| {
                        cols[0].horizontal(|ui| {
                            let auto_selected =
                                !curve_enabled && fan_speed.eq_ignore_ascii_case("auto");
                            if ui.selectable_label(auto_selected, "Auto").clicked()
                                && !auto_selected
                            {
                                action = FanAction::SetAutoMode;
                            }
                            let manual_selected =
                                !curve_enabled && fan_speed.eq_ignore_ascii_case("manual");
                            if ui.selectable_label(manual_selected, "Manual").clicked()
                                && !manual_selected
                            {
                                action = FanAction::SetManualMode(*manual_fan_rpm);
                            }
                            if ui.selectable_label(curve_enabled, "Curve").clicked()
                                && !curve_enabled
                            {
                                action = FanAction::SetCurveMode;
                            }
                        });
                        cols[1].with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .button("Max Fan")
                                .on_hover_text(
                                    "Switch to Manual and set the fan slider to maximum",
                                )
                                .clicked()
                            {
                                action = FanAction::SetMaxManual;
                            }
                            if custom_mode_active && show_status_messages {
                                let max_selected = toggle_max;
                                let response = ui.selectable_label(max_selected, "Max");
                                if response.clicked() {
                                    toggle_max = !toggle_max;
                                }
                            }
                        });
                    });
                },
            );

            if curve_enabled {
                ui.add_space(6.0);
                if let Some(a) = render_curve_editor(ui, curve, live_temp, sensors_running) {
                    action = a;
                }
            } else if fan_speed.eq_ignore_ascii_case("manual") {
                if let Some(manual_action) = render_manual_fan_controls(ui, manual_fan_rpm) {
                    action = manual_action;
                }
            }

            render_current_status(ui, if curve_enabled { "Curve" } else { fan_speed });
        });
    });

    (action, toggle_max)
}

/// G-Helper Compact layout for Fan Control: inline telemetry header + 4 equal-width icon tiles
/// (Auto, Manual, Curve, Max Fan) + inline slider or interactive curve editor.
#[allow(clippy::too_many_arguments)]
fn render_fan_ghelper(
    ui: &mut egui::Ui,
    fan_speed: &str,
    fan_actual_rpm: Option<u16>,
    fan_set_rpm: Option<u16>,
    manual_fan_rpm: &mut u16,
    show_status_messages: bool,
    custom_mode_active: bool,
    max_fan_speed_enabled: bool,
    curve_enabled: bool,
    curve: &mut FanCurve,
    live_temp: Option<f32>,
    sensors_running: bool,
) -> (FanAction, bool) {
    let mut action = FanAction::None;
    let mut toggle_max = max_fan_speed_enabled;

    crate::theme::card(ui, |ui| {
        let mode_label = if curve_enabled {
            "Curve"
        } else if fan_speed.eq_ignore_ascii_case("manual") {
            "Manual"
        } else {
            "Auto"
        };
        let rpm_str = match (fan_actual_rpm, live_temp) {
            (Some(r), Some(t)) => format!("{}°C  \u{b7}  {} RPM", t.round() as i32, r),
            (Some(r), None) => format!("{} RPM", r),
            (None, Some(t)) => format!("{}°C", t.round() as i32),
            (None, None) => "N/A".to_string(),
        };
        ghelper::section_header(ui, "\u{1f300}", "Fans:", Some(mode_label), Some(&rpm_str));

        ui.add_space(6.0);
        let gap = 6.0;
        let tile_w = ((ui.available_width() - gap * 3.0) / 4.0).max(70.0);
        let tile_h = 50.0;
        let accent = theme::accent();

        let auto_selected = !curve_enabled && fan_speed.eq_ignore_ascii_case("auto");
        let manual_selected = !curve_enabled
            && fan_speed.eq_ignore_ascii_case("manual")
            && *manual_fan_rpm < MAX_MANUAL_RPM;
        let max_selected = !curve_enabled
            && fan_speed.eq_ignore_ascii_case("manual")
            && *manual_fan_rpm >= MAX_MANUAL_RPM;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            if ghelper::tile_button(
                ui,
                Vec2::new(tile_w, tile_h),
                "\u{2728}",
                "Auto",
                None,
                auto_selected,
                accent,
                false,
            )
            .clicked()
                && !auto_selected
            {
                action = FanAction::SetAutoMode;
            }
            if ghelper::tile_button(
                ui,
                Vec2::new(tile_w, tile_h),
                "\u{1f39a}",
                "Manual",
                None,
                manual_selected,
                accent,
                false,
            )
            .clicked()
                && !manual_selected
            {
                action = FanAction::SetManualMode(*manual_fan_rpm);
            }
            if ghelper::tile_button(
                ui,
                Vec2::new(tile_w, tile_h),
                "\u{1f4c8}",
                "Curve",
                None,
                curve_enabled,
                accent,
                false,
            )
            .clicked()
                && !curve_enabled
            {
                action = FanAction::SetCurveMode;
            }
            if ghelper::tile_button(
                ui,
                Vec2::new(tile_w, tile_h),
                "\u{1f4a8}",
                "Max Fan",
                None,
                max_selected,
                accent,
                false,
            )
            .on_hover_text("Switch to Manual and set the fan slider to maximum")
            .clicked()
            {
                action = FanAction::SetMaxManual;
            }
        });

        if show_status_messages && custom_mode_active {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.selectable_label(toggle_max, "Firmware Max Fan").clicked() {
                    toggle_max = !toggle_max;
                }
                if let Some(r) = fan_set_rpm {
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("Set: {} RPM", r))
                                .small()
                                .color(theme::text_dim()),
                        )
                        .selectable(false),
                    );
                }
            });
        }

        if curve_enabled {
            ui.add_space(6.0);
            if let Some(a) = render_curve_editor(ui, curve, live_temp, sensors_running) {
                action = a;
            }
        } else if fan_speed.eq_ignore_ascii_case("manual") {
            ui.add_space(6.0);
            if let Some(manual_action) = render_manual_fan_controls(ui, manual_fan_rpm) {
                action = manual_action;
            }
        }
    });

    (action, toggle_max)
}

/// Interactive 8-point temperature -> RPM curve editor (G-Helper style).
fn render_curve_editor(
    ui: &mut egui::Ui,
    curve: &mut FanCurve,
    live_temp: Option<f32>,
    sensors_running: bool,
) -> Option<FanAction> {
    let mut out = None;

    if !sensors_running {
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::Label::new(
                    RichText::new("Sensors are off — start sensors so the curve can read temperature.")
                        .small()
                        .color(Color32::from_rgb(235, 175, 70)),
                )
                .selectable(false),
            );
            if ui.small_button("Start Sensors").clicked() {
                out = Some(FanAction::StartSensors);
            }
        });
        ui.add_space(4.0);
    }

    // Controls row: presets, driving source, hysteresis
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::Label::new(RichText::new("Preset:").small().color(theme::text_dim()))
                .selectable(false),
        );
        for preset in [CurvePreset::Silent, CurvePreset::Balanced, CurvePreset::Performance] {
            if ui.small_button(preset.label()).clicked() {
                curve.points = preset.points();
                out = Some(FanAction::CurveChanged);
            }
        }

        ui.separator();
        egui::ComboBox::from_id_salt("fan_curve_source")
            .selected_text(curve.source.label())
            .width(120.0)
            .show_ui(ui, |ui| {
                for src in CurveSource::ALL {
                    if ui.selectable_value(&mut curve.source, src, src.label()).changed() {
                        out = Some(FanAction::CurveChanged);
                    }
                }
            });

        ui.add(
            egui::Label::new(RichText::new("Hyst:").small().color(theme::text_dim()))
                .selectable(false),
        );
        let mut hyst = curve.hysteresis_c;
        if ui
            .add(egui::DragValue::new(&mut hyst).range(0..=10).suffix("°C"))
            .on_hover_text("Cool-down hysteresis: temperature must drop by this many °C before fans slow down.")
            .changed()
        {
            curve.hysteresis_c = hyst;
            out = Some(FanAction::CurveChanged);
        }
    });

    ui.add_space(4.0);

    // Chart canvas
    let width = ui.available_width();
    let height = 152.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click_and_drag());
    let plot = Rect::from_min_max(
        Pos2::new(rect.left() + 36.0, rect.top() + 10.0),
        Pos2::new(rect.right() - 10.0, rect.bottom() - 20.0),
    );

    let temp_to_x = |t: f32| -> f32 {
        let frac = ((t - MIN_TEMP_C as f32) / (MAX_TEMP_C - MIN_TEMP_C) as f32).clamp(0.0, 1.0);
        plot.left() + frac * plot.width()
    };
    let rpm_to_y = |r: f32| -> f32 {
        let frac = ((r - MIN_MANUAL_RPM as f32) / (MAX_MANUAL_RPM - MIN_MANUAL_RPM) as f32)
            .clamp(0.0, 1.0);
        plot.bottom() - frac * plot.height()
    };
    let x_to_temp = |x: f32| -> u8 {
        let frac = ((x - plot.left()) / plot.width().max(1.0)).clamp(0.0, 1.0);
        (MIN_TEMP_C as f32 + frac * (MAX_TEMP_C - MIN_TEMP_C) as f32).round() as u8
    };
    let y_to_rpm = |y: f32| -> u16 {
        let frac = ((plot.bottom() - y) / plot.height().max(1.0)).clamp(0.0, 1.0);
        snap_rpm(
            (MIN_MANUAL_RPM as f32 + frac * (MAX_MANUAL_RPM - MIN_MANUAL_RPM) as f32).round()
                as u16,
        )
    };

    // Drag interaction for the 8 control points
    let drag_id = egui::Id::new("fan_curve_drag_idx");
    let mut dragging: Option<usize> = ui.ctx().data(|d| d.get_temp(drag_id));

    if response.drag_started() {
        if let Some(pos) = response.interact_pointer_pos() {
            let mut best: Option<(usize, f32)> = None;
            for (i, &(t, r)) in curve.points.iter().enumerate() {
                let p = Pos2::new(temp_to_x(t as f32), rpm_to_y(r as f32));
                let dist = p.distance(pos);
                if dist <= 16.0 && best.is_none_or(|(_, d)| dist < d) {
                    best = Some((i, dist));
                }
            }
            dragging = best.map(|(i, _)| i);
            ui.ctx().data_mut(|d| d.insert_temp(drag_id, dragging));
        }
    }
    if response.dragged() {
        if let (Some(idx), Some(pos)) = (dragging, response.interact_pointer_pos()) {
            let min_t = if idx == 0 {
                MIN_TEMP_C
            } else {
                curve.points[idx - 1].0.saturating_add(2)
            };
            let max_t = if idx + 1 == CURVE_POINTS {
                MAX_TEMP_C
            } else {
                curve.points[idx + 1].0.saturating_sub(2)
            };
            let new_t = x_to_temp(pos.x).clamp(min_t, max_t.max(min_t));
            let new_r = y_to_rpm(pos.y);
            if curve.points[idx] != (new_t, new_r) {
                curve.points[idx] = (new_t, new_r);
                out = Some(FanAction::CurveChanged);
            }
        }
    }
    if response.drag_stopped() {
        dragging = None;
        ui.ctx().data_mut(|d| d.remove::<Option<usize>>(drag_id));
    }

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(7),
            theme::bg(),
            Stroke::new(1.0, theme::border()),
            StrokeKind::Inside,
        );

        let grid_stroke = Stroke::new(1.0, theme::border().gamma_multiply(0.55));
        let label_font = FontId::proportional(10.0);
        let dim = theme::text_dim();

        // Horizontal RPM grid lines
        for rpm in [2000u16, 3000, 4000, 5000, 5500] {
            let y = rpm_to_y(rpm as f32);
            painter.line_segment([Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)], grid_stroke);
            painter.text(
                Pos2::new(plot.left() - 4.0, y),
                Align2::RIGHT_CENTER,
                format!("{:.1}k", rpm as f32 / 1000.0),
                label_font.clone(),
                dim,
            );
        }

        // Vertical Temp grid lines
        for temp in [30u8, 45, 60, 75, 90, 100] {
            let x = temp_to_x(temp as f32);
            painter.line_segment([Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())], grid_stroke);
            painter.text(
                Pos2::new(x, plot.bottom() + 4.0),
                Align2::CENTER_TOP,
                format!("{}°", temp),
                label_font.clone(),
                dim,
            );
        }

        let accent = theme::accent();
        let accent_bright = theme::accent_stroke();

        // Build polyline points (including flat ends to plot edges)
        let mut pts: Vec<Pos2> = Vec::with_capacity(CURVE_POINTS + 2);
        pts.push(Pos2::new(plot.left(), rpm_to_y(curve.points[0].1 as f32)));
        for &(t, r) in &curve.points {
            pts.push(Pos2::new(temp_to_x(t as f32), rpm_to_y(r as f32)));
        }
        pts.push(Pos2::new(plot.right(), rpm_to_y(curve.points[CURVE_POINTS - 1].1 as f32)));

        // Subtle filled area under the curve
        let mut mesh = egui::Mesh::default();
        let top_col = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 65);
        let bot_col = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 6);
        for seg in pts.windows(2) {
            let base = mesh.vertices.len() as u32;
            mesh.colored_vertex(seg[0], top_col);
            mesh.colored_vertex(seg[1], top_col);
            mesh.colored_vertex(Pos2::new(seg[1].x, plot.bottom()), bot_col);
            mesh.colored_vertex(Pos2::new(seg[0].x, plot.bottom()), bot_col);
            mesh.add_triangle(base, base + 1, base + 2);
            mesh.add_triangle(base, base + 2, base + 3);
        }
        painter.add(Shape::mesh(mesh));

        // Curve line
        painter.add(Shape::line(pts, Stroke::new(2.0, accent_bright)));

        // Live temperature vertical indicator + dot
        if let Some(temp) = live_temp {
            let lx = temp_to_x(temp);
            let target_rpm = curve.rpm_for_temp(temp);
            let ly = rpm_to_y(target_rpm as f32);
            painter.line_segment(
                [Pos2::new(lx, plot.top()), Pos2::new(lx, plot.bottom())],
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 210, 80, 140)),
            );
            painter.circle_filled(Pos2::new(lx, ly), 5.0, Color32::from_rgb(255, 210, 80));
            painter.text(
                Pos2::new((lx + 6.0).min(plot.right() - 70.0), plot.top() + 2.0),
                Align2::LEFT_TOP,
                format!("{}°C → {} RPM", temp.round() as i32, target_rpm),
                FontId::proportional(10.5),
                Color32::from_rgb(255, 225, 130),
            );
        }

        // Control points
        for (i, &(t, r)) in curve.points.iter().enumerate() {
            let p = Pos2::new(temp_to_x(t as f32), rpm_to_y(r as f32));
            let active = dragging == Some(i);
            let radius = if active { 6.5 } else { 4.8 };
            painter.circle_filled(p, radius, if active { Color32::WHITE } else { accent_bright });
            painter.circle_stroke(p, radius, Stroke::new(1.2, theme::bg()));
            if active {
                painter.text(
                    Pos2::new(p.x, (p.y - 12.0).max(plot.top() + 8.0)),
                    Align2::CENTER_BOTTOM,
                    format!("{}°C / {} RPM", t, r),
                    FontId::proportional(10.5),
                    Color32::WHITE,
                );
            }
        }
    }

    out
}

fn render_manual_fan_controls(ui: &mut egui::Ui, manual_fan_rpm: &mut u16) -> Option<FanAction> {
    ui.horizontal(|ui| {
        ui.add(egui::Label::new("RPM:").selectable(false));
        let fan_response = ui.add(
            egui::Slider::new(manual_fan_rpm, MIN_MANUAL_RPM..=MAX_MANUAL_RPM).step_by(RPM_STEP),
        );

        if fan_response.dragged() || fan_response.has_focus() {
            Some(FanAction::SliderDragging(*manual_fan_rpm))
        } else if fan_response.drag_stopped() || fan_response.lost_focus() {
            Some(FanAction::SetManualRpm(*manual_fan_rpm))
        } else {
            None
        }
    })
    .inner
}

fn render_current_status(ui: &mut egui::Ui, fan_speed: &str) {
    ui.add(egui::Label::new(format!("Current: {}", fan_speed)).selectable(false));
}

#[allow(dead_code)]
fn calculate_rpm_color(actual_rpm: u16) -> Color32 {
    let normalized_rpm = ((actual_rpm as f32 - MIN_RPM_FOR_COLOR)
        / (MAX_RPM_FOR_COLOR - MIN_RPM_FOR_COLOR))
        .clamp(0.0, 1.0);
    let green_component = ((1.0 - normalized_rpm) * DARK_GREEN_MAX as f32) as u8;
    let red_component = (normalized_rpm * 255.0) as u8;
    let orange_component = (normalized_rpm * 165.0) as u8;

    Color32::from_rgb(red_component, green_component, orange_component.min(ORANGE_MAX))
}
