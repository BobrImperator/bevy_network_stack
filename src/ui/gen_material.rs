//! The Generate Material dialog: which maps of an albedo to generate, and with what; see
//! docs/features/genai.md#confirmation.

use std::path::PathBuf;

use bevy_egui::egui::{self, Align, Frame, Key, Layout, RichText, Stroke};

use super::config_dialog::dialog_button;
use super::genai_pick::Picker;
use crate::genai::{self, Choice};
use crate::material::Slot;
use crate::theme::{BG_PANEL, CHANNEL_R, STROKE, TEXT, TEXT_WEAK};

const WIDTH: f32 = 560.0;

pub struct GenMaterial {
    albedo: PathBuf,
    /// Each of `genai::MAPS`: whether it is checked, and why it is skipped.
    maps: Vec<(Slot, bool, Option<&'static str>)>,
    picker: Picker,
}

pub enum End {
    Open,
    Cancel,
    /// Generating in the background, with the choice it was made with.
    Started(genai::Job, Choice),
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

impl GenMaterial {
    /// `skipped` are the maps already there or being generated, with why; `last` is the
    /// session's last model choice.
    pub fn new(albedo: PathBuf, skipped: &[(Slot, &'static str)], last: Option<&Choice>) -> Self {
        let maps = genai::MAPS
            .into_iter()
            .map(|slot| {
                let why = skipped.iter().find(|(s, _)| *s == slot).map(|(_, w)| *w);
                (slot, why.is_none() && genai::checked_first(slot), why)
            })
            .collect();
        Self {
            albedo,
            maps,
            picker: Picker::new(last),
        }
    }

    fn checked(&self) -> Vec<Slot> {
        self.maps
            .iter()
            .filter(|(_, on, why)| *on && why.is_none())
            .map(|(slot, _, _)| *slot)
            .collect()
    }

    /// One checkbox per map.
    fn map_rows(&mut self, ui: &mut egui::Ui) {
        for (slot, on, why) in &mut self.maps {
            ui.horizontal(|ui| {
                ui.add_enabled_ui(why.is_none(), |ui| {
                    fixed(ui, 140.0, |ui| {
                        ui.checkbox(on, RichText::new(slot.label()).size(13.0).color(TEXT))
                    });
                });
                let file = file_name(&genai::map_path(&self.albedo, *slot));
                fixed(ui, 180.0, |ui| {
                    ui.label(RichText::new(file).size(13.0).color(TEXT_WEAK))
                });
                if let Some(why) = why {
                    ui.label(RichText::new(*why).size(13.0).color(TEXT_WEAK));
                }
            });
        }
    }
}

/// `add` in `width`, left-aligned.
fn fixed<R>(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.allocate_ui_with_layout(
        egui::vec2(width, 20.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_width(width);
            add(ui)
        },
    )
    .inner
}

pub fn show(ctx: &egui::Context, dialog: &mut GenMaterial) -> End {
    dialog.picker.refresh();
    let frame = Frame::window(&ctx.global_style())
        .fill(BG_PANEL)
        .stroke(Stroke::new(1.0, STROKE))
        .corner_radius(8)
        .inner_margin(24);
    let mut end = End::Open;
    let mut generate = false;
    let mut ready = false;
    egui::Modal::new(egui::Id::new("gen_material"))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(WIDTH);
            ui.label(RichText::new("Generate Material").size(16.0).color(TEXT));
            ui.add_space(8.0);
            let message = format!(
                "From {}, one request per map, sent at once.",
                file_name(&dialog.albedo)
            );
            ui.add(egui::Label::new(RichText::new(message).size(14.0).color(TEXT_WEAK)).wrap());
            ui.add_space(8.0);
            dialog.map_rows(ui);
            ui.add_space(12.0);
            dialog.picker.ui(ui, "gen_material");
            let problem = if dialog.checked().is_empty() {
                Some("Check a map to generate".to_owned())
            } else {
                dialog.picker.problem()
            };
            ready = problem.is_none();
            if let Some(text) = &problem {
                ui.add_space(8.0);
                ui.add(egui::Label::new(RichText::new(text).size(13.0).color(CHANNEL_R)).wrap());
            }
            ui.add_space(24.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if dialog_button(ui, "Generate", true, ready).clicked() {
                    generate = true;
                }
                if dialog_button(ui, "Cancel", false, true).clicked() {
                    end = End::Cancel;
                }
            });
        });
    // A click outside does nothing.
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        end = End::Cancel;
    }
    if generate
        && ready
        && matches!(end, End::Open)
        && let Some(engine) = dialog.picker.engine()
    {
        let choice = engine.choice.clone();
        let job = genai::Job::material(engine, dialog.albedo.clone(), dialog.checked());
        end = End::Started(job, choice);
    }
    end
}
