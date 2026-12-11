//! A model's assigned materials and the preview's gradient tint: the Parameters tab's Materials
//! section and what the 3D view draws; see docs/features/models.md#parameters-tab and
//! docs/features/models.md#preview.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bevy_egui::egui::{self, RichText, Ui};

use super::material_edit::{convention, fixed, textures};
use super::{icon_button, prop_row_colored, prop_section, set_color};
use crate::amod;
use crate::gradient::{CellGrid, Gradients};
use crate::icons::Icon;
use crate::material::{Slot, Source, TextureIds};
use crate::model::ModelGeometry;
use crate::preview3d::{ModelLook, ModelMaterialWant, ModelMaterials};
use crate::texture::{Image, linear_to_srgb, srgb_to_linear};
use crate::theme::{TEXT, TEXT_WEAK};

/// Most pixels on a tinted texture's longer side, as the material preview.
const MAX_SIDE: u32 = 2048;

/// A gradient to tint with: its file and index there.
pub type Tint = (PathBuf, usize);

/// What the pickers offer, listed when the model is inspected.
#[derive(Default)]
pub struct Choices {
    /// Every `.amat` in the input, as the path from the model's folder.
    pub materials: Vec<String>,
    /// Every gradient: its label (`<path> › <name>`) and where it is.
    pub gradients: Vec<(String, Tint)>,
}

impl Choices {
    pub fn list(input: &Path, model: &Path) -> Self {
        let dir = model.parent().unwrap_or(input);
        let files = crate::build::files_under(input);
        let mut materials: Vec<String> = files
            .iter()
            .filter(|f| crate::material::is_source(f))
            .map(|f| crate::adata::relative(dir, f))
            .collect();
        materials.sort();
        let mut gradients = Vec::new();
        let mut sources: Vec<&PathBuf> = files
            .iter()
            .filter(|f| crate::gradient::is_gradient(f))
            .collect();
        sources.sort();
        for file in sources {
            let Ok(rel) = crate::build::relative(input, file) else {
                continue;
            };
            let Ok(parsed) = std::fs::read_to_string(file)
                .map_err(|e| e.to_string())
                .and_then(|text| Gradients::parse(&text))
            else {
                continue;
            };
            for (i, g) in parsed.gradients.iter().enumerate() {
                let name = if g.name.is_empty() {
                    format!("Gradient {}", i + 1)
                } else {
                    g.name.clone()
                };
                gradients.push((format!("{rel} › {name}"), (file.clone(), i)));
            }
        }
        Self {
            materials,
            gradients,
        }
    }
}

/// The session's gradient tint of the model at `path`, kept in egui's memory.
pub fn tint(ctx: &egui::Context, path: &Path) -> Option<Tint> {
    ctx.data(|d| d.get_temp::<Option<Tint>>(tint_id(path)))
        .flatten()
}

fn set_tint(ctx: &egui::Context, path: &Path, tint: Option<Tint>) {
    ctx.data_mut(|d| d.insert_temp(tint_id(path), tint));
}

fn tint_id(path: &Path) -> egui::Id {
    egui::Id::new(("gradient_tint", path))
}

/// The Materials section; edits `materials` (the sidecar's) and the session's tint.
pub fn section(
    ui: &mut Ui,
    path: &Path,
    materials: &mut amod::Materials,
    geometry: Option<&ModelGeometry>,
    choices: &Choices,
) {
    let names: Vec<String> = geometry.map(|g| g.materials.clone()).unwrap_or_default();
    let bare = geometry.is_some_and(|g| g.primitives.iter().any(|p| p.2.is_none()));
    let files: Vec<&str> = choices.materials.iter().map(String::as_str).collect();
    prop_section(
        ui,
        "mesh_materials",
        super::Fold::Open,
        RichText::new("Materials"),
        |_| {},
        |_, _| {},
        |ui| {
            for name in &names {
                let set = materials.replace.get(name).cloned();
                if let Some(chosen) = picker_row(
                    ui,
                    name,
                    "Use this material instead of the model's own, when building and in the preview.",
                    ("model_material", name),
                    "Model's own",
                    &files,
                    set.as_deref(),
                ) {
                    match chosen {
                        Some(path) => materials.replace.insert(name.clone(), path),
                        None => materials.replace.remove(name),
                    };
                }
            }
            if bare
                && let Some(chosen) = picker_row(
                    ui,
                    "No material",
                    "Material for the parts of the model that have none.",
                    "model_material_none",
                    "None",
                    &files,
                    materials.none.as_deref(),
                )
            {
                materials.none = chosen;
            }
            // Preview only; see docs/features/models.md#preview.
            let current = tint(ui.ctx(), path);
            let label = current.as_ref().and_then(|t| {
                choices
                    .gradients
                    .iter()
                    .find(|(_, at)| at == t)
                    .map(|(label, _)| label.as_str())
            });
            let labels: Vec<&str> = choices.gradients.iter().map(|(l, _)| l.as_str()).collect();
            if let Some(chosen) = picker_row(
                ui,
                "Gradient tint",
                "Preview only: multiplies each material's base color by this gradient along the texture's V. Not saved, not built.",
                "model_gradient_tint",
                "Off",
                &labels,
                label,
            ) {
                let tint = chosen.and_then(|label| {
                    choices
                        .gradients
                        .iter()
                        .find(|(l, _)| *l == label)
                        .map(|(_, t)| t.clone())
                });
                set_tint(ui.ctx(), path, tint);
            }
        },
    );
}

