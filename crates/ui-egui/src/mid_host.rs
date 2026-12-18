//! studioMID: what the MID page that hosts MID Canvas shares with it, and what the app asks of the page.
//!
//! The page (studiomid.vercel.app/illustration/) keeps the user's team folders and cloud drives and the MID image
//! bank; the app shows them on the Home screen ("My work files") and in the Images panel and Image menu. The web
//! build hands each message from the page to [`receive`] and posts what [`take_outbox`] returns back to the page.
//! Outside the page (the desktop app, tests) nothing arrives and the panels say so.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::VectorcraftApp;

/// The Images panel's id: a tab of the dock's tabbed group, beside Properties, Layers and Libraries.
pub const IMAGES_PANEL: &str = "midImages";

/// A place the page lists work files from: a team folder, Google Drive or OneDrive.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct WorkSource {
    /// `team:<id>`, `google` or `onedrive`.
    pub id: String,
    pub label: String,
    /// A cloud drive the user has connected (team folders are always connected).
    pub connected: bool,
    /// A cloud drive the page can connect (its app registration is set up).
    pub available: bool,
}

/// A file the page lists among the user's work files, newest first.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct WorkFile {
    /// The [`WorkSource`] it is in.
    pub src: String,
    pub id: String,
    pub name: String,
    /// When it was last saved, as the page words it ("12/15 14:02").
    pub when: String,
    /// Who saved it last (team folders).
    pub by: String,
}

/// A picture of the image bank.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ImageItem {
    pub id: String,
    pub name: String,
    /// What a search matches besides the name: its other-language name and keywords, as the page sends them.
    pub keys: String,
}

impl ImageItem {
    /// Whether every word of `query` is in its name or keywords, ignoring case.
    pub fn matches(&self, query: &str) -> bool {
        let hay = format!("{} {}", self.name, self.keys).to_lowercase();
        query.split_whitespace().all(|w| hay.contains(&w.to_lowercase()))
    }
}

/// A category of the image bank (Anatomy, Histology, Organoid…).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ImageCategory {
    pub id: String,
    pub name: String,
    pub items: Vec<ImageItem>,
}

/// A group of categories, which the Image menu and the Images panel separate with a line (Basic medicine,
/// Clinical medicine, Infographics…).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ImageGroup {
    pub name: String,
    pub categories: Vec<ImageCategory>,
}

/// Everything the page has shared, and what the app has to tell it.
#[derive(Default)]
pub struct MidHost {
    /// A message from the page has arrived: the app runs inside the MID page.
    pub hosted: bool,
    /// The page has sent the work files at least once.
    pub work_loaded: bool,
    pub sources: Vec<WorkSource>,
    pub files: Vec<WorkFile>,
    /// The page has sent the image bank's catalog.
    pub images_loaded: bool,
    pub groups: Vec<ImageGroup>,
    /// Thumbnails by image id: PNG or JPEG bytes.
    pub thumbs: HashMap<String, Vec<u8>>,
    /// Pictures whose thumbnails were asked for.
    thumbs_asked: HashSet<String>,
    /// Messages for the page, oldest first.
    outbox: Vec<Value>,
    /// Pictures the page sent to place in the active document: (file name, base64 bytes).
    places: Vec<(String, String)>,
    /// The Images panel's open category, if any.
    pub category: Option<String>,
    /// The Images panel's search words; empty, the list of categories.
    pub query: String,
    /// The open category's own search words: they find pictures in that category only.
    pub category_query: String,
    /// The Home screen's work files filter: a [`WorkSource`] id, or all of them.
    pub source: Option<String>,
    /// The favourites kept in the signed-in member's account.
    favorites: FavSync,
}

