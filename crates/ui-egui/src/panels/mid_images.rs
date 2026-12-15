//! studioMID: the Images panel, a tab beside Properties, Layers and Libraries: the MID image bank by category.
//! Categories marked with a heart stand first; the others follow by group, a line between groups. A category shows
//! its pictures; a click places one in the document. The catalog and the pictures come from the MID page
//! ([`crate::mid_host`]).

use craft::ui::buttons::Link;
use craft::ui::contract::Bind;
use craft::ui::contract::{Props as _, Show as _, clicked};
use craft::ui::display::{Shade, Text};
use craft::ui::style::TypeRole;
use craft::ui::text::TextField;
use egui::Ui;
use serde_json::json;

use crate::VectorcraftApp;
use crate::mid_host::{self, ImageCategory, ImageItem};

/// A thumbnail's side in the category grid.
const THUMB: f32 = 84.0;

/// The panel's body.
pub fn show(app: &mut VectorcraftApp, ui: &mut Ui) {
    let (loaded, groups, open) = mid_host::with(|h| (h.images_loaded, h.groups.clone(), h.category.clone()));
    ui.add_space(4.0);
    if !loaded {
        let _ = Text::new(tl!("The image bank opens with MID Canvas on the studioMID site. Its list is loading…")).shade(Shade::Muted).show(ui);
        return;
    }
    let all: Vec<&ImageCategory> = groups.iter().flat_map(|g| &g.categories).collect();
    if let Some(category) = open.as_deref().and_then(|id| all.iter().find(|c| c.id == id)) {
        category_view(app, ui, category);
        return;
    }
    // 검색: 그림 이름·영문 이름·찾기 낱말로 모든 분류에서 찾음. 비우면 분류 목록
    let mut query = mid_host::with(|h| h.query.clone());
    // 앱의 입력 칸(TextField)을 써야 글자를 칠 때마다 포커스를 잃지 않음. 지우기(✕)와 Esc 지우기가 함께 붙음
    let _ = TextField::search(tl!("Find pictures by name"), Bind::bound(&mut query)).placeholder(tl!("Find pictures by name")).show(ui);
    mid_host::with(|h| h.query = query.clone());
    ui.add_space(4.0);
    if !query.trim().is_empty() {
        let found: Vec<(String, ImageItem)> =
            all.iter().flat_map(|c| c.items.iter().filter(|i| i.matches(&query)).map(|i| (c.id.clone(), i.clone()))).collect();
        if found.is_empty() {
            let _ = Text::new(tl!("No pictures match. Try another word.")).shade(Shade::Muted).show(ui);
        } else {
            let _ = Text::new(found_note(found.len())).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
            ui.add_space(4.0);
            picture_grid(ui, &found, "mid-image-search");
        }
        return;
    }
    let mut favorites = app.ui.mid_favorites.clone();
    let mut chosen = None;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let marked: Vec<&ImageCategory> =
            favorites.iter().filter_map(|k| k.strip_prefix("image:")).filter_map(|id| all.iter().find(|c| c.id == id).copied()).collect();
        if !marked.is_empty() {
            let _ = Text::new(tl!("Favorites")).role(TypeRole::BodyStrong).show(ui);
            for c in marked {
                category_row(ui, c, &mut favorites, &mut chosen);
            }
            ui.add_space(6.0);
        }
        for group in &groups {
            ui.separator();
            let _ = Text::new(group.name.clone()).role(TypeRole::BodyStrong).show(ui);
            for c in &group.categories {
                category_row(ui, c, &mut favorites, &mut chosen);
            }
            ui.add_space(4.0);
        }
        if groups.is_empty() {
            let _ = Text::new(tl!("The image bank has no categories yet.")).shade(Shade::Muted).show(ui);
        }
    });
    app.ui.mid_favorites = favorites;
    if let Some(id) = chosen {
        mid_host::with(|h| {
            h.category = Some(id);
            h.category_query.clear();
        });
    }
}

/// A category's row: its heart, then its name and how many pictures it has, which opens it.
fn category_row(ui: &mut Ui, c: &ImageCategory, favorites: &mut Vec<String>, chosen: &mut Option<String>) {
    let key = mid_host::image_fav_key(&c.id);
    let _ = ui.horizontal(|ui| {
        let on = favorites.contains(&key);
        let hover = if on { tl!("Remove from favorites") } else { tl!("Add to favorites: it moves to the top") };
        if mid_host::heart(ui, on, 16.0, &hover) {
            mid_host::toggle_favorite(favorites, &key);
        }
        let label = format!("{} ({})", c.name, c.items.len());
        if clicked(&Link::new(label).id_salt(("mid-image-category", c.id.as_str())).show(ui)) {
            *chosen = Some(c.id.clone());
        }
    });
}