/// A row with a file picker of `first` and `files`; returns a new choice.
fn picker_row(
    ui: &mut Ui,
    label: &str,
    hint: &str,
    id: impl std::hash::Hash + std::fmt::Debug,
    first: &str,
    files: &[&str],
    set: Option<&str>,
) -> Option<Option<String>> {
    let shown = match set {
        Some(path) => RichText::new(path).color(TEXT),
        None => RichText::new(first).color(TEXT_WEAK),
    };
    let mut chosen = None;
    prop_row_colored(ui, label, set_color(set.is_some()), Some(hint), |ui, _| {
        let width = (ui.available_width() - 32.0).max(24.0);
        fixed(ui, width, |ui| {
            if let Some(picked) =
                super::picker::file_picker(ui, id, width, shown, first, files, set)
            {
                chosen = Some(picked);
            }
        });
        if set.is_some() && icon_button(ui, Icon::RotateCcw, "Reset to default", true).clicked() {
            chosen = Some(None);
        }
    });
    chosen
}

/// What the 3D view draws instead of the model's own materials, made again when `key` changes.
#[derive(Default)]
pub struct Looks {
    key: Option<(amod::Materials, Option<Tint>)>,
    shown: Option<Arc<ModelMaterials>>,
    generation: u64,
}

impl Looks {
    /// The model's looks for `materials` and `tint`.
    pub fn get(
        &mut self,
        model: &Path,
        geometry: Option<&ModelGeometry>,
        materials: &amod::Materials,
        tint: Option<Tint>,
    ) -> Option<Arc<ModelMaterials>> {
        let key = (materials.clone(), tint.clone());
        if self.key.as_ref() != Some(&key) {
            self.generation += 1;
            self.shown = geometry.map(|g| {
                Arc::new(ModelMaterials {
                    generation: self.generation,
                    wants: wants(model, g, materials, tint.as_ref()),
                })
            });
            self.key = Some(key);
        }
        self.shown.clone()
    }
}

fn wants(
    model: &Path,
    geometry: &ModelGeometry,
    assigned: &amod::Materials,
    tint: Option<&Tint>,
) -> Vec<ModelMaterialWant> {
    let column = tint.and_then(|(file, index)| gradient_column(file, *index).ok());
    let dir = model.parent().unwrap_or(Path::new("."));
    let own = if column.is_some() {
        crate::model::base_color_images(model).unwrap_or_default()
    } else {
        HashMap::new()
    };
    // Primitives by material, in file order.
    let mut keys: Vec<Option<String>> = Vec::new();
    for (_, _, material, _) in &geometry.primitives {
        if !keys.contains(material) {
            keys.push(material.clone());
        }
    }
    let mut out = Vec::new();
    for key in keys {
        let primitives: Vec<(u32, u32)> = geometry
            .primitives
            .iter()
            .filter(|p| p.2 == key)
            .map(|p| (p.0, p.1))
            .collect();
        let path = match &key {
            Some(name) => assigned.replace.get(name),
            None => assigned.none.as_ref(),
        };
        let look = match (path, &column) {
            (Some(path), _) => assigned_look(&dir.join(path), column.as_deref()),
            (None, Some(column)) => match &key {
                Some(name) => Some(ModelLook::Tinted(tinted(own.get(name), column))),
                None => {
                    let textures = crate::preview3d::MaterialTextures {
                        base_color: Some(tinted(None, column)),
                        ..Default::default()
                    };
                    let values =
                        Source::default().material(&[Slot::BaseColor], TextureIds::default());
                    Some(ModelLook::Assigned(Box::new((values, textures))))
                }
            },
            (None, None) => None,
        };
        if let Some(look) = look {
            out.push(ModelMaterialWant { primitives, look });
        }
    }
    out
}

