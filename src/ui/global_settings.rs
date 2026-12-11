//! The Global Settings dialog: the user's settings file; see
//! docs/features/user-settings.md#global-settings-dialog.

use std::path::PathBuf;

use bevy_egui::egui::{self, Align, Frame, Key, Layout, Modifiers, RichText, Stroke, TextEdit};

use super::config_dialog::dialog_button;
use super::make_material::fixed;
use crate::icons::Icon;
use crate::settings;
use crate::theme::{BG_PANEL, CHANNEL_R, STROKE, TEXT, TEXT_WEAK};

const WIDTH: f32 = 560.0;

/// One provider's fields.
struct Section {
    title: &'static str,
    note: Option<&'static str>,
    /// Its table under `[providers]`.
    table: &'static str,
    env_var: &'static str,
    /// Key, label and hint of each field; the first is the secret key.
    fields: &'static [(&'static str, &'static str, &'static str)],
    values: Vec<String>,
    show_key: bool,
}

const OPENAI_FIELDS: [(&str, &str, &str); 5] = [
    ("api_key", "API key", "sk-..."),
    ("base_url", "Base URL", settings::OPENAI_BASE_URL),
    ("organization", "Organization", "org-..."),
    ("project", "Project", "proj_..."),
    ("image_model", "Image model", settings::OPENAI_IMAGE_MODEL),
];

const GEMINI_FIELDS: [(&str, &str, &str); 3] = [
    ("api_key", "API key", "..."),
    ("base_url", "Base URL", settings::GEMINI_BASE_URL),
    ("image_model", "Image model", settings::GEMINI_IMAGE_MODEL),
];

pub struct GlobalSettings {
    path: Option<PathBuf>,
    /// The file as read, or why it could not be.
    text: Result<String, String>,
    sections: [Section; 2],
    /// The last save's failure.
    error: Option<String>,
}

pub enum End {
    Open,
    Close,
    Saved,
}

impl GlobalSettings {
    pub fn open() -> Self {
        let path = settings::path();
        let text = match &path {
            None => Err("No home directory for the settings file".to_owned()),
            Some(path) => match std::fs::read_to_string(path) {
                Ok(text) => settings::parse(&text)
                    .map(|_| text)
                    .map_err(|e| format!("{}: {e}", path.display())),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
                Err(e) => Err(format!("{}: {e}", path.display())),
            },
        };
        let read = text
            .as_ref()
            .ok()
            .and_then(|t| settings::parse(t).ok())
            .unwrap_or_default();
        let openai = read.providers.openai.unwrap_or_default();
        let gemini = read.providers.gemini.unwrap_or_default();
        let values = |fields: &[(&str, &str, &str)], get: &dyn Fn(&str) -> Option<String>| {
            fields
                .iter()
                .map(|(key, _, _)| get(key).unwrap_or_default())
                .collect()
        };
        let sections = [
            Section {
                title: "OpenAI",
                note: Some("Any server with the OpenAI API: set its base URL."),
                table: "openai",
                env_var: settings::OPENAI_KEY_VAR,
                fields: &OPENAI_FIELDS,
                values: values(&OPENAI_FIELDS, &|k| openai.get(k).map(str::to_owned)),
                show_key: false,
            },
            Section {
                title: "Gemini (Nano Banana)",
                note: None,
                table: "gemini",
                env_var: settings::GEMINI_KEY_VAR,
                fields: &GEMINI_FIELDS,
                values: values(&GEMINI_FIELDS, &|k| gemini.get(k).map(str::to_owned)),
                show_key: false,
            },
        ];
        Self {
            path,
            text,
            sections,
            error: None,
        }
    }

    /// The file with the edited values, or the first problem.
    fn edited(&self) -> Result<String, String> {
        let mut text = self.text.clone()?;
        for section in &self.sections {
            let values: Vec<(&str, Option<&str>)> = section
                .fields
                .iter()
                .zip(&section.values)
                .map(|((key, _, _), value)| (*key, Some(value.trim())))
                .collect();
            text = settings::with_provider(&text, section.table, &values)?;
        }
        Ok(text)
    }
}

