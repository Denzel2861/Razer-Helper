//! G-Helper-inspired compact UI widgets (tile buttons, inline telemetry headers).
//!
//! All colors derive from `crate::theme::*` so every CPUnity skin, earned world (Gold, Void,
//! Underworld, Platinum), and custom accent color works seamlessly in G-Helper Compact mode.

use crate::theme;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, RichText, Sense, Stroke,
    StrokeKind, Vec2,
};

/// Draws G-Helper's signature section header row:
/// `[icon] Title: ActiveBadge` on the left, optional live telemetry right-aligned on the same line.
pub fn section_header(
    ui: &mut egui::Ui,
    icon: &str,
    title: &str,
    active: Option<&str>,
    right_telemetry: Option<&str>,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.add(
            egui::Label::new(
                RichText::new(icon).size(15.0).color(theme::accent_stroke()),
            )
            .selectable(false),
        );
        ui.add(
            egui::Label::new(RichText::new(title).strong().size(14.5).color(theme::text()))
                .selectable(false),
        );
        if let Some(badge) = active {
            ui.add(
                egui::Label::new(
                    RichText::new(badge).strong().size(14.0).color(theme::accent_stroke()),
                )
                .selectable(false),
            );
        }
        if let Some(telemetry) = right_telemetry {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(telemetry).size(12.5).color(theme::text_dim()),
                    )
                    .selectable(false),
                );
            });
        }
    });
}

/// Draws a G-Helper-style square-ish tile button with an icon above the label and a crisp
/// 2px accent border + subtle tinted fill when selected.
#[allow(clippy::too_many_arguments)]
pub fn tile_button(
    ui: &mut egui::Ui,
    size: Vec2,
    icon: &str,
    label: &str,
    sublabel: Option<&str>,
    selected: bool,
    accent: Color32,
    dimmed: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let base_fill = theme::surface_2();
        let fill = if selected {
            theme::mix(base_fill, accent, 0.20)
        } else if hovered {
            theme::mix(base_fill, theme::text(), 0.08)
        } else {
            base_fill
        };
        let (stroke_w, stroke_col) = if selected {
            (2.0, theme::mix(accent, Color32::WHITE, 0.22))
        } else if hovered {
            (1.2, theme::border_light())
        } else {
            (1.0, theme::border())
        };

        let radius = CornerRadius::same(7);
        let painter = ui.painter();
        painter.rect(rect, radius, fill, Stroke::new(stroke_w, stroke_col), StrokeKind::Inside);

        let fg = if selected {
            theme::text()
        } else if dimmed {
            theme::text_dim().gamma_multiply(0.75)
        } else {
            theme::mix(theme::text(), theme::text_dim(), 0.25)
        };
        let icon_col = if selected { theme::mix(accent, Color32::WHITE, 0.35) } else { fg };

        let has_sub = sublabel.is_some();
        let icon_y = if has_sub { rect.top() + rect.height() * 0.27 } else { rect.top() + rect.height() * 0.34 };
        let label_y = if has_sub { rect.top() + rect.height() * 0.60 } else { rect.top() + rect.height() * 0.72 };

        painter.text(
            egui::pos2(rect.center().x, icon_y),
            Align2::CENTER_CENTER,
            icon,
            FontId::proportional(17.0),
            icon_col,
        );
        painter.text(
            egui::pos2(rect.center().x, label_y),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(12.5),
            fg,
        );
        if let Some(sub) = sublabel {
            painter.text(
                egui::pos2(rect.center().x, rect.top() + rect.height() * 0.84),
                Align2::CENTER_CENTER,
                sub,
                FontId::proportional(10.0),
                theme::text_dim(),
            );
        }
    }
    response
}

/// Compact pill button used for named custom modes and quick actions in G-Helper Compact mode.
pub fn compact_chip(
    ui: &mut egui::Ui,
    label: &str,
    selected: bool,
    accent: Color32,
) -> egui::Response {
    let fill = if selected {
        theme::mix(theme::surface_2(), accent, 0.28)
    } else {
        theme::surface_2()
    };
    let stroke = if selected {
        Stroke::new(1.5, theme::mix(accent, Color32::WHITE, 0.25))
    } else {
        Stroke::new(1.0, theme::border())
    };
    let fg = if selected { theme::text() } else { theme::text_dim() };
    ui.add(
        egui::Button::new(RichText::new(label).size(12.5).color(fg))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(6)),
    )
}
