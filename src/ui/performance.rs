use crate::custom_modes::{CustomMode, CUSTOM_MODES_MAX};
use crate::theme;
use crate::ui::ghelper;
use eframe::egui::{self, Align, Color32, Layout, RichText};
use librazer::types::{CpuBoost, GpuBoost, PerfMode};

// Color constants for better maintainability
const BATTERY_SELECTED_COLOR: Color32 = Color32::from_rgb(140, 70, 0);
const BATTERY_UNSELECTED_COLOR: Color32 = Color32::from_rgb(80, 60, 40);
const ORANGE_COLOR: Color32 = Color32::from_rgb(255, 165, 0);

// Actions that can be triggered from the performance UI
#[derive(Debug, Clone, PartialEq)]
pub enum PerformanceAction {
    None,
    SetPerformanceMode(String),
    ToggleHidden,
    SetCpuBoost(CpuBoost),
    SetGpuBoost(GpuBoost),
    /// Apply a saved named custom mode by index.
    ApplyCustomMode(usize),
    /// Save (clone) the current laptop state as a new named custom mode.
    AddCustomMode(String),
    /// Overwrite an existing named custom mode with the current laptop state.
    UpdateCustomMode(usize),
    /// Rename an existing named custom mode.
    RenameCustomMode(usize, String),
    /// Delete a saved named custom mode.
    DeleteCustomMode(usize),
}

fn mode_icon(mode: PerfMode) -> &'static str {
    match mode {
        PerfMode::Battery => "\u{1f50b}",
        PerfMode::Silent => "\u{1f319}",
        PerfMode::Balanced => "\u{2696}",
        PerfMode::Performance => "\u{26a1}",
        PerfMode::Hyperboost => "\u{1f525}",
        PerfMode::Custom => "\u{1f39b}",
    }
}

/// Renders the performance section UI (both Classic and G-Helper Compact layouts).
#[allow(clippy::too_many_arguments)]
pub fn render_performance_section(
    ui: &mut egui::Ui,
    current_performance_mode: &str,
    ac_power: bool,
    available_modes: &[PerfMode],
    base_modes: &[PerfMode],
    debug_mode: bool,
    current_cpu_boost: CpuBoost,
    current_gpu_boost: GpuBoost,
    allowed_cpu_boosts: &[CpuBoost],
    allowed_gpu_boosts: &[GpuBoost],
    disallowed_pairs: &[(CpuBoost, GpuBoost)],
    base_cpu_boosts: &[CpuBoost],
    base_gpu_boosts: &[GpuBoost],
    no_device: bool,
    ghelper_layout: bool,
    telemetry_right: Option<&str>,
    custom_modes: &[CustomMode],
    active_custom_mode: Option<usize>,
) -> PerformanceAction {
    if ghelper_layout {
        return render_performance_ghelper(
            ui,
            current_performance_mode,
            ac_power,
            available_modes,
            base_modes,
            debug_mode,
            current_cpu_boost,
            current_gpu_boost,
            allowed_cpu_boosts,
            allowed_gpu_boosts,
            disallowed_pairs,
            base_cpu_boosts,
            base_gpu_boosts,
            no_device,
            telemetry_right,
            custom_modes,
            active_custom_mode,
        );
    }

    let mut action = PerformanceAction::None;

    crate::theme::card(ui, |ui| {
        let power = if ac_power { "AC Power" } else { "Battery" };
        let active_label = active_custom_mode
            .and_then(|i| custom_modes.get(i))
            .map(|m| m.name.as_str())
            .unwrap_or(current_performance_mode);
        let title =
            format!("\u{1f680} Performance Mode  \u{b7}  {}  \u{b7}  {}", active_label, power);
        crate::theme::collapsing(
            ui,
            "performance_card",
            crate::theme::section_title(&title),
            true,
            |ui| {
                render_performance_header(ui, ac_power, debug_mode);

                // Performance Mode Selection
                action = render_performance_modes(
                    ui,
                    current_performance_mode,
                    ac_power,
                    available_modes,
                    base_modes,
                );

                // Custom boost controls only when in Custom mode, UNLESS no device detected and hidden toggle used
                let showing_hidden = ui
                    .ctx()
                    .data(|d| d.get_temp::<bool>("perf_hidden_show".into()).unwrap_or(false));
                let show_custom_controls = if no_device {
                    showing_hidden
                } else {
                    current_performance_mode == "Custom"
                };
                if show_custom_controls {
                    ui.add_space(6.0);
                    if let Some(custom_action) = render_custom_boosts(
                        ui,
                        ac_power,
                        current_cpu_boost,
                        current_gpu_boost,
                        current_performance_mode == "Custom",
                        debug_mode,
                        allowed_cpu_boosts,
                        allowed_gpu_boosts,
                        disallowed_pairs,
                        base_cpu_boosts,
                        base_gpu_boosts,
                    ) {
                        action = custom_action;
                    }
                }

                ui.add_space(6.0);
                if let Some(cm_action) =
                    render_named_custom_modes(ui, custom_modes, active_custom_mode, ac_power)
                {
                    action = cm_action;
                }
            },
        );
    });

    action
}