/// An open category: a way back to the list, its name with its heart, then its pictures in a grid.
fn category_view(app: &mut VectorcraftApp, ui: &mut Ui, c: &ImageCategory) {
    let mut favorites = app.ui.mid_favorites.clone();
    let mut back = false;
    let _ = ui.horizontal(|ui| {
        back = clicked(&Link::new(tl!("← All categories")).id_salt("mid-image-back").show(ui));
    });
    let _ = ui.horizontal(|ui| {
        let key = mid_host::image_fav_key(&c.id);
        let on = favorites.contains(&key);
        let hover = if on { tl!("Remove from favorites") } else { tl!("Add to favorites: it moves to the top") };
        if mid_host::heart(ui, on, 18.0, &hover) {
            mid_host::toggle_favorite(&mut favorites, &key);
        }
        let _ = Text::new(c.name.clone()).role(TypeRole::BodyStrong).show(ui);
    });
    app.ui.mid_favorites = favorites;
    ui.add_space(4.0);
    if c.items.is_empty() {
        let _ = Text::new(tl!("This category has no pictures yet.")).shade(Shade::Muted).show(ui);
    } else {
        // 이 분류 안에서만 찾기: 전체 검색과 같은 낱말 규칙(이름·영문 이름·찾기 낱말)
        let mut query = mid_host::with(|h| h.category_query.clone());
        let _ = TextField::search(tl!("Find in this category"), Bind::bound(&mut query)).placeholder(tl!("Find in this category")).show(ui);
        mid_host::with(|h| h.category_query = query.clone());
        ui.add_space(4.0);
        let items: Vec<(String, ImageItem)> =
            c.items.iter().filter(|i| query.trim().is_empty() || i.matches(&query)).map(|i| (c.id.clone(), i.clone())).collect();
        if items.is_empty() {
            let _ = Text::new(tl!("No pictures match. Try another word.")).shade(Shade::Muted).show(ui);
        } else {
            let note = if query.trim().is_empty() { tl!("Click a picture to put it in the document.").to_owned() } else { found_note(items.len()) };
            let _ = Text::new(note).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
            ui.add_space(4.0);
            picture_grid(ui, &items, "mid-image-grid");
        }
    }
    if back {
        mid_host::with(|h| {
            h.category = None;
            h.category_query.clear();
        });
    }
}

/// Pictures in a grid, as many across as fit; a click puts one in the document. Only the rows on screen are drawn,
/// and only their thumbnails are asked of the page, so a category of hundreds stays quick.
fn picture_grid(ui: &mut Ui, items: &[(String, ImageItem)], salt: &str) {
    let across = ((ui.available_width() + 6.0) / (THUMB + 6.0)).floor().max(1.0) as usize;
    let rows = items.len().div_ceil(across);
    let row_height = THUMB + 30.0 + 6.0;
    egui::ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]).show_rows(ui, row_height, rows, |ui, range| {
        let shown = &items[range.start * across..(range.end * across).min(items.len())];
        mid_host::want_thumbs(&shown.iter().map(|(_, i)| i.id.as_str()).collect::<Vec<_>>());
        let thumbs = mid_host::with(|h| shown.iter().map(|(_, i)| h.thumbs.get(&i.id).cloned()).collect::<Vec<_>>());
        for (row, chunk) in shown.chunks(across).enumerate() {
            let _ = ui.horizontal_top(|ui| {
                for (col, (category, item)) in chunk.iter().enumerate() {
                    let bytes = &thumbs[row * across + col];
                    let _ = ui.allocate_ui_with_layout(egui::vec2(THUMB, THUMB + 30.0), egui::Layout::top_down(egui::Align::Center), |ui| {
                        let (rect, response) = ui.allocate_exact_size(egui::vec2(THUMB, THUMB), egui::Sense::click());
                        let painter = ui.painter();
                        painter.rect_filled(rect, 2.0, egui::Color32::WHITE);
                        match bytes.as_deref().and_then(|b| mid_host::texture(ui.ctx(), &format!("image-{}", item.id), b)) {
                            Some(t) => {
                                let [w, h] = t.size();
                                let scale = (THUMB - 8.0) / (w.max(h).max(1) as f32);
                                let at = egui::Rect::from_center_size(rect.center(), egui::vec2(w as f32 * scale, h as f32 * scale));
                                painter.image(t.id(), at, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
                            }
                            None => {
                                painter.text(rect.center(), egui::Align2::CENTER_CENTER, "…", egui::FontId::proportional(14.0), egui::Color32::GRAY);
                            }
                        }
                        let stroke =
                            if response.hovered() { ui.visuals().selection.stroke } else { egui::Stroke::new(1.0, egui::Color32::from_gray(110)) };
                        ui.painter().rect_stroke(rect, 2.0, stroke, egui::StrokeKind::Inside);
                        if response.on_hover_text(&item.name).clicked() {
                            mid_host::send(json!({ "act": "image-place", "category": category, "id": item.id }));
                        }
                        // 그림 이름: 어두운 화면에서도 읽히게 글자색을 또렷하게
                        ui.add(egui::Label::new(egui::RichText::new(&item.name).small().color(ui.visuals().strong_text_color())).truncate());
                    });
                }
            });
            ui.add_space(6.0);
        }
    });
}

/// "N장을 찾았습니다" — 숫자는 문구 안에 넣어 말마다 맞는 띄어쓰기로.
fn found_note(n: usize) -> String {
    crate::i18n::fmt(tl!("{n} pictures found. Click one to put it in the document."), &[("n", &n.to_string())])
}
