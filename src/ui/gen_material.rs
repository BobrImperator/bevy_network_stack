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
    /// The maps to generate; the others of `genai::MAPS` are skipped.
    maps: Vec<Slot>,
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
    /// `last` is the session's last model choice.
    pub fn new(albedo: PathBuf, maps: Vec<Slot>, last: Option<&Choice>) -> Self {
        Self {
            albedo,
            maps,
            picker: Picker::new(last),
        }
    }

    fn message(&self) -> String {
        let names = |slots: &mut dyn Iterator<Item = Slot>| {
            slots
                .map(|slot| file_name(&genai::map_path(&self.albedo, slot)))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let mut message = format!(
            "Generates {} from {}: one request per map, sent at once.",
            names(&mut self.maps.iter().copied()),
            file_name(&self.albedo)
        );
        let skipped = names(&mut genai::MAPS.into_iter().filter(|s| !self.maps.contains(s)));
        if !skipped.is_empty() {
            message += &format!(" Skipped, already there: {skipped}.");
        }
        message
    }
}

pub fn show(ctx: &egui::Context, dialog: &mut GenMaterial) -> End {
    dialog.picker.refresh();
    let problem = dialog.picker.problem();
    let frame = Frame::window(&ctx.global_style())
        .fill(BG_PANEL)
        .stroke(Stroke::new(1.0, STROKE))
        .corner_radius(8)
        .inner_margin(24);
    let mut end = End::Open;
    let mut generate = false;
    egui::Modal::new(egui::Id::new("gen_material"))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(WIDTH);
            ui.label(RichText::new("Generate Material").size(16.0).color(TEXT));
            ui.add_space(8.0);
            ui.add(
                egui::Label::new(RichText::new(dialog.message()).size(14.0).color(TEXT_WEAK))
                    .wrap(),
            );
            ui.add_space(12.0);
            dialog.picker.ui(ui, "gen_material");
            if let Some(text) = &problem {
                ui.add_space(8.0);
                ui.add(egui::Label::new(RichText::new(text).size(13.0).color(CHANNEL_R)).wrap());
            }
            ui.add_space(24.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if dialog_button(ui, "Generate", true, problem.is_none()).clicked() {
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
        && matches!(end, End::Open)
        && let Some(engine) = dialog.picker.engine()
    {
        let choice = engine.choice.clone();
        let job = genai::Job::material(engine, dialog.albedo.clone(), dialog.maps.clone());
        end = End::Started(job, choice);
    }
    end
}