/// G-Helper Compact layout for Performance Mode: inline telemetry header + square icon tile grid
/// + named custom modes strip + inline CPU/GPU boosts when Custom is active.
#[allow(clippy::too_many_arguments)]
fn render_performance_ghelper(
    ui: &mut egui::Ui,
    current_performance_mode: &str,
    ac_power: bool,
    available_modes: &[PerfMode],
    base_modes: &[PerfMode],
    debug_mode: bool,
    current_cpu_boost: CpuBoost,
    current_gpu_boost: GpuBoost,
    allowed_cpu_boosts: &[CpuBoost],
    allowed_gpu_boosts: &[GpuBoost],
    disallowed_pairs: &[(CpuBoost, GpuBoost)],
    base_cpu_boosts: &[CpuBoost],
    base_gpu_boosts: &[GpuBoost],
    no_device: bool,
    telemetry_right: Option<&str>,
    custom_modes: &[CustomMode],
    active_custom_mode: Option<usize>,
) -> PerformanceAction {
    let mut action = PerformanceAction::None;

    crate::theme::card(ui, |ui| {
        let active_label = active_custom_mode
            .and_then(|i| custom_modes.get(i))
            .map(|m| format!("{} ({})", m.name, current_performance_mode))
            .unwrap_or_else(|| current_performance_mode.to_string());

        let power_badge = if ac_power { "\u{1f50c} AC" } else { "\u{1f50b} Battery" };
        let right = match telemetry_right {
            Some(t) if !t.is_empty() => format!("{}  \u{b7}  {}", t, power_badge),
            _ => power_badge.to_string(),
        };

        ui.horizontal(|ui| {
            ghelper::section_header(ui, "\u{1f680}", "Mode:", Some(&active_label), Some(&right));
        });

        if debug_mode {
            ui.horizontal(|ui| {
                let active = ui
                    .ctx()
                    .data(|d| d.get_temp::<bool>("perf_hidden_show".into()).unwrap_or(false));
                if ui
                    .small_button(if active {
                        "\u{1f441} Hide extra modes"
                    } else {
                        "\u{1f441} Show hidden modes & boosts"
                    })
                    .clicked()
                {
                    action = PerformanceAction::ToggleHidden;
                }
            });
        }

        ui.add_space(6.0);

        // Ordered list of all available modes for the tile grid
        let ordered = [
            PerfMode::Battery,
            PerfMode::Silent,
            PerfMode::Balanced,
            PerfMode::Performance,
            PerfMode::Hyperboost,
            PerfMode::Custom,
        ];
        let mut tiles: Vec<PerfMode> = Vec::new();
        for m in ordered {
            if available_modes.contains(&m) {
                tiles.push(m);
            }
        }
        for m in available_modes {
            if !tiles.contains(m) {
                tiles.push(*m);
            }
        }

        let count = tiles.len().max(1);
        let gap = 6.0;
        let avail = ui.available_width();
        let tile_w = ((avail - gap * (count as f32 - 1.0)) / count as f32).max(62.0);
        let tile_h = 54.0;
        let accent = if ac_power { theme::accent() } else { BATTERY_SELECTED_COLOR };
        let base_vec: Vec<PerfMode> = base_modes.to_vec();
        let showing_hidden = available_modes.iter().any(|m| !base_vec.contains(m));

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for mode in tiles {
                let mode_str = format!("{:?}", mode);
                let selected = current_performance_mode == mode_str && active_custom_mode.is_none();
                let is_hidden = showing_hidden && !base_vec.contains(&mode);
                let resp = ghelper::tile_button(
                    ui,
                    egui::vec2(tile_w, tile_h),
                    mode_icon(mode),
                    &mode_str,
                    None,
                    selected,
                    accent,
                    is_hidden,
                );
                if resp.clicked() && (!selected || active_custom_mode.is_some()) {
                    action = PerformanceAction::SetPerformanceMode(mode_str);
                }
                if is_hidden {
                    resp.on_hover_text("Hidden / unsupported by firmware descriptor");
                }
            }
        });

        // Custom boost controls when Custom is active
        let showing_hidden_flag = ui
            .ctx()
            .data(|d| d.get_temp::<bool>("perf_hidden_show".into()).unwrap_or(false));
        let show_custom_controls = if no_device {
            showing_hidden_flag
        } else {
            current_performance_mode == "Custom"
        };
        if show_custom_controls {
            ui.add_space(6.0);
            if let Some(custom_action) = render_custom_boosts(
                ui,
                ac_power,
                current_cpu_boost,
                current_gpu_boost,
                current_performance_mode == "Custom",
                debug_mode,
                allowed_cpu_boosts,
                allowed_gpu_boosts,
                disallowed_pairs,
                base_cpu_boosts,
                base_gpu_boosts,
            ) {
                action = custom_action;
            }
        }

        // Named custom modes strip (always accessible in 1 click)
        ui.add_space(6.0);
        if let Some(cm_action) =
            render_named_custom_modes(ui, custom_modes, active_custom_mode, ac_power)
        {
            action = cm_action;
        }
    });

    action
}

