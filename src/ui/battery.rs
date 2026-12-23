use eframe::egui::{self, Align, Layout, RichText};
use librazer::command::{BATTERY_LIMIT_MAX, BATTERY_LIMIT_MIN};

// Battery UI actions
#[derive(Debug, Clone, PartialEq)]
pub enum BatteryAction {
    // No action
    None,
    // Toggle battery care (Battery Health Optimizer on/off)
    ToggleBatteryCare,
    // Change the charge limit (percent, 50..=80 in steps of 5)
    SetLimit(u8),
}

pub fn render_battery_section(
    ui: &mut egui::Ui,
    battery_care: &mut bool,
    limit: &mut u8,
    ghelper_layout: bool,
) -> BatteryAction {
    if ghelper_layout {
        return render_battery_ghelper(ui, battery_care, limit);
    }

    let mut action = BatteryAction::None;

    crate::theme::card(ui, |ui| {
        let title = if *battery_care {
            format!("\u{1f50b} Battery  \u{b7}  Limit {}%", *limit)
        } else {
            "\u{1f50b} Battery  \u{b7}  Charges to 100%".to_string()
        };
        crate::theme::collapsing(ui, "battery_card", crate::theme::section_title(&title), true, |ui| {
            ui.horizontal(|ui| {
                if crate::theme::toggle(ui, battery_care, "Battery Health Optimizer").clicked() {
                    action = BatteryAction::ToggleBatteryCare;
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_enabled_ui(*battery_care, |ui| {
                        egui::ComboBox::from_id_salt("battery_limit_combo")
                            .selected_text(format!("Limit {}%", *limit))
                            .show_ui(ui, |ui| {
                                let mut pct = BATTERY_LIMIT_MIN;
                                while pct <= BATTERY_LIMIT_MAX {
                                    if ui
                                        .selectable_value(limit, pct, format!("{}%", pct))
                                        .changed()
                                    {
                                        action = BatteryAction::SetLimit(pct);
                                    }
                                    pct += 5;
                                }
                            });
                    });
                });
            });

            render_battery_status(ui, *battery_care, *limit);
        });
    });

    action
}

/// G-Helper-style battery charge limit strip: inline header + toggle + direct 50–80% slider.
fn render_battery_ghelper(
    ui: &mut egui::Ui,
    battery_care: &mut bool,
    limit: &mut u8,
) -> BatteryAction {
    let mut action = BatteryAction::None;

    crate::theme::card(ui, |ui| {
        ui.horizontal(|ui| {
            let badge = if *battery_care {
                format!("{}%", *limit)
            } else {
                "100% (Off)".to_string()
            };
            ui.add(
                egui::Label::new(
                    RichText::new("\u{1f50b}").size(15.0).color(crate::theme::accent_stroke()),
                )
                .selectable(false),
            );
            ui.add(
                egui::Label::new(
                    RichText::new("Battery Charge Limit:")
                        .strong()
                        .size(14.5)
                        .color(crate::theme::text()),
                )
                .selectable(false),
            );
            ui.add(
                egui::Label::new(
                    RichText::new(badge).strong().size(14.0).color(crate::theme::accent_stroke()),
                )
                .selectable(false),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if crate::theme::toggle(ui, battery_care, "").clicked() {
                    action = BatteryAction::ToggleBatteryCare;
                }
            });
        });

        ui.add_space(4.0);
        ui.add_enabled_ui(*battery_care, |ui| {
            let mut val = *limit;
            ui.spacing_mut().slider_width = (ui.available_width() - 56.0).max(120.0);
            let resp = ui.add(
                egui::Slider::new(&mut val, BATTERY_LIMIT_MIN..=BATTERY_LIMIT_MAX)
                    .step_by(5.0)
                    .suffix("%"),
            );
            if val != *limit {
                *limit = val;
            }
            if resp.drag_stopped() || (resp.changed() && !resp.dragged()) {
                action = BatteryAction::SetLimit(*limit);
            }
        });
    });

    action
}

fn render_battery_status(ui: &mut egui::Ui, battery_care_enabled: bool, limit: u8) {
    ui.horizontal(|ui| {
        let status_text = if battery_care_enabled {
            format!("Active: charging stops at {}%", limit)
        } else {
            "Disabled: charges to 100%".to_string()
        };
        ui.add(egui::Label::new(RichText::new(status_text)).selectable(false));
    });
}