/// studioMID: the favourites (`UiState::mid_favorites`) kept in the member's account, so they follow the member to
/// any computer. The page sends the saved list when the app is ready (`null` when the account has none yet); from then
/// on every change goes back to the page to save. Signed out, the page sends nothing and the favourites stay in the
/// browser only.
#[derive(Debug, Default)]
pub struct FavSync {
    /// What the page sent and the app has not taken yet: the saved list, or `None` when the account has none.
    incoming: Option<Option<Vec<String>>>,
    /// The page has sent the account's favourites: changes are saved from now on.
    synced: bool,
    /// The list last sent to the page, or taken from it.
    sent: Vec<String>,
}

impl FavSync {
    /// Takes what the page sent into `favorites`, and returns the list to save when it differs from the account's.
    /// An account with nothing saved yet takes the browser's favourites as they are, so nothing marked is lost.
    pub fn step(&mut self, favorites: &mut Vec<String>) -> Option<Vec<String>> {
        if let Some(saved) = self.incoming.take() {
            self.synced = true;
            match saved {
                Some(keys) => {
                    *favorites = keys.clone();
                    self.sent = keys;
                }
                None => self.sent.clear(),
            }
        }
        if !self.synced || *favorites == self.sent {
            return None;
        }
        self.sent = favorites.clone();
        Some(favorites.clone())
    }
}

thread_local! {
    static HOST: RefCell<MidHost> = RefCell::new(MidHost::default());
}

/// Runs `f` on what the page has shared.
pub fn with<R>(f: impl FnOnce(&mut MidHost) -> R) -> R {
    HOST.with(|h| f(&mut h.borrow_mut()))
}

/// Queues a message for the page (`{act, ...}`).
pub fn send(message: Value) {
    with(|h| h.outbox.push(message));
}

/// The messages for the page since the last call, as JSON texts.
pub fn take_outbox() -> Vec<String> {
    with(|h| h.outbox.drain(..).map(|m| m.to_string()).collect())
}

/// One message from the page (JSON text `{kind, ...}`): `work` {sources, files}, `images` {groups}, `thumbs`
/// {items: [{id, b64}]} or `place` {name, b64}. Anything else is ignored.
pub fn receive(text: &str) {
    let Ok(v) = serde_json::from_str::<Value>(text) else { return };
    with(|h| {
        h.hosted = true;
        match v["kind"].as_str() {
            Some("work") => {
                h.sources = serde_json::from_value(v["sources"].clone()).unwrap_or_default();
                h.files = serde_json::from_value(v["files"].clone()).unwrap_or_default();
                h.work_loaded = true;
                if h.source.as_ref().is_some_and(|s| !h.sources.iter().any(|x| &x.id == s)) {
                    h.source = None;
                }
            }
            Some("images") => {
                h.groups = serde_json::from_value(v["groups"].clone()).unwrap_or_default();
                h.images_loaded = true;
                h.thumbs_asked.clear();
            }
            Some("thumbs") => {
                for item in v["items"].as_array().into_iter().flatten() {
                    if let (Some(id), Some(bytes)) = (item["id"].as_str(), item["b64"].as_str().and_then(decode_base64)) {
                        h.thumbs.insert(id.to_owned(), bytes);
                    }
                }
            }
            Some("favorites") => {
                let keys = v["keys"].as_array().map(|a| a.iter().filter_map(|k| k.as_str().map(str::to_owned)).collect());
                h.favorites.incoming = Some(keys);
            }
            Some("place") => {
                if let (Some(name), Some(b64)) = (v["name"].as_str(), v["b64"].as_str()) {
                    h.places.push((name.to_owned(), b64.to_owned()));
                }
            }
            _ => {}
        }
    });
}

/// studioMID: keeps the favourites and the member's account the same: takes the saved list the page sent, and sends
/// the page the list to save after a change. Runs every frame.
pub fn sync_favorites(app: &mut VectorcraftApp) {
    if let Some(keys) = with(|h| h.favorites.step(&mut app.ui.mid_favorites)) {
        send(json!({ "act": "favorites", "keys": keys }));
    }
}

/// Whether the page has something for the app to do this frame (a picture to place).
pub fn has_work() -> bool {
    with(|h| !h.places.is_empty())
}