/// Renders the saved named custom modes (clone current, apply, update, rename, delete).
fn render_named_custom_modes(
    ui: &mut egui::Ui,
    custom_modes: &[CustomMode],
    active_custom_mode: Option<usize>,
    ac_power: bool,
) -> Option<PerformanceAction> {
    let mut out = None;
    let accent = if ac_power { theme::accent() } else { BATTERY_SELECTED_COLOR };

    // Quick-apply row of saved custom modes + "+ Save current"
    if !custom_modes.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::Label::new(RichText::new("Profiles:").small().color(theme::text_dim()))
                    .selectable(false),
            );
            for (idx, cm) in custom_modes.iter().enumerate() {
                let selected = active_custom_mode == Some(idx);
                let resp = ghelper::compact_chip(ui, &cm.name, selected, accent)
                    .on_hover_text(cm.summary());
                if resp.clicked() {
                    out = Some(PerformanceAction::ApplyCustomMode(idx));
                }
            }
        });
    }

    let header = format!("Named Custom Modes ({} of {})", custom_modes.len(), CUSTOM_MODES_MAX);
    theme::collapsing(
        ui,
        "custom_modes_manage",
        RichText::new(header).small().color(theme::text_dim()),
        false,
        |ui| {
            let draft_id = egui::Id::new("new_custom_mode_name");
            let mut draft = ui
                .ctx()
                .data(|d| d.get_temp::<String>(draft_id).unwrap_or_default());

            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut draft)
                        .hint_text("Profile name (e.g. Quiet Work)")
                        .desired_width(180.0),
                );
                let can_add = custom_modes.len() < CUSTOM_MODES_MAX;
                if ui
                    .add_enabled(can_add, egui::Button::new("+ Clone current"))
                    .on_hover_text(
                        "Saves the current performance mode, CPU/GPU boosts, and fan setting as a reusable profile.",
                    )
                    .clicked()
                {
                    let name = if draft.trim().is_empty() {
                        format!("Custom {}", custom_modes.len() + 1)
                    } else {
                        draft.trim().to_string()
                    };
                    out = Some(PerformanceAction::AddCustomMode(name));
                    draft.clear();
                }
            });
            ui.ctx().data_mut(|d| d.insert_temp(draft_id, draft));

            if custom_modes.is_empty() {
                ui.add(
                    egui::Label::new(
                        RichText::new(
                            "No saved profiles yet. Set your mode, boosts, and fan, then click \"+ Clone current\".",
                        )
                        .small()
                        .color(theme::text_dim()),
                    )
                    .wrap()
                    .selectable(false),
                );
            } else {
                ui.add_space(4.0);
                for (idx, cm) in custom_modes.iter().enumerate() {
                    let rename_id = egui::Id::new(("custom_mode_rename", idx));
                    let mut edit_name = ui
                        .ctx()
                        .data(|d| d.get_temp::<String>(rename_id).unwrap_or_else(|| cm.name.clone()));

                    ui.horizontal(|ui| {
                        let edit = ui.add(
                            egui::TextEdit::singleline(&mut edit_name).desired_width(120.0),
                        );
                        if edit.lost_focus() && edit_name.trim() != cm.name {
                            out = Some(PerformanceAction::RenameCustomMode(idx, edit_name.clone()));
                        }
                        ui.ctx().data_mut(|d| d.insert_temp(rename_id, edit_name));

                        if ui.small_button("Apply").on_hover_text(cm.summary()).clicked() {
                            out = Some(PerformanceAction::ApplyCustomMode(idx));
                        }
                        if ui
                            .small_button("Update")
                            .on_hover_text("Overwrite this profile with the current settings")
                            .clicked()
                        {
                            out = Some(PerformanceAction::UpdateCustomMode(idx));
                        }
                        if ui.small_button("\u{2715}").on_hover_text("Delete profile").clicked() {
                            out = Some(PerformanceAction::DeleteCustomMode(idx));
                        }
                    });
                }
            }
        },
    );

    out
}

