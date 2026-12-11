//! The Generate Texture dialog; see docs/features/genai.md#texture.

use std::path::{Path, PathBuf};

use bevy_egui::egui::{self, Align, Frame, Key, Layout, Modifiers, RichText, Stroke, TextEdit};

use super::config_dialog::dialog_button;
use super::genai_pick::Picker;
use super::make_material::fixed;
use crate::genai::{self, Choice};
use crate::theme::{BG_PANEL, CHANNEL_R, STROKE, TEXT, TEXT_WEAK};

const WIDTH: f32 = 560.0;

pub struct GenTexture {
    /// The folder the texture is written to.
    pub dir: PathBuf,
    name: String,
    prompt: String,
    picker: Picker,
    focused: bool,
}

/// How the dialog ends this frame.
pub enum End {
    Open,
    Cancel,
    /// Generating in the background, with the choice it was made with.
    Started(crate::genai::Job, Choice),
}

impl GenTexture {
    /// `last` is the session's last model choice.
    pub fn new(dir: PathBuf, last: Option<&Choice>) -> Self {
        Self {
            dir,
            name: String::new(),
            prompt: genai::TEXTURE_PROMPT.into(),
            picker: Picker::new(last),
            focused: false,
        }
    }

    fn path(&self) -> PathBuf {
        genai::texture_path(&self.dir, &self.name)
    }

    /// The first reason Generate is disabled, as the dialog shows it; `pending` are the files
    /// requests still running write.
    fn problem(&self, pending: &[PathBuf]) -> Option<String> {
        if let Some(p) = genai::name_problem(&self.name) {
            return Some(p);
        }
        let path = self.path();
        if path.exists() {
            return Some(format!("{}.png already exists", self.name));
        }
        if pending.contains(&path) {
            return Some(format!("{}.png is being generated", self.name));
        }
        if let Some(p) = genai::prompt_problem(&self.prompt) {
            return Some(p);
        }
        self.picker.problem()
    }

    fn start(&self) -> Option<(genai::Job, Choice)> {
        let engine = self.picker.engine()?;
        let choice = engine.choice.clone();
        Some((
            genai::Job::texture(engine, self.prompt.clone(), self.path()),
            choice,
        ))
    }
}

pub fn show(
    ctx: &egui::Context,
    dialog: &mut GenTexture,
    input: &Path,
    pending: &[PathBuf],
) -> End {
    dialog.picker.refresh();
    let problem = dialog.problem(pending);
    // Taken before the prompt field sees it, so it does not add a new line.
    let shortcut = ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter));
    let frame = Frame::window(&ctx.global_style())
        .fill(BG_PANEL)
        .stroke(Stroke::new(1.0, STROKE))
        .corner_radius(8)
        .inner_margin(24);
    let mut generate = shortcut && problem.is_none();
    let mut end = End::Open;
    egui::Modal::new(egui::Id::new("gen_texture"))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(WIDTH);
            ui.label(RichText::new("Generate Texture").size(16.0).color(TEXT));
            ui.add_space(12.0);
            fields(ui, dialog, input);
            ui.add_space(8.0);
            if let Some(text) = &problem {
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
    // A click outside does nothing, so a stray click loses no prompt.
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        end = End::Cancel;
    }
    if generate
        && matches!(end, End::Open)
        && let Some((job, choice)) = dialog.start()
    {
        end = End::Started(job, choice);
    }
    end
}

fn fields(ui: &mut egui::Ui, dialog: &mut GenTexture, input: &Path) {
    let label = |text: &str| RichText::new(text).size(13.0).color(TEXT);
    ui.horizontal(|ui| {
        fixed(ui, 96.0, label("Name"));
        let name = ui.add(
            TextEdit::singleline(&mut dialog.name)
                .desired_width(WIDTH - 150.0)
                .hint_text("rock_albedo")
                .font(egui::FontId::proportional(13.0)),
        );
        if !std::mem::replace(&mut dialog.focused, true) {
            name.request_focus();
        }
        ui.label(RichText::new(".png").size(13.0).color(TEXT_WEAK));
    });
    if !dialog.name.is_empty() {
        let path = dialog.path();
        let shown = path
            .strip_prefix(input)
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|_| path.display().to_string());
        ui.horizontal(|ui| {
            ui.add_space(104.0);
            ui.add(egui::Label::new(RichText::new(shown).size(12.0).color(TEXT_WEAK)).truncate());
        });
    }
    ui.add_space(8.0);
    dialog.picker.ui(ui, "gen_texture");
    ui.add_space(12.0);
    ui.label(label("Prompt"));
    ui.add_space(4.0);
    egui::ScrollArea::vertical()
        .max_height(160.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.add(
                TextEdit::multiline(&mut dialog.prompt)
                    .desired_width(f32::INFINITY)
                    .desired_rows(8)
                    .font(egui::FontId::proportional(13.0)),
            );
        });
}
