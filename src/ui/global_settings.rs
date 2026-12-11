//! The Global Settings dialog: the user's settings file; see
//! docs/features/user-settings.md#global-settings-dialog.

use std::path::PathBuf;

use bevy_egui::egui::{self, Align, Frame, Key, Layout, Modifiers, RichText, Stroke, TextEdit};

use super::config_dialog::dialog_button;
use super::make_material::fixed;
use crate::icons::Icon;
use crate::settings::{self, OPENAI_KEYS, OpenAiSettings};
use crate::theme::{BG_PANEL, CHANNEL_R, STROKE, TEXT, TEXT_WEAK};

const WIDTH: f32 = 560.0;

pub struct GlobalSettings {
    path: Option<PathBuf>,
    /// The file as read, or why it could not be.
    text: Result<String, String>,
    /// The field of each of `OPENAI_KEYS`.
    values: [String; 5],
    show_key: bool,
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
        let openai = text
            .as_ref()
            .ok()
            .and_then(|t| settings::parse(t).ok())
            .and_then(|s| s.providers.openai)
            .unwrap_or_default();
        let values = OPENAI_KEYS.map(|key| openai.get(key).unwrap_or("").to_owned());
        Self {
            path,
            text,
            values,
            show_key: false,
            error: None,
        }
    }

    fn openai(&self) -> OpenAiSettings {
        let value = |i: usize| Some(self.values[i].trim().to_owned()).filter(|v| !v.is_empty());
        OpenAiSettings {
            api_key: value(0),
            base_url: value(1),
            organization: value(2),
            project: value(3),
            image_model: value(4),
        }
    }

    /// The file with the edited values, or the first problem.
    fn edited(&self) -> Result<String, String> {
        let text = self.text.as_ref().map_err(Clone::clone)?;
        settings::with_openai(text, &self.openai())
    }
}

/// Label and hint of each of `OPENAI_KEYS`.
const FIELDS: [(&str, &str); 5] = [
    ("API key", "sk-..."),
    ("Base URL", settings::OPENAI_BASE_URL),
    ("Organization", "org-..."),
    ("Project", "proj_..."),
    ("Image model", settings::OPENAI_IMAGE_MODEL),
];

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
    ui.label(RichText::new("OpenAI").size(14.0).color(TEXT));
    ui.label(
        RichText::new("Any server with the OpenAI API: set its base URL.")
            .size(12.0)
            .color(TEXT_WEAK),
    );
    ui.add_space(8.0);
    let mut changed = false;
    for (i, (label, hint)) in FIELDS.into_iter().enumerate() {
        ui.horizontal(|ui| {
            fixed(ui, 120.0, RichText::new(label).size(13.0).color(TEXT));
            let secret = i == 0;
            let width = WIDTH - 128.0 - if secret { 32.0 } else { 0.0 };
            let field = TextEdit::singleline(&mut dialog.values[i])
                .desired_width(width)
                .hint_text(hint)
                .password(secret && !dialog.show_key)
                .font(egui::FontId::proportional(13.0));
            changed |= ui.add(field).changed();
            if secret {
                let (icon, tip) = if dialog.show_key {
                    (Icon::EyeOff, "Hide")
                } else {
                    (Icon::Eye, "Show")
                };
                let button = egui::Button::image(icon.image(16.0, TEXT_WEAK)).frame(false);
                if ui.add(button).on_hover_text(tip).clicked() {
                    dialog.show_key = !dialog.show_key;
                }
            }
        });
        ui.add_space(4.0);
    }
    if changed {
        dialog.error = None;
    }
    if std::env::var(settings::OPENAI_KEY_VAR).is_ok_and(|v| !v.is_empty()) {
        ui.add_space(4.0);
        ui.label(
            RichText::new(format!(
                "{} is set and is used instead of the key here.",
                settings::OPENAI_KEY_VAR
            ))
            .size(12.0)
            .color(TEXT_WEAK),
        );
    }
}
