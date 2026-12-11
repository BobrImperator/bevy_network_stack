//! The Generate Texture dialog; see docs/features/genai.md#texture.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bevy_egui::egui::{self, Align, Frame, Key, Layout, Modifiers, RichText, Stroke, TextEdit};

use super::config_dialog::dialog_button;
use super::make_material::fixed;
use crate::genai;
use crate::settings::{self, OpenAi};
use crate::theme::{BG_PANEL, CHANNEL_R, STROKE, TEXT, TEXT_WEAK};

const WIDTH: f32 = 560.0;
/// How often the settings file is read again while the dialog is open.
const SETTINGS_EVERY: Duration = Duration::from_secs(1);

/// A request's answer, filled in by its thread.
type Answer = Arc<Mutex<Option<Result<Vec<u8>, String>>>>;

pub struct GenTexture {
    /// The folder the texture is written to.
    pub dir: PathBuf,
    name: String,
    prompt: String,
    /// OpenAI as the settings give it, or why not, read at `read_at`.
    openai: Result<OpenAi, String>,
    read_at: Instant,
    /// The last request's failure.
    error: Option<String>,
    /// The request in flight: its answer once it has one.
    job: Option<Answer>,
    focused: bool,
}

/// How the dialog ends this frame.
pub enum End {
    Open,
    Cancel,
    /// The texture was written to this path.
    Done(PathBuf),
}

impl GenTexture {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            name: String::new(),
            prompt: genai::TEXTURE_PROMPT.into(),
            openai: read_openai(),
            read_at: Instant::now(),
            error: None,
            job: None,
            focused: false,
        }
    }

    fn path(&self) -> PathBuf {
        genai::texture_path(&self.dir, &self.name)
    }

    /// The first reason Generate is disabled, as the dialog shows it.
    fn problem(&self) -> Option<String> {
        if let Some(p) = genai::name_problem(&self.name) {
            return Some(p);
        }
        if self.path().exists() {
            return Some(format!("{}.png already exists", self.name));
        }
        if let Some(p) = genai::prompt_problem(&self.prompt) {
            return Some(p);
        }
        self.openai.as_ref().err().cloned()
    }

    fn start(&mut self) {
        let Ok(openai) = self.openai.clone() else {
            return;
        };
        let prompt = self.prompt.clone();
        let job: Answer = Arc::new(Mutex::new(None));
        let answer = Arc::clone(&job);
        std::thread::spawn(move || {
            let result = genai::generate_texture(&openai, &prompt);
            if let Ok(mut slot) = answer.lock() {
                *slot = Some(result);
            }
        });
        self.job = Some(job);
        self.error = None;
    }

    /// The finished request's result, written to disk.
    fn poll(&mut self) -> Option<Result<PathBuf, String>> {
        let job = self.job.as_ref()?;
        let answer = match job.lock() {
            Ok(mut slot) => slot.take()?,
            Err(_) => Err("The request stopped without an answer".into()),
        };
        let result = match answer {
            Err(e) => Err(e),
            Ok(bytes) => {
                let path = self.path();
                genai::write_new(&path, &bytes).map(|()| path)
            }
        };
        self.job = None;
        Some(result)
    }
}

fn read_openai() -> Result<OpenAi, String> {
    let settings = settings::load().map_err(|e| e.to_string())?;
    settings.openai().ok_or_else(|| {
        let at = settings::path()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "the user settings".into());
        format!(
            "No OpenAI API key: set api_key under [providers.openai] in {at}, or {}",
            settings::OPENAI_KEY_VAR
        )
    })
}

pub fn show(ctx: &egui::Context, dialog: &mut GenTexture, input: &Path) -> End {
    match dialog.poll() {
        Some(Ok(path)) => return End::Done(path),
        Some(Err(e)) => dialog.error = Some(e),
        None => {}
    }
    let busy = dialog.job.is_some();
    if busy {
        ctx.request_repaint_after(Duration::from_millis(100));
    } else if dialog.read_at.elapsed() >= SETTINGS_EVERY {
        dialog.openai = read_openai();
        dialog.read_at = Instant::now();
    }
    let problem = dialog.problem();
    // Taken before the prompt field sees it, so it does not add a new line.
    let shortcut = ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter));
    let frame = Frame::window(&ctx.global_style())
        .fill(BG_PANEL)
        .stroke(Stroke::new(1.0, STROKE))
        .corner_radius(8)
        .inner_margin(24);
    let mut generate = shortcut && !busy && problem.is_none();
    let mut end = End::Open;
    egui::Modal::new(egui::Id::new("gen_texture"))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(WIDTH);
            ui.label(RichText::new("Generate Texture").size(16.0).color(TEXT));
            ui.add_space(12.0);
            ui.add_enabled_ui(!busy, |ui| fields(ui, dialog, input));
            ui.add_space(8.0);
            if busy {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Generating…").size(13.0).color(TEXT_WEAK));
                });
            } else if let Some(text) = dialog.error.as_ref().or(problem.as_ref()) {
                ui.add(egui::Label::new(RichText::new(text).size(13.0).color(CHANNEL_R)).wrap());
            }
            ui.add_space(24.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let enabled = !busy && problem.is_none();
                if dialog_button(ui, "Generate", true, enabled).clicked() {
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
    if generate && matches!(end, End::Open) {
        dialog.start();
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