/// Places the pictures the page sent into the active document (`file.place`); with no document open, a new one
/// opens with the picture. A failure says why in the status bar.
pub fn pump(app: &mut VectorcraftApp) {
    let places = with(|h| std::mem::take(&mut h.places));
    for (name, b64) in places {
        let result = if app.session.active().is_some() {
            app.run("file.place", json!({ "name": name, "dataBase64": b64 }))
        } else {
            match decode_base64(&b64) {
                Some(bytes) => {
                    crate::io::open_bytes_reporting(app, &name, &bytes);
                    Ok(Value::Null)
                }
                None => Err(tl!("The picture could not be read.").to_string()),
            }
        };
        if let Err(e) = result {
            app.status(e);
        }
    }
}

/// Asks the page for these pictures' thumbnails, each once: the grid asks only for the rows it shows.
pub fn want_thumbs(ids: &[&str]) {
    with(|h| {
        let new: Vec<&str> = ids.iter().copied().filter(|id| h.thumbs_asked.insert((*id).to_owned())).collect();
        if !new.is_empty() {
            h.outbox.push(json!({ "act": "image-thumbs", "ids": new }));
        }
    });
}

/// The image bank's groups as the Image menu lists them: (group name, [(category id, name)]).
pub fn menu_groups() -> Vec<(String, Vec<(String, String)>)> {
    with(|h| h.groups.iter().map(|g| (g.name.clone(), g.categories.iter().map(|c| (c.id.clone(), c.name.clone())).collect())).collect())
}

/// The name of image category `id`, if the catalog has it.
pub fn category_name(id: &str) -> Option<String> {
    with(|h| h.groups.iter().flat_map(|g| &g.categories).find(|c| c.id == id).map(|c| c.name.clone()))
}

/// The favourite key of image category `id` in `UiState::mid_favorites`.
pub fn image_fav_key(id: &str) -> String {
    format!("image:{id}")
}

/// The favourite key of a Home template in `UiState::mid_favorites`.
pub fn template_fav_key(label: &str) -> String {
    format!("template:{label}")
}

/// The favourite key of a Home template card (a journal, or the figure sizes) in `UiState::mid_favorites`.
pub fn journal_fav_key(title: &str) -> String {
    format!("journal:{title}")
}

/// Adds `key` to the favourites, or takes it out when it is there.
pub fn toggle_favorite(favorites: &mut Vec<String>, key: &str) {
    if let Some(at) = favorites.iter().position(|k| k == key) {
        favorites.remove(at);
    } else {
        favorites.push(key.to_owned());
    }
}

/// studioMID: moves favourite `from` to where favourite `to` stands (the Home screen's favourite templates are
/// dragged into the order the user wants): dropped on a card before it, it goes before that card; dropped on a card
/// after it, it goes after. Nothing changes when either key is not a favourite or both are the same.
pub fn move_favorite(favorites: &mut Vec<String>, from: &str, to: &str) {
    if from == to {
        return;
    }
    let (Some(at), Some(target)) = (favorites.iter().position(|k| k == from), favorites.iter().position(|k| k == to)) else {
        return;
    };
    let key = favorites.remove(at);
    favorites.insert(target, key);
}

/// `image.show {category?: id, show?: bool}`: shows the Images panel (toggles it with no category and no `show`), at
/// that category, or at the list of categories with `category: null`.
pub(crate) fn command(app: &mut VectorcraftApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    if id != "image.show" {
        return None;
    }
    Some((|| {
        let shown = crate::panel_docking::panels_shown(app) && crate::panel_docking::showing(&app.ui, IMAGES_PANEL);
        let category = p.get("category");
        let show = match (crate::menus::opt_bool(p, "show")?, category) {
            (Some(show), _) => show,
            (None, Some(_)) => true,
            (None, None) => !shown,
        };
        if let Some(c) = category {
            let c = c.as_str().map(str::to_owned);
            with(|h| {
                h.category = c;
                h.category_query.clear();
            });
        }
        if show && !shown {
            crate::panel_docking::reveal_panel(app, IMAGES_PANEL)?;
        } else if !show && shown {
            app.run("window.panel", json!({ "panel": IMAGES_PANEL, "toggle": true }))?;
        }
        Ok(json!(show))
    })())
}

