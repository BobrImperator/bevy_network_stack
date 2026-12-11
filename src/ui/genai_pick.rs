//! The model picker of the GenAI dialogs; see docs/features/genai.md#model-picker.

use std::time::{Duration, Instant};

use bevy_egui::egui::{self, ComboBox, RichText};

use super::make_material::fixed;
use crate::genai::{Choice, Credentials, Engine, Provider};
use crate::settings;
use crate::theme::TEXT;

/// How often the settings file is read again while a dialog is open.
const SETTINGS_EVERY: Duration = Duration::from_secs(1);

pub struct Picker {
    /// The configured providers, or why the settings cannot be read.
    configured: Result<Vec<Credentials>, String>,
    read_at: Instant,
    choice: Option<Choice>,
}

/// The configured providers, OpenAI first.
fn read() -> Result<Vec<Credentials>, String> {
    let settings = settings::load().map_err(|e| e.to_string())?;
    Ok(settings
        .openai()
        .map(Credentials::OpenAi)
        .into_iter()
        .chain(settings.gemini().map(Credentials::Gemini))
        .collect())
}

impl Picker {
    /// Starts at `last`, the session's last choice, when its provider is configured.
    pub fn new(last: Option<&Choice>) -> Self {
        let mut picker = Self {
            configured: read(),
            read_at: Instant::now(),
            choice: last.cloned(),
        };
        picker.settle();
        picker
    }

    fn credentials(&self, provider: Provider) -> Option<&Credentials> {
        self.configured
            .as_ref()
            .ok()?
            .iter()
            .find(|c| c.provider() == provider)
    }

    /// Moves a choice without a configured provider to the first configured one's default.
    fn settle(&mut self) {
        if self
            .choice
            .as_ref()
            .is_some_and(|c| self.credentials(c.provider).is_some())
        {
            return;
        }
        let first = self.configured.as_ref().ok().and_then(|c| c.first());
        self.choice = first.map(|c| Choice::new(c.provider(), c.image_model()));
    }

    /// Reads the settings again when it is time.
    pub fn refresh(&mut self) {
        if self.read_at.elapsed() >= SETTINGS_EVERY {
            self.configured = read();
            self.read_at = Instant::now();
            self.settle();
        }
    }

    /// Why nothing can be generated, or `None`.
    pub fn problem(&self) -> Option<String> {
        match &self.configured {
            Err(e) => Some(e.clone()),
            Ok(c) if c.is_empty() => Some(format!(
                "No API key: set one in Edit → Global Settings…, or {} / {}",
                settings::OPENAI_KEY_VAR,
                settings::GEMINI_KEY_VAR
            )),
            Ok(_) => None,
        }
    }

    /// What to generate with, once a provider is configured.
    pub fn engine(&self) -> Option<Engine> {
        let choice = self.choice.clone()?;
        let credentials = self.credentials(choice.provider)?.clone();
        Some(Engine {
            credentials,
            choice,
        })
    }

    /// The Model and Quality rows.
    pub fn ui(&mut self, ui: &mut egui::Ui, id: &str) {
        let label = |text: &str| RichText::new(text).size(13.0).color(TEXT);
        let shown = |c: &Choice| format!("{} · {}", c.provider.name(), c.model);
        let mut chosen = self.choice.clone();
        ui.horizontal(|ui| {
            fixed(ui, 96.0, label("Model"));
            ComboBox::from_id_salt((id, "model"))
                .width(320.0)
                .selected_text(chosen.as_ref().map(shown).unwrap_or_else(|| "None".into()))
                .show_ui(ui, |ui| {
                    for provider in Provider::ALL {
                        let configured = self.credentials(provider);
                        let mut models: Vec<&str> = provider.models().to_vec();
                        if let Some(own) = configured.map(Credentials::image_model)
                            && !models.contains(&own)
                        {
                            models.push(own);
                        }
                        for model in models {
                            let entry = Choice::new(provider, model);
                            let selected = chosen
                                .as_ref()
                                .is_some_and(|c| c.provider == provider && c.model == model);
                            let response = ui.add_enabled(
                                configured.is_some(),
                                egui::Button::selectable(selected, shown(&entry)),
                            );
                            let response = response.on_disabled_hover_text("No API key");
                            if response.clicked() && !selected {
                                // Another provider has other qualities.
                                chosen = Some(match &chosen {
                                    Some(c) if c.provider == provider => Choice {
                                        model: model.to_owned(),
                                        ..c.clone()
                                    },
                                    _ => entry,
                                });
                            }
                        }
                    }
                });
        });
        ui.add_space(4.0);
        if let Some(choice) = &mut chosen {
            let provider = choice.provider;
            ui.horizontal(|ui| {
                fixed(ui, 96.0, label(provider.quality_label()));
                ComboBox::from_id_salt((id, "quality"))
                    .width(120.0)
                    .selected_text(choice.quality.as_str())
                    .show_ui(ui, |ui| {
                        for &quality in provider.qualities() {
                            if ui
                                .selectable_label(choice.quality == quality, quality)
                                .clicked()
                            {
                                choice.quality = quality.to_owned();
                            }
                        }
                    });
            });
        }
        self.choice = chosen;
    }
}