// Renders CPU / GPU boost selectors when Custom is active (or debug mode to preview UI)
#[allow(clippy::too_many_arguments)]
fn render_custom_boosts(
    ui: &mut egui::Ui,
    ac_power: bool,
    current_cpu: CpuBoost,
    current_gpu: GpuBoost,
    custom_active: bool,
    debug_mode: bool,
    allowed_cpu: &[CpuBoost],
    allowed_gpu: &[GpuBoost],
    disallowed_pairs: &[(CpuBoost, GpuBoost)],
    base_cpu: &[CpuBoost],
    base_gpu: &[GpuBoost],
) -> Option<PerformanceAction> {
    let mut out = None;
    let row_height = ui.spacing().interact_size.y;
    let full_width = ui.available_width();
    ui.allocate_ui_with_layout(
        egui::Vec2::new(full_width, row_height),
        Layout::right_to_left(Align::Center),
        |ui| {
            // Right-most: Overclock preset, always visible while Custom controls are shown
            {
                let boost = CpuBoost::Overclock;
                let label = "Overclock";
                let selected = boost == current_cpu;
                let color = get_button_color(ac_power, selected);
                let style_text = if selected {
                    egui::RichText::new(label).color(theme::label_on(color))
                } else {
                    egui::RichText::new(label).italics().color(Color32::from_gray(170))
                };
                let mut btn = egui::Button::new(style_text);
                btn = btn.fill(if selected { color } else { Color32::TRANSPARENT }).stroke(
                    egui::Stroke::new(1.0, if selected { color } else { Color32::from_gray(90) }),
                );
                let response = ui.add_enabled(custom_active, btn);
                if response.clicked() && !selected {
                    out = Some(PerformanceAction::SetCpuBoost(boost));
                }
                if !custom_active {
                    response.on_hover_text("CPU Overclock preset. Activate Custom mode to apply.");
                } else {
                    response.on_hover_text(
                        "CPU Overclock (same as Synapse's CPU Overclock option, Custom mode).",
                    );
                }
            }
            // Left group: label + standard boosts
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(egui::Label::new("CPU").selectable(false));
                for boost in allowed_cpu.iter().copied() {
                    let label = format!("{:?}", boost);
                    let selected = boost == current_cpu;
                    let color = get_button_color(ac_power, selected);
                    let mut btn = egui::Button::new(
                        egui::RichText::new(&label).color(theme::label_on(color)),
                    );
                    btn = btn
                        .fill(if selected { color } else { Color32::TRANSPARENT })
                        .stroke(egui::Stroke::new(1.0, color));
                    let invalid_combo = !debug_mode
                        && disallowed_pairs.iter().any(|(c, g)| *c == boost && *g == current_gpu);
                    let is_extra = !base_cpu.contains(&boost);
                    if is_extra && !selected {
                        btn = egui::Button::new(
                            egui::RichText::new(&label).italics().color(Color32::from_gray(170)),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(egui::Stroke::new(1.0, Color32::from_gray(90)));
                    }
                    let response = ui.add_enabled(custom_active && !invalid_combo, btn);
                    if response.clicked() && !selected {
                        out = Some(PerformanceAction::SetCpuBoost(boost));
                    }
                    if !custom_active {
                        response.on_hover_text("Activate Custom mode to apply");
                    } else if invalid_combo {
                        response.on_hover_text("Combination not allowed by firmware descriptor");
                    }
                }
            });
        },
    );

    // GPU row
    ui.horizontal(|ui| {
        ui.add(egui::Label::new("GPU").selectable(false));
        for boost in allowed_gpu.iter().copied() {
            let label = format!("{:?}", boost);
            let selected = boost == current_gpu;
            let color = get_button_color(ac_power, selected);
            let mut btn =
                egui::Button::new(egui::RichText::new(&label).color(theme::label_on(color)));
            btn = btn
                .fill(if selected { color } else { Color32::TRANSPARENT })
                .stroke(egui::Stroke::new(1.0, color));
            let invalid_combo = !debug_mode
                && disallowed_pairs.iter().any(|(c, g)| *c == current_cpu && *g == boost);
            let is_extra = !base_gpu.contains(&boost);
            if is_extra && !selected {
                btn = egui::Button::new(
                    egui::RichText::new(&label).italics().color(Color32::from_gray(170)),
                )
                .fill(Color32::TRANSPARENT)
                .stroke(egui::Stroke::new(1.0, Color32::from_gray(90)));
            }
            let response = ui.add_enabled(custom_active && !invalid_combo, btn);
            if response.clicked() && !selected {
                out = Some(PerformanceAction::SetGpuBoost(boost));
            }
            if !custom_active {
                response.on_hover_text("Activate Custom mode to apply");
            } else if invalid_combo {
                response.on_hover_text("Combination not allowed by firmware descriptor");
            }
        }
    });

    out
}