/// Standard base64 (with or without padding) to bytes; `None` for text that isn't.
pub fn decode_base64(text: &str) -> Option<Vec<u8>> {
    fn value(c: u8) -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        } as u32)
    }
    let text = text.split_once("base64,").map_or(text, |(_, rest)| rest);
    let clean: Vec<u8> = text.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=').collect();
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    for chunk in clean.chunks(4) {
        let mut n = 0u32;
        for (i, c) in chunk.iter().enumerate() {
            n |= value(*c)? << (18 - 6 * i);
        }
        let bytes = n.to_be_bytes();
        match chunk.len() {
            4 => out.extend_from_slice(&bytes[1..4]),
            3 => out.extend_from_slice(&bytes[1..3]),
            2 => out.push(bytes[1]),
            _ => return None,
        }
    }
    Some(out)
}

/// A texture of PNG or JPEG `bytes`, decoded once and kept for the session under `key`.
pub fn texture(ctx: &egui::Context, key: &str, bytes: &[u8]) -> Option<egui::TextureHandle> {
    let id = egui::Id::unique(("mid-texture", key));
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(t);
    }
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let color = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
    let t = ctx.load_texture(format!("mid-{key}"), color, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    Some(t)
}

/// studioMID: a template's or a picture category's favourite mark: an orange dot when marked, an empty circle when
/// not (orange under the pointer). A click toggles it; true when clicked.
pub fn heart(ui: &mut egui::Ui, on: bool, size: f32, hover: &str) -> bool {
    fav_mark(ui, on, size, hover, false)
}

/// studioMID: a journal's favourite mark (the whole journal heads the Home screen): an orange ring around an orange
/// dot when marked, an empty circle when not, so it reads apart from its templates' dots.
pub fn journal_heart(ui: &mut egui::Ui, on: bool, size: f32, hover: &str) -> bool {
    fav_mark(ui, on, size, hover, true)
}

/// The favourite mark's orange.
pub const FAV_ORANGE: egui::Color32 = egui::Color32::from_rgb(0xed, 0x76, 0x4f);