pub fn show(ctx: &egui::Context, dialog: &mut GlobalSettings) -> End {
    let frame = Frame::window(&ctx.global_style())
        .fill(BG_PANEL)
        .stroke(Stroke::new(1.0, STROKE))
        .corner_radius(8)
        .inner_margin(24);
    let edited = dialog.edited();
    let readable = dialog.text.is_ok();
    let save_key =
        readable && edited.is_ok() && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S));
    let mut end = End::Open;
    let mut save = save_key;
    egui::Modal::new(egui::Id::new("global_settings"))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(WIDTH);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Global Settings").size(16.0).color(TEXT));
                if let Some(path) = &dialog.path {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(path.display().to_string())
                                    .size(13.0)
                                    .color(TEXT_WEAK),
                            )
                            .truncate(),
                        );
                    });
                }
            });
            ui.add_space(12.0);
            if let Err(e) = &dialog.text {
                ui.add(egui::Label::new(RichText::new(e).size(14.0).color(CHANNEL_R)).wrap());
                ui.add_space(24.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if dialog_button(ui, "Close", false, true).clicked() {
                        end = End::Close;
                    }
                });
                return;
            }
            fields(ui, dialog);
            ui.add_space(8.0);
            let problem = dialog.error.clone().or(edited.as_ref().err().cloned());
            if let Some(problem) = problem {
                ui.add(egui::Label::new(RichText::new(problem).size(13.0).color(CHANNEL_R)).wrap());
            }
            ui.add_space(24.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if dialog_button(ui, "Save", true, edited.is_ok()).clicked() {
                    save = true;
                }
                if dialog_button(ui, "Cancel", false, true).clicked() {
                    end = End::Close;
                }
            });
        });
    // A click outside does nothing, so a stray click loses no edits.
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        end = End::Close;
    }
    if save
        && matches!(end, End::Open)
        && let (Ok(text), Some(path)) = (&edited, &dialog.path)
    {
        match settings::write(path, text) {
            Ok(()) => end = End::Saved,
            Err(e) => dialog.error = Some(format!("Save failed: {e}")),
        }
    }
    end
}

fn fields(ui: &mut egui::Ui, dialog: &mut GlobalSettings) {
    let mut changed = false;
    egui::ScrollArea::vertical()
        .max_height(ui.ctx().content_rect().height() - 260.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for (n, section) in dialog.sections.iter_mut().enumerate() {
                if n > 0 {
                    ui.add_space(16.0);
                }
                changed |= section_fields(ui, section);
            }
        });
    if changed {
        dialog.error = None;
    }
}

/// A provider's fields; returns whether one changed.
fn section_fields(ui: &mut egui::Ui, section: &mut Section) -> bool {
    ui.label(RichText::new(section.title).size(14.0).color(TEXT));
    if let Some(note) = section.note {
        ui.label(RichText::new(note).size(12.0).color(TEXT_WEAK));
    }
    ui.add_space(8.0);
    let mut changed = false;
    for (i, (_, label, hint)) in section.fields.iter().enumerate() {
        ui.horizontal(|ui| {
            fixed(ui, 120.0, RichText::new(*label).size(13.0).color(TEXT));
            let secret = i == 0;
            let width = WIDTH - 128.0 - if secret { 32.0 } else { 0.0 };
            let field = TextEdit::singleline(&mut section.values[i])
                .desired_width(width)
                .hint_text(*hint)
                .password(secret && !section.show_key)
                .font(egui::FontId::proportional(13.0));
            changed |= ui.add(field).changed();
            if secret {
                let (icon, tip) = if section.show_key {
                    (Icon::EyeOff, "Hide")
                } else {
                    (Icon::Eye, "Show")
                };
                let button = egui::Button::image(icon.image(16.0, TEXT_WEAK)).frame(false);
                if ui.add(button).on_hover_text(tip).clicked() {
                    section.show_key = !section.show_key;
                }
            }
        });
        ui.add_space(4.0);
    }
    if std::env::var(section.env_var).is_ok_and(|v| !v.is_empty()) {
        ui.add_space(4.0);
        ui.label(
            RichText::new(format!(
                "{} is set and is used instead of the key here.",
                section.env_var
            ))
            .size(12.0)
            .color(TEXT_WEAK),
        );
    }
    changed
}