// Renders the power status row at the top of the performance section
fn render_performance_header(ui: &mut egui::Ui, ac_power: bool, show_probe_button: bool) {
    ui.horizontal(|ui| {
        let (power_icon, power_color) =
            if ac_power { ("🔌", Color32::GREEN) } else { ("🔋", ORANGE_COLOR) };

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if show_probe_button {
                let active = ui
                    .ctx()
                    .data(|d| d.get_temp::<bool>("perf_hidden_show".into()).unwrap_or(false));
                let mut eye_btn = egui::Button::new(RichText::new("👁"));
                if active {
                    let highlight = theme::accent();
                    eye_btn = eye_btn.fill(highlight).stroke(egui::Stroke::new(1.0, highlight));
                } else {
                    eye_btn = eye_btn.stroke(egui::Stroke::new(1.0, Color32::from_gray(90)));
                }
                let resp = ui.add(eye_btn).on_hover_text("Show/Hide hidden modes & boosts");
                if resp.clicked() {
                    ui.ctx().data_mut(|d| d.insert_temp("perf_toggle_hidden".into(), true));
                }
            }
            ui.add(
                egui::Label::new(RichText::new(power_icon).color(power_color)).selectable(false),
            );
            ui.add(
                egui::Label::new(RichText::new(if ac_power { "AC Power" } else { "Battery" }))
                    .selectable(false),
            );
        });
    });
}