/// Draws a favourite mark `size` square: `ring` for a journal, else a dot.
fn fav_mark(ui: &mut egui::Ui, on: bool, size: f32, hover: &str, ring: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
    let c = rect.center();
    let r = size * 0.42;
    let painter = ui.painter();
    match (on, ring) {
        (true, true) => {
            let width = (size * 0.12).max(1.5);
            painter.circle_stroke(c, r - width / 2.0, egui::Stroke::new(width, FAV_ORANGE));
            painter.circle_filled(c, r * 0.5, FAV_ORANGE);
        }
        (true, false) => {
            painter.circle_filled(c, r * 0.72, FAV_ORANGE);
        }
        (false, _) => {
            let color = if response.hovered() { FAV_ORANGE } else { ui.visuals().text_color() };
            let radius = if ring { r - 0.65 } else { r * 0.72 };
            painter.circle_stroke(c, radius, egui::Stroke::new(1.3, color));
        }
    }
    response.on_hover_text(hover).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn favorites_follow_the_account_once_the_page_sends_them() {
        let keys = |v: &[&str]| v.iter().map(|k| (*k).to_owned()).collect::<Vec<String>>();
        // 로그인 전: 아무것도 보내지 않음 (브라우저에만)
        let mut sync = FavSync::default();
        let mut fav = keys(&["template:A"]);
        assert_eq!(sync.step(&mut fav), None);
        // 계정에 저장된 것이 없으면 브라우저 즐겨찾기를 그대로 올림
        sync.incoming = Some(None);
        assert_eq!(sync.step(&mut fav), Some(keys(&["template:A"])));
        assert_eq!(sync.step(&mut fav), None, "바뀐 게 없으면 다시 보내지 않음");
        fav.push("journal:B".to_owned());
        assert_eq!(sync.step(&mut fav), Some(keys(&["template:A", "journal:B"])));
        // 다른 컴퓨터: 계정에 저장된 것으로 바뀌고, 그건 다시 보내지 않음
        let mut other = FavSync::default();
        let mut fav2 = keys(&["template:Z"]);
        other.incoming = Some(Some(keys(&["template:A", "journal:B"])));
        assert_eq!(other.step(&mut fav2), None);
        assert_eq!(fav2, keys(&["template:A", "journal:B"]));
    }

    #[test]
    fn a_dragged_favorite_takes_the_place_of_the_one_it_is_dropped_on() {
        let keys = |v: &[&str]| v.iter().map(|k| (*k).to_owned()).collect::<Vec<String>>();
        // 뒤에서 앞으로: 놓은 카드 자리에 들어가고 그 카드는 한 칸 뒤로
        let mut f = keys(&["template:A", "image:x", "journal:B", "template:C"]);
        move_favorite(&mut f, "template:C", "template:A");
        assert_eq!(f, keys(&["template:C", "template:A", "image:x", "journal:B"]));
        // 앞에서 뒤로: 놓은 카드 뒤로
        move_favorite(&mut f, "template:C", "journal:B");
        assert_eq!(f, keys(&["template:A", "image:x", "journal:B", "template:C"]));
        // 그림 즐겨찾기(image:)는 자리를 지킴, 없는 이름이나 제자리는 그대로
        move_favorite(&mut f, "template:A", "template:A");
        move_favorite(&mut f, "template:Z", "template:A");
        move_favorite(&mut f, "template:A", "template:Z");
        assert_eq!(f, keys(&["template:A", "image:x", "journal:B", "template:C"]));
    }

    #[test]
    fn base64_reads_padded_unpadded_and_data_urls() {
        assert_eq!(decode_base64("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(decode_base64("aGVsbG8").unwrap(), b"hello");
        assert_eq!(decode_base64("data:image/png;base64,aGk=").unwrap(), b"hi");
        assert!(decode_base64("a$b=").is_none());
    }

    #[test]
    fn messages_from_the_page_fill_the_work_files_and_the_catalog() {
        receive(
            r#"{"kind":"work","sources":[{"id":"team:1","label":"꽁양팀","connected":true}],"files":[{"src":"team:1","id":"f","name":"a.ai","when":"12/15","by":"장동수"}]}"#,
        );
        receive(
            r#"{"kind":"images","groups":[{"name":"기초의학","categories":[{"id":"anatomy","name":"해부학","items":[{"id":"i1","name":"심장"}]}]}]}"#,
        );
        with(|h| {
            assert!(h.hosted && h.work_loaded && h.images_loaded);
            assert_eq!(h.files[0].name, "a.ai");
            assert_eq!(h.groups[0].categories[0].items[0].name, "심장");
        });
        assert_eq!(menu_groups(), vec![("기초의학".to_owned(), vec![("anatomy".to_owned(), "해부학".to_owned())])]);
        want_thumbs(&["i1"]);
        want_thumbs(&["i1"]);
        assert_eq!(take_outbox().len(), 1, "a picture's thumbnail is asked for once");
        let heart = ImageItem { id: "h".into(), name: "심장 앞면".into(), keys: "Heart anterior 순환".into() };
        assert!(heart.matches("심장") && heart.matches("HEART 앞면") && !heart.matches("심장 폐"));
    }

    #[test]
    fn favourites_toggle() {
        let mut f = vec![];
        toggle_favorite(&mut f, "image:a");
        assert_eq!(f, ["image:a"]);
        toggle_favorite(&mut f, "image:a");
        assert!(f.is_empty());
    }
}