/// An `.amat` as the material preview shows it, its base color tinted by `column`.
fn assigned_look(file: &Path, column: Option<&[[u8; 4]]>) -> Option<ModelLook> {
    let text = std::fs::read_to_string(file).ok()?;
    let source = Source::parse(&text).ok()?;
    let dir = file.parent()?;
    let name = file.file_name()?.to_str()?;
    let name = name.strip_suffix(crate::material::SOURCE_SUFFIX)?;
    let convention = convention(dir, name);
    let mut problems = Vec::new();
    let mut textures = textures(dir, &source, &convention, &mut problems, &mut Vec::new());
    let maps: Vec<Slot> = Slot::ALL
        .into_iter()
        .filter(|&s| {
            (source.textures)
                .file(s, convention.get(&s).map(String::as_str))
                .is_some()
        })
        .collect();
    let values = source.material(&maps, TextureIds::default());
    if let Some(column) = column {
        textures.base_color = Some(tinted(textures.base_color.as_ref(), column));
    }
    Some(ModelLook::Assigned(Box::new((values, textures))))
}

/// Gradient `index` of the `.agradient` at `file`: its cell's first column, top to bottom, as
/// built.
fn gradient_column(file: &Path, index: usize) -> Result<Vec<[u8; 4]>, String> {
    let text = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
    let gradients = Gradients::parse(&text)?;
    if index >= gradients.gradients.len() {
        return Err("no such gradient".into());
    }
    let image = gradients.render()?;
    let (column, row) = gradients.cell(index);
    let [_, _, cell_width, cell_height] = gradients.grid();
    let x = column * cell_width;
    Ok((0..cell_height)
        .map(|y| image.pixel(x, row * cell_height + y))
        .collect())
}

/// `base` (or white) with each row multiplied by the gradient at `t = 1 − (y + 0.5) / h`, in
/// linear light; see docs/features/models.md#preview.
fn tinted(base: Option<&Image>, column: &[[u8; 4]]) -> Image {
    let cell = column.len().max(1) as u32;
    let base = match base {
        Some(image) => crate::inspect::fit_within(image.clone(), MAX_SIDE),
        None => Image::filled(1, cell, [255; 4]),
    };
    // At least as tall as the cell, rows repeated.
    let (width, height) = (base.width, base.height.max(cell));
    let at = |y: u32| -> [u8; 4] {
        let row = ((y as f32 + 0.5) * column.len() as f32 / height as f32) as usize;
        column[row.min(column.len() - 1)]
    };
    Image::from_fn(width, height, |x, y| {
        let source = base.pixel(x, y * base.height / height);
        let tint = at(y);
        let mut out = [0; 4];
        for c in 0..3 {
            let a = srgb_to_linear(source[c] as f32 / 255.0);
            let b = srgb_to_linear(tint[c] as f32 / 255.0);
            out[c] = (linear_to_srgb(a * b) * 255.0).round() as u8;
        }
        out[3] = ((source[3] as u32 * tint[3] as u32 + 127) / 255) as u8;
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tints_multiply_rows_along_v() {
        // Black at the bottom, white at the top.
        let column = [[255, 255, 255, 255], [0, 0, 0, 255]];
        let plain = tinted(None, &column);
        assert_eq!((plain.width, plain.height), (1, 2));
        assert_eq!(plain.pixel(0, 0), [255, 255, 255, 255]);
        assert_eq!(plain.pixel(0, 1), [0, 0, 0, 255]);
        let base = Image::filled(2, 4, [128, 255, 255, 200]);
        let out = tinted(Some(&base), &column);
        assert_eq!((out.width, out.height), (2, 4));
        assert_eq!(out.pixel(1, 0), [128, 255, 255, 200]);
        assert_eq!(out.pixel(1, 3)[..3], [0, 0, 0]);
    }
}