// Renders the classic performance mode selection buttons
fn render_performance_modes(
    ui: &mut egui::Ui,
    current_performance_mode: &str,
    ac_power: bool,
    available_modes: &[PerfMode],
    base_modes: &[PerfMode],
) -> PerformanceAction {
    let mut action = PerformanceAction::None;

    ui.horizontal(|ui| {
        let ordered_modes = [
            PerfMode::Battery,
            PerfMode::Silent,
            PerfMode::Balanced,
            PerfMode::Performance,
            PerfMode::Hyperboost,
        ];

        if ui.ctx().data(|d| d.get_temp::<bool>("perf_toggle_hidden".into()).unwrap_or(false)) {
            ui.ctx().data_mut(|d| d.remove::<bool>("perf_toggle_hidden".into()));
            action = PerformanceAction::ToggleHidden;
        }
        let base_vec: Vec<PerfMode> = base_modes.iter().cloned().collect();
        let showing_hidden = available_modes.iter().any(|m| !base_vec.contains(m));

        let mut rendered: Vec<PerfMode> = Vec::new();
        for mode in &ordered_modes {
            if available_modes.contains(mode) && *mode != PerfMode::Custom {
                let mode_str = format!("{:?}", mode);
                let selected = current_performance_mode == mode_str;
                let button_color = get_button_color(ac_power, selected);
                let is_hidden = showing_hidden && !base_vec.contains(mode);
                let mut btn =
                    egui::Button::new(RichText::new(&mode_str).color(if is_hidden && !selected {
                        Color32::from_gray(160)
                    } else {
                        theme::label_on(button_color)
                    }));
                btn = btn.fill(if selected { button_color } else { Color32::TRANSPARENT }).stroke(
                    egui::Stroke::new(
                        1.0,
                        if is_hidden && !selected { Color32::from_gray(90) } else { button_color },
                    ),
                );
                let response = ui.add(btn);
                if response.clicked() && !selected {
                    action = PerformanceAction::SetPerformanceMode(mode_str);
                }
                if is_hidden {
                    response.on_hover_text("Hidden / unsupported by descriptor");
                }
                rendered.push(*mode);
            }
        }
        for mode in available_modes {
            if *mode != PerfMode::Custom && !rendered.contains(mode) {
                let mode_str = format!("{:?}", mode);
                let selected = current_performance_mode == mode_str;
                let button_color = get_button_color(ac_power, selected);
                let is_hidden = showing_hidden && !base_vec.contains(mode);
                let mut btn =
                    egui::Button::new(RichText::new(&mode_str).color(if is_hidden && !selected {
                        Color32::from_gray(160)
                    } else {
                        theme::label_on(button_color)
                    }));
                btn = btn.fill(if selected { button_color } else { Color32::TRANSPARENT }).stroke(
                    egui::Stroke::new(
                        1.0,
                        if is_hidden && !selected { Color32::from_gray(90) } else { button_color },
                    ),
                );
                let response = ui.add(btn);
                if response.clicked() && !selected {
                    action = PerformanceAction::SetPerformanceMode(mode_str);
                }
                if is_hidden {
                    response.on_hover_text("Hidden / unsupported by descriptor");
                }
            }
        }

        if available_modes.contains(&PerfMode::Custom) {
            let width = ui.available_width();
            let height = ui.spacing().interact_size.y;
            ui.allocate_ui_with_layout(
                egui::Vec2::new(width, height),
                Layout::right_to_left(Align::Min),
                |ui| {
                    let custom_str = format!("{:?}", PerfMode::Custom);
                    let selected = current_performance_mode == custom_str;
                    let fill_color =
                        if selected { theme::accent_muted_fill() } else { Color32::TRANSPARENT };
                    let stroke_color =
                        if selected { theme::accent_stroke() } else { Color32::from_gray(80) };
                    let btn = egui::Button::new(
                        RichText::new(&custom_str).color(theme::label_on(fill_color)),
                    )
                    .fill(fill_color)
                    .stroke(egui::Stroke::new(1.0, stroke_color));
                    let response = ui.add(btn);
                    if response.clicked() && !selected {
                        action = PerformanceAction::SetPerformanceMode(custom_str);
                    }
                    if selected {
                        response.on_hover_text("Custom mode active");
                    } else {
                        response.on_hover_text("Switch to Custom mode");
                    }
                },
            );
        }
    });

    action
}

fn get_button_color(ac_power: bool, selected: bool) -> Color32 {
    match (ac_power, selected) {
        (true, true) => theme::accent(),
        (true, false) => theme::accent_dim(),
        (false, true) => BATTERY_SELECTED_COLOR,
        (false, false) => BATTERY_UNSELECTED_COLOR,
    }
}
