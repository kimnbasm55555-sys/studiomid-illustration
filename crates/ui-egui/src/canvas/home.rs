use craft::behavior::{ColumnWidth, IconId};
use craft::i18n::WordSet as _;
use craft::ui::buttons::{Button, Link, LinkLook};
use craft::ui::choice::Segmented;
use craft::ui::contract::{Bind, Entry, Gap, Pad, Props as _, Show as _, ShowContainer as _, clicked};
use craft::ui::display::Text;
use craft::ui::layout::CellAlign;
use craft::ui::layout_components::{Grid, Stack};
use craft::ui::primitives::Wrap;
use craft::ui::runtime::env::{Env, Overrides, WordRows, WordsOverride, with_env};
use craft::ui::sections::Section;
use craft::ui::shell::{RecentFile, RecentView, ShellWords, StartAction, StartLayout, StartLink, StartPlace, StartScreen, Template};
use craft::ui::style::StyleCx;
use craft::ui::style::{SurfaceKind, TypeRole};

use super::{Ui, VectorcraftApp, json};

/// The presets the Home screen offers as templates (`file.newPresets`).
const TEMPLATES: [&str; 6] = ["Letter", "A4", "Web 1920×1080", "Phone 390×844", "Postcard", "Social Square Post 1080×1080"];

/// The id of the card after the presets, More Settings, which opens the New Document dialog (`file.newDialog`) for a
/// custom size and units. No preset in `TEMPLATES` has this name.
const NEW_DIALOG_CARD: &str = "file.newDialog";

/// The icons of the three `community::link_urls` links, in their order.
const LINK_ICONS: [&str; 3] = ["globe", "external-link", "git-branch"];

/// The Learn cards across a full-width column, and across a narrower one.
const FOUR: &[ColumnWidth] = &[ColumnWidth::fill(1.0); 4];
const TWO: &[ColumnWidth] = &[ColumnWidth::fill(1.0); 2];
const THREE: &[ColumnWidth] = &[ColumnWidth::fill(1.0); 3];
const FIVE: &[ColumnWidth] = &[ColumnWidth::fill(1.0); 5];
const SIX: &[ColumnWidth] = &[ColumnWidth::fill(1.0); 6];

/// studioMID: the favourite template cards across a width: as many 240-point cards as fit, two to six, so they sit
/// close together like a board instead of one big card a row.
fn favorite_columns(width: f32) -> &'static [ColumnWidth] {
    match (width / 240.0).floor() as usize {
        0..=2 => TWO,
        3 => THREE,
        4 => FOUR,
        5 => FIVE,
        _ => SIX,
    }
}

/// studioMID: the list view's text cards across a width: as many 200-point columns as fit, two to four.
fn text_columns(width: f32) -> &'static [ColumnWidth] {
    match (width / 200.0).floor() as usize {
        0..=2 => TWO,
        3 => THREE,
        _ => FOUR,
    }
}

/// The Home screen (`app.home`; with no document open, unless its preference is off).
pub(super) fn home(app: &mut VectorcraftApp, ui: &mut Ui, rect: egui::Rect) {
    let recent: Vec<RecentFile> = crate::io::recent_files(app)
        .iter()
        .map(|path| {
            let name = std::path::Path::new(path).file_name().map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned());
            RecentFile::new(path, name)
        })
        .collect();
    let mut templates: Vec<Template> = TEMPLATES
        .iter()
        .filter_map(|name| vectorcraft_engine::cmd::newdoc::find(&app.session, name))
        .map(|s| Template::new(s.name.clone(), crate::dialogs::preset_name(&s.name).to_owned(), s.size_label()).page(s.width, s.height))
        .collect();
    templates.push(Template::new(NEW_DIALOG_CARD, tl!("More Settings"), tl!("Custom size and units")));
    let mut links = vec![];
    let discord = crate::credits::discord_url(app);
    if !discord.is_empty() {
        links.push(StartLink::url(tl!("Contact Studio MID"), Some(IconId::new("message-circle")), discord).primary());
    }
    for ((label, url), icon) in crate::community::link_urls(app).into_iter().zip(LINK_ICONS) {
        links.push(StartLink::url(tl!(label), Some(IconId::new(icon)), url));
    }
    let mut pressed = None;
    // studioMID: the template chosen and the hearts, shared by the sections below (each a closure the start screen
    // keeps until it shows).
    let picks = std::cell::RefCell::new((None::<TemplateChoice>, app.ui.mid_favorites.clone()));
    // studioMID: the templates as journal cards (list) or as pictures (grid), switched at the top right of the first
    // template section.
    let view = std::cell::Cell::new(if app.ui.mid_templates_grid { RecentView::Grid } else { RecentView::List });
    // studioMID: "My work files" stands right of the page when there is room for both, else at the page's top.
    let wide = rect.width() >= WORK_BESIDE;
    let (page_rect, work_rect) = if wide {
        let side = WORK_WIDTH.min(rect.width() * 0.34);
        let page = egui::Rect::from_min_max(rect.min, egui::pos2(rect.right() - side, rect.bottom()));
        (page, Some(egui::Rect::from_min_max(egui::pos2(rect.right() - side, rect.top()), rect.max)))
    } else {
        (rect, None)
    };
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(page_rect).layout(egui::Layout::top_down(egui::Align::Min)));
    let words = recent_words(app.ui_language());
    // Production's community links read in the accent alone, with no underline, and the recent files are headed
    // "Recent Files".
    let set_env = |overrides: &mut Overrides| {
        overrides.values.set(LinkLook::Plain);
        if let Some(words) = words {
            overrides.words = Some(WordsOverride::Overlay(words));
        }
    };
    // Learn follows the presets, which stand right under New and Open as in production 0.24.1.
    let mut start = StartScreen::new(Bind::bound(&mut app.ui.home_view), Bind::bound(&mut app.ui.home_sort), &recent)
        .layout(StartLayout::Column)
        .title(tl!("Welcome to MID Canvas"))
        .subtitle(tl!("Vector illustration — fast, open, scriptable."))
        .new_label(tl!("New file"))
        .open_label(tl!("Open"))
        .max_recent(6)
        .templates(&templates)
        .templates_title(tl!("Quickly start a new file"))
        .links(&links)
        .links_title(tl!("Community"))
        .section(StartPlace::AfterSections, |ui, _| learn(ui, &mut pressed));
    if !wide {
        start = start.section(StartPlace::BeforeRecent, |ui, _| work_files(ui, false));
    }
    let start = start
        .section(StartPlace::BeforeRecent, |ui, _| favorite_templates(ui, &picks, &view))
        .section(StartPlace::BeforeRecent, |ui, _| journal_templates(ui, &picks, &view, tl!("Templates: Korean SCI journals"), KOREAN_CARDS, true))
        .section(StartPlace::BeforeRecent, |ui, _| {
            journal_templates(ui, &picks, &view, tl!("Templates: international SCI journals"), INTERNATIONAL_CARDS, false)
        })
        .section(StartPlace::BeforeRecent, |ui, _| journal_templates(ui, &picks, &view, tl!("Templates: figure sizes"), FIGURE_CARDS, false));
    let out = with_env(&mut child, set_env, |ui| start.show(ui));
    if let Some(work_rect) = work_rect {
        let mut side =
            ui.new_child(egui::UiBuilder::new().max_rect(work_rect.shrink2(egui::vec2(0.0, 0.0))).layout(egui::Layout::top_down(egui::Align::Min)));
        work_files(&mut side, true);
    }
    let (chosen, favorites) = picks.into_inner();
    app.ui.mid_favorites = favorites;
    app.ui.mid_templates_grid = view.get() == RecentView::Grid;
    for action in out.actions {
        run_action(app, action);
    }
    if let Some((command, args)) = pressed
        && let Err(e) = app.run(command, args)
    {
        app.status(e);
    }
    if let Some(choice) = chosen {
        use_template(app, choice);
    }
}

/// studioMID: what a card of the Templates section opens.
#[derive(Clone, Copy)]
enum TemplateChoice {
    /// A new document of figure artboards, each `(width in points, name)`, side by side and `FIGURE_HEIGHT` high.
    Figure(&'static [(f64, &'static str)]),
    /// A journal's graphical abstract template: its file name and the PDF made from its PowerPoint file.
    Pdf(&'static str, &'static [u8]),
    /// A blank 16:9 graphical abstract (13.33 × 7.5 in, the journals' PowerPoint slide), named so.
    Blank16x9(&'static str),
    /// A blank artboard of a journal's stated size: its name, width and height in points, and the units it shows.
    Sized(&'static str, f64, f64, &'static str),
}

/// The figure artboards' height: 5 in.
const FIGURE_HEIGHT: f64 = 360.0;
/// Journal figure widths: 1 column 3.75 in, 1.5 columns 5.5 in, 2 columns (full page) 7.5 in.
const FIGURE_1: (f64, &str) = (270.0, "1 column (3.75 in)");
const FIGURE_15: (f64, &str) = (396.0, "1.5 columns (5.5 in)");
const FIGURE_2: (f64, &str) = (540.0, "2 columns (7.5 in)");

macro_rules! journal_pdf {
    ($name:literal, $file:literal) => {
        TemplateChoice::Pdf($name, include_bytes!(concat!("../../assets/journal-templates/", $file)))
    };
}

/// The Templates sections' cards: a title over its templates. The journals' own templates are in
/// `assets/journal-templates` (its README says where each came from).
type Cards = &'static [(&'static str, &'static [(&'static str, TemplateChoice)])];

/// Figure sizes, which every journal's figures follow.
const FIGURE_CARDS: Cards = &[(
    "Figure sizes",
    &[
        ("All three sizes", TemplateChoice::Figure(&[FIGURE_1, FIGURE_15, FIGURE_2])),
        ("1 column (3.75 in)", TemplateChoice::Figure(&[FIGURE_1])),
        ("1.5 columns (5.5 in)", TemplateChoice::Figure(&[FIGURE_15])),
        ("2 columns (7.5 in)", TemplateChoice::Figure(&[FIGURE_2])),
    ],
)];

/// The Korean SCI journals' graphical abstract templates.
const KOREAN_CARDS: Cards = &[
    ("Yonsei Medical Journal (YMJ)", &[("Graphical abstract", journal_pdf!("YMJ graphical abstract.pdf", "ymj-ga.pdf"))]),
    (
        "Clinical Endoscopy (CE)",
        &[
            ("Layout A: 3 panels", journal_pdf!("CE graphical abstract A.pdf", "ce-ga-a.pdf")),
            ("Layout B: 3 panels, arrows", journal_pdf!("CE graphical abstract B.pdf", "ce-ga-b.pdf")),
            ("Layout C: Aims and 2 rows", journal_pdf!("CE graphical abstract C.pdf", "ce-ga-c.pdf")),
            ("Layout D: 2 panels", journal_pdf!("CE graphical abstract D.pdf", "ce-ga-d.pdf")),
            ("Layout E: 2 panels, arrow", journal_pdf!("CE graphical abstract E.pdf", "ce-ga-e.pdf")),
            ("Layout F: 1 panel", journal_pdf!("CE graphical abstract F.pdf", "ce-ga-f.pdf")),
        ],
    ),
    ("Journal of Korean Medical Science (JKMS)", &[("Blank 16:9 graphical abstract", TemplateChoice::Blank16x9("JKMS graphical abstract"))]),
];

/// The international journals' graphical abstract templates and sizes: the publishers' own PowerPoint templates
/// where they offer one, else a blank artboard of the size their instructions for authors state (a pixel size at one
/// point a pixel, so it exports at that size).
const INTERNATIONAL_CARDS: Cards = &[
    (
        "Elsevier journals",
        &[
            ("Elsevier visual abstract: 3 points", journal_pdf!("Elsevier visual abstract.pdf", "elsevier-va.pdf")),
            ("Elsevier graphical abstract: 1328 × 531 px", TemplateChoice::Sized("Elsevier graphical abstract", 1328.0, 531.0, "Pixels")),
        ],
    ),
    (
        "Cell Press journals",
        &[
            ("Cell Press graphical abstract: 1200 px square", TemplateChoice::Sized("Cell Press graphical abstract", 1200.0, 1200.0, "Pixels")),
            ("STAR Protocols: steps in 2 columns", journal_pdf!("STAR Protocols graphical abstract 1.pdf", "star-ga-1.pdf")),
            ("STAR Protocols: timeline", journal_pdf!("STAR Protocols graphical abstract 2.pdf", "star-ga-2.pdf")),
            ("STAR Protocols: drawings to use", journal_pdf!("STAR Protocols drawings.pdf", "star-ga-3.pdf")),
        ],
    ),
    ("ACS journals", &[("ACS TOC graphic: 3.25 × 1.75 in", TemplateChoice::Sized("ACS TOC graphic", 234.0, 126.0, "Inches"))]),
    (
        "Royal Society of Chemistry (RSC)",
        &[("RSC TOC graphic: 8 × 4 cm", TemplateChoice::Sized("RSC TOC graphic", 226.771_653_5, 113.385_826_8, "Centimeters"))],
    ),
];

/// studioMID: a journal card's submission spec, one short line under its name (only what the journal's own
/// instructions state; `assets/journal-templates/README.md` says where each comes from).
fn journal_spec(title: &str) -> Option<&'static str> {
    Some(match title {
        "Yonsei Medical Journal (YMJ)" | "Clinical Endoscopy (CE)" => "The journal's own PowerPoint template",
        "Journal of Korean Medical Science (JKMS)" => "No official template: a blank 16:9 page (13.33 × 7.5 in)",
        "ACS journals" => "At most 3.25 × 1.75 in (8.25 × 4.45 cm)",
        "Royal Society of Chemistry (RSC)" => "At most 8 cm wide × 4 cm high",
        "Figure sizes" => "Figure widths for journal pages, 5 in high",
        _ => return None,
    })
}

/// studioMID: a template's own submission spec, where it differs from its journal card's.
fn template_spec(label: &str) -> Option<&'static str> {
    Some(match label {
        "Elsevier graphical abstract: 1328 × 531 px" => "At least 1328 × 531 px, 300 dpi or more, TIFF or EPS",
        "Elsevier visual abstract: 3 points" => "Elsevier's own PowerPoint template",
        "Cell Press graphical abstract: 1200 px square" => "1200 × 1200 px at 300 dpi, TIFF, PDF or JPG, Arial type",
        "STAR Protocols: steps in 2 columns" | "STAR Protocols: timeline" | "STAR Protocols: drawings to use" => {
            "STAR Protocols' own PowerPoint template"
        }
        _ => return None,
    })
}

/// studioMID: what the homepage's Journal Guide is opened at for a journal card: a search (`q`) or a list (`c`).
fn journal_guide(title: &str) -> Option<(&'static str, &'static str)> {
    Some(match title {
        "Yonsei Medical Journal (YMJ)" => ("q", "ymj"),
        "Clinical Endoscopy (CE)" => ("q", "clinical endoscopy"),
        "Journal of Korean Medical Science (JKMS)" => ("q", "jkms"),
        "Elsevier journals" => ("q", "elsevier"),
        "Cell Press journals" => ("q", "cell graphical"),
        "ACS journals" => ("q", "acs toc"),
        "Royal Society of Chemistry (RSC)" => ("q", "rsc toc"),
        "Figure sizes" => ("c", "figure"),
        _ => return None,
    })
}

/// studioMID: a spec line, in small type, wrapping in its card.
fn spec_line(ui: &mut Ui, spec: &'static str) {
    let _ = Text::new(tl!(spec)).role(TypeRole::Caption).show(ui);
}

/// Every template link, for the favourites row: (card title, link label, what it opens).
fn all_cards() -> impl Iterator<Item = (&'static str, &'static str, TemplateChoice)> {
    KOREAN_CARDS
        .iter()
        .chain(INTERNATIONAL_CARDS)
        .chain(FIGURE_CARDS)
        .flat_map(|(title, items)| items.iter().map(move |(label, choice)| (*title, *label, *choice)))
}

/// The template chosen and the hearts, shared by the Home sections.
type Picks = std::cell::RefCell<(Option<TemplateChoice>, Vec<String>)>;

/// "My work files" stands beside the page when the Home screen is at least this wide, and is this wide.
const WORK_BESIDE: f32 = 980.0;
const WORK_WIDTH: f32 = 330.0;

/// studioMID: a Templates section: its cards, as the Learn section draws its cards, each link with a heart, or (grid
/// view) every template as a picture of its own. It records the template chosen in `picks`. `note` adds the line on
/// journals changing their templates, and puts the list/grid switch at the section's top right when no template is a favourite.
fn journal_templates(ui: &mut Ui, picks: &Picks, view: &std::cell::Cell<RecentView>, title: &'static str, cards: Cards, note: bool) {
    let mut section = Section::fixed(title).quiet_header().header_gap(Gap::PageHeading);
    // 즐겨찾기가 있으면 목록·그리드 단추는 맨 위 즐겨찾기 칸에, 없으면 이 칸 오른쪽 위에
    if note && marked_favorites(&picks.borrow().1).is_empty() {
        section = section.controls(move |ui, _| view_switch(ui, view));
    }
    let grid = view.get() == RecentView::Grid;
    let _ = section.show(ui, |ui, _| {
        let _ = Stack::new().gap(Gap::Stack).fill_width().show(ui, |ui, _| {
            if grid {
                template_grid(ui, picks, cards);
            } else {
                // 목록: 그림 없이 글자만, 좁은 칸에 많이 (학회지 이름과 템플릿 이름 목록). 칸마다 카드를 차례로 쌓음:
                // 격자(Grid)는 글자 목록 카드의 높이를 줄 수보다 낮게 잡아 아래가 잘려서, 세로 칸에 바로 쌓음
                let across = text_columns(ui.available_width()).len().max(1);
                let gap = ui.spacing().item_spacing.y * 2.0;
                ui.columns(across, |cols| {
                    for (k, (title, items)) in cards.iter().enumerate() {
                        let ui = &mut cols[k % across];
                        let card = Stack::new().surface(SurfaceKind::Raised).pad(Pad::Control).gap(Gap::Tight).fill_width();
                        let _ = card.show(ui, |ui, _| {
                            journal_title(ui, picks, title, TypeRole::BodyStrong, true);
                            template_text_list(ui, title, items, picks);
                        });
                        ui.add_space(gap);
                    }
                });
            }
            if note {
                let _ = Text::new(tl!("JKMS has no official template, so it opens a blank 16:9 page. Journals change their templates: check the journal's instructions for authors before you submit."))
                    .role(TypeRole::Caption)
                    .show(ui);
            }
        });
    });
}

/// studioMID: grid view: every template of `cards` as a card of its own: its picture (a click opens it), its journal,
/// and its heart and name.
fn template_grid(ui: &mut Ui, picks: &Picks, cards: Cards) {
    let across = if ui.available_width() + 0.5 >= Env::of(ui).tokens.size.page.column { FOUR } else { TWO };
    let _ = Grid::new(across).gap(Gap::Section).cells(CellAlign::Top).fill_width().show(ui, |ui, _| {
        for (title, items) in cards {
            for (label, choice) in *items {
                let card = Stack::new().surface(SurfaceKind::Raised).pad(Pad::Regular).gap(Gap::Stack).fill_width();
                let _ = card.show(ui, |ui, _| {
                    let width = ui.available_width();
                    if template_picture(ui, label, width, width * 0.58).clicked() {
                        picks.borrow_mut().0 = Some(*choice);
                    }
                    journal_title(ui, picks, title, TypeRole::Caption, false);
                    let _ = ui.horizontal_top(|ui| {
                        let key = crate::mid_host::template_fav_key(label);
                        let on = picks.borrow().1.contains(&key);
                        let hover = if on { tl!("Remove from favorites") } else { tl!("Add to favorites: it moves to the top") };
                        if top_mark(ui, 14.0, |ui| crate::mid_host::heart(ui, on, 14.0, &hover)) {
                            crate::mid_host::toggle_favorite(&mut picks.borrow_mut().1, &key);
                        }
                        if clicked(&Link::new(tl!(*label)).wrap(Wrap::Wrap).id_salt(("mid-grid", *label)).show(ui)) {
                            picks.borrow_mut().0 = Some(*choice);
                        }
                    });
                    if let Some(spec) = template_spec(label).or_else(|| journal_spec(title)) {
                        spec_line(ui, spec);
                    }
                });
            }
        }
    });
}

/// A template's picture fitted inside a `width` × `height` box on a white ground, framed; a click on it opens the
/// template, and the pointer shows it can be clicked.
fn template_picture(ui: &mut Ui, label: &str, width: f32, height: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width.max(40.0), height.max(30.0)), egui::Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, egui::Color32::WHITE);
    if let Some((name, bytes)) = preview_bytes(label)
        && let Some(texture) = preview_texture(ui, name, bytes)
    {
        let [w, h] = texture.size();
        let scale = ((rect.width() - 8.0) / w.max(1) as f32).min((rect.height() - 8.0) / h.max(1) as f32);
        let at = egui::Rect::from_center_size(rect.center(), egui::vec2(w as f32 * scale, h as f32 * scale));
        painter.image(texture.id(), at, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
    }
    let stroke = if response.hovered() { ui.visuals().selection.stroke } else { egui::Stroke::new(1.0, egui::Color32::from_gray(110)) };
    ui.painter().rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Inside);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// studioMID: a favourite on the Home screen: a journal card (all its templates) or one template.
enum Fav {
    Journal(&'static str, &'static [(&'static str, TemplateChoice)]),
    One(&'static str, &'static str, TemplateChoice),
}

/// studioMID: the favourite templates in the order the user keeps them (marked order, then dragged), each with its key.
fn marked_favorites(keys: &[String]) -> Vec<(String, Fav)> {
    keys.iter()
        .filter_map(|k| {
            let fav = if let Some(title) = k.strip_prefix("journal:") {
                KOREAN_CARDS.iter().chain(INTERNATIONAL_CARDS).chain(FIGURE_CARDS).find(|(t, _)| *t == title).map(|(t, items)| Fav::Journal(t, items))
            } else {
                let label = k.strip_prefix("template:")?;
                all_cards().find(|(_, l, _)| *l == label).map(|(t, l, c)| Fav::One(t, l, c))
            };
            fav.map(|f| (k.clone(), f))
        })
        .collect()
}

/// studioMID: the list/grid switch of the Home screen's templates, at the top right of the first templates section
/// shown (Favorite templates when there are any, else the Korean journals), so it stays at the top.
fn view_switch(ui: &mut Ui, view: &std::cell::Cell<RecentView>) {
    let entries = [
        Entry::new(RecentView::List, tl!("List: each journal's templates")).icon(IconId::new("list")),
        Entry::new(RecentView::Grid, tl!("Grid: every template as a picture")).icon(IconId::new("layout_grid")),
    ];
    let mut v = view.get();
    let _ = Segmented::new(tl!("Template view"), Bind::bound(&mut v), &entries).show(ui);
    view.set(v);
}

/// studioMID: the templates marked with a heart, first on the Home screen, each a card with its picture; none, no
/// section.
fn favorite_templates(ui: &mut Ui, picks: &Picks, view: &std::cell::Cell<RecentView>) {
    let grid = view.get() == RecentView::Grid;
    // 끌어서 놓기로 순서를 바꿀 때 들고 다니는 즐겨찾기 이름
    struct FavDrag(String);
    let marked = marked_favorites(&picks.borrow().1);
    if marked.is_empty() {
        return;
    }
    let section = Section::fixed(tl!("Favorite templates")).quiet_header().header_gap(Gap::PageHeading).controls(move |ui, _| {
        let _ = ui.horizontal(|ui| {
            clear_favorite_templates(ui, picks);
            view_switch(ui, view);
        });
    });
    let _ = section.show(ui, |ui, _| {
        let across = favorite_columns(ui.available_width());
        let _ = Grid::new(across).gap(Gap::Section).cells(CellAlign::Top).fill_width().show(ui, |ui, _| {
            for (key, fav) in &marked {
                let card = Stack::new().surface(SurfaceKind::Raised).pad(Pad::Regular).gap(Gap::Stack).fill_width();
                let _ = card.show(ui, |ui, _| {
                    // 카드 안쪽을 잡고 끌어 다른 즐겨찾기 카드 위에 놓으면 그 자리로 옮겨짐 (링크·점 누르기는 그대로).
                    // 끌기 영역을 카드 바깥에 두면 바둑판(Grid) 배치가 깨져 카드가 한 줄에 하나씩 커졌음
                    let drag_id = egui::Id::unique(("mid-fav-drag", key.as_str()));
                    let held = ui.dnd_drag_source(drag_id, FavDrag(key.clone()), |ui| {
                        // 끌 때 카드 상자도 함께 움직이게: 내용 밑에 카드 바탕 자리를 먼저 잡아 두고, 끄는 중이면 채움
                        let under = ui.painter().add(egui::Shape::Noop);
                        show_favorite(ui, picks, fav, grid);
                        if ui.ctx().is_being_dragged(drag_id) {
                            let env = Env::of(ui);
                            let raised = StyleCx::of_env(ui.ctx(), &env).surface(SurfaceKind::Raised);
                            let rect = ui.min_rect().expand(14.0);
                            ui.painter().set(under, egui::epaint::RectShape::filled(rect, raised.radius, raised.fill));
                            let edge = egui::Stroke::new(2.0, crate::mid_host::FAV_ORANGE);
                            ui.painter().rect_stroke(rect, raised.radius, edge, egui::StrokeKind::Outside);
                        }
                    });
                    let response = held.response;
                    if response.dnd_hover_payload::<FavDrag>().is_some_and(|p| p.0 != *key) {
                        let stroke = egui::Stroke::new(2.0, crate::mid_host::FAV_ORANGE);
                        ui.painter().rect_stroke(response.rect.expand(6.0), 6.0, stroke, egui::StrokeKind::Outside);
                    }
                    if let Some(p) = response.dnd_release_payload::<FavDrag>() {
                        crate::mid_host::move_favorite(&mut picks.borrow_mut().1, &p.0, key);
                    }
                });
            }
        });
    });
}

/// studioMID: what a favourite card holds: a journal's name and its templates (in the grid view, the first one's
/// picture too), or one template's journal, link and picture.
fn show_favorite(ui: &mut Ui, picks: &Picks, fav: &Fav, grid: bool) {
    match fav {
        Fav::Journal(title, items) => {
            // 같은 학회지 카드가 아래 칸에도 있으니 이름표(id)를 따로 둠. 바둑판 칸이 좁아 템플릿은 글자
            // 목록으로, 그림 보기에서는 첫 템플릿 그림 하나만
            let _ = ui.push_id(("mid-fav-journal", *title), |ui| {
                journal_title(ui, picks, title, TypeRole::BodyStrong, true);
                template_text_list(ui, title, items, picks);
                if grid && let Some((label, _)) = items.first() {
                    let width = ui.available_width();
                    template_preview(ui, label, width);
                }
            });
        }
        Fav::One(title, label, choice) => {
            let _ = Text::new(tl!(*title)).role(TypeRole::Caption).show(ui);
            let _ = ui.horizontal_top(|ui| {
                let key = crate::mid_host::template_fav_key(label);
                if top_mark(ui, 16.0, |ui| crate::mid_host::heart(ui, true, 16.0, &tl!("Remove from favorites"))) {
                    crate::mid_host::toggle_favorite(&mut picks.borrow_mut().1, &key);
                }
                if clicked(&Link::new(tl!(*label)).wrap(Wrap::Wrap).id_salt(("mid-fav", *label)).show(ui)) {
                    picks.borrow_mut().0 = Some(*choice);
                }
            });
            if let Some(spec) = template_spec(label).or_else(|| journal_spec(title)) {
                spec_line(ui, spec);
            }
            if grid {
                let width = ui.available_width();
                template_preview(ui, label, width);
            }
        }
    }
}

/// studioMID: Clear favorites, beside the list/grid switch: takes every template and journal out of the favourites
/// (the picture favourites stay). The first click asks for a second within four seconds, so one slip clears nothing.
fn clear_favorite_templates(ui: &mut Ui, picks: &Picks) {
    let id = egui::Id::unique("mid-fav-clear-armed");
    let now = ui.input(|i| i.time);
    let armed = ui.ctx().data(|d| d.get_temp::<f64>(id)).is_some_and(|at| now - at < 4.0);
    let (label, tip) = if armed {
        (tl!("Click again to clear"), tl!("Click again to take every template out of favorites"))
    } else {
        (tl!("Clear favorites"), tl!("Take every template out of favorites"))
    };
    if Button::new(label).tooltip(tip).show(ui).clicked() {
        if armed {
            picks.borrow_mut().1.retain(|k| !k.starts_with("journal:") && !k.starts_with("template:"));
            ui.ctx().data_mut(|d| d.remove::<f64>(id));
        } else {
            ui.ctx().data_mut(|d| d.insert_temp(id, now));
        }
    } else if armed {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
    }
}

/// studioMID: a template card's journal name with a heart before it: the heart puts the whole journal (all its
/// templates) in Favorite templates at the top of the Home screen.
fn journal_title(ui: &mut Ui, picks: &Picks, title: &'static str, role: TypeRole, guide: bool) {
    let _ = ui.horizontal_wrapped(|ui| {
        let key = crate::mid_host::journal_fav_key(title);
        let on = picks.borrow().1.contains(&key);
        let hover = if on { tl!("Remove this journal from favorites") } else { tl!("Add this journal to favorites: it moves to the top") };
        if crate::mid_host::journal_heart(ui, on, 16.0, &hover) {
            crate::mid_host::toggle_favorite(&mut picks.borrow_mut().1, &key);
        }
        let _ = Text::new(tl!(title)).role(role).show(ui);
        // 투고 규정: 홈페이지 Journal Guide를 이 학회지로 찾은 화면으로 엶 (MID 홈페이지 안에서만)
        if guide
            && crate::mid_host::with(|h| h.hosted)
            && let Some((param, value)) = journal_guide(title)
            && clicked(
                &Link::new(tl!("Instructions"))
                    .tooltip(tl!("Open this journal's instructions in the Journal Guide"))
                    .id_salt(("mid-guide", title))
                    .show(ui),
            )
        {
            crate::mid_host::send(json!({ "act": "journal-guide", (param): value }));
        }
    });
    if guide && let Some(spec) = journal_spec(title) {
        spec_line(ui, spec);
    }
}

/// studioMID: "My work files": the files of the user's team folders and connected cloud drives that the MID page
/// lists, newest first, filtered by place; a click opens one (the page opens it, as Open does). `beside` draws it as
/// a column of its own beside the page, else as a section of the page.
fn work_files(ui: &mut Ui, beside: bool) {
    use crate::mid_host;
    let (hosted, loaded, sources, files, source) =
        mid_host::with(|h| (h.hosted, h.work_loaded, h.sources.clone(), h.files.clone(), h.source.clone()));
    let body = |ui: &mut Ui| {
        let _ = ui.horizontal(|ui| {
            let _ = Text::new(tl!("My work files")).role(TypeRole::BodyStrong).show(ui);
            if hosted && clicked(&Link::new(tl!("Refresh")).id_salt("mid-work-refresh").show(ui)) {
                mid_host::send(json!({ "act": "work-refresh" }));
            }
        });
        let _ = Text::new(tl!("Save to a team folder or your cloud drive, so the people you work with always see the latest file."))
            .role(TypeRole::Caption)
            .show(ui);
        ui.add_space(6.0);
        if !hosted || !loaded {
            let _ = Text::new(tl!("Your team folders and cloud drives show here when MID Canvas runs on the studioMID site."))
                .role(TypeRole::Caption)
                .show(ui);
            return;
        }
        // The places: all of them, then each team folder and drive; a drive not yet connected offers to connect.
        let _ = ui.horizontal_wrapped(|ui| {
            if ui.selectable_label(source.is_none(), tl!("All")).clicked() {
                mid_host::with(|h| h.source = None);
            }
            for s in &sources {
                if s.connected {
                    if ui.selectable_label(source.as_deref() == Some(s.id.as_str()), s.label.as_str()).clicked() {
                        mid_host::with(|h| h.source = Some(s.id.clone()));
                    }
                } else if ui
                    .button(format!("{} {}", s.label, tl!("Connect")))
                    .on_hover_text(tl!("Connect this drive to list and open its files here"))
                    .clicked()
                {
                    mid_host::send(json!({ "act": "work-connect", "src": s.id }));
                }
            }
        });
        ui.add_space(6.0);
        let shown: Vec<&mid_host::WorkFile> = files.iter().filter(|f| source.as_ref().is_none_or(|s| &f.src == s)).collect();
        if shown.is_empty() {
            let _ =
                Text::new(tl!("No files here yet. Files you save to a team folder or a connected drive show here.")).role(TypeRole::Caption).show(ui);
            return;
        }
        let label_of = |src: &str| sources.iter().find(|s| s.id == src).map_or_else(String::new, |s| s.label.clone());
        let list = |ui: &mut Ui| {
            for f in &shown {
                if clicked(&Link::new(f.name.clone()).id_salt(("mid-work", f.src.as_str(), f.id.as_str())).show(ui)) {
                    mid_host::send(json!({ "act": "work-open", "src": f.src, "id": f.id, "name": f.name }));
                }
                let meta = [label_of(&f.src), f.when.clone(), f.by.clone()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
                let _ = Text::new(meta).role(TypeRole::Caption).show(ui);
                ui.add_space(6.0);
            }
        };
        if beside {
            egui::ScrollArea::vertical().id_salt("mid-work-list").auto_shrink([false, false]).show(ui, list);
        } else {
            list(ui);
        }
    };
    if beside {
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0.0, ui.visuals().faint_bg_color);
        ui.painter().vline(rect.left(), rect.y_range(), ui.visuals().widgets.noninteractive.bg_stroke);
        let mut inner =
            ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(16.0, 20.0))).layout(egui::Layout::top_down(egui::Align::Min)));
        body(&mut inner);
    } else {
        let section = Section::fixed(tl!("My work files")).quiet_header().header_gap(Gap::PageHeading);
        let _ = section.show(ui, |ui, _| {
            let card = Stack::new().surface(SurfaceKind::Raised).pad(Pad::Regular).gap(Gap::Stack).fill_width();
            let _ = card.show(ui, |ui, _| body(ui));
        });
    }
}

/// studioMID: a favourite mark `size` square set down to sit on a link's first line, for rows whose link wraps to more
/// lines (the row aligns to its top, so the mark stays beside the first line, not between the lines).
fn top_mark(ui: &mut Ui, size: f32, mark: impl FnOnce(&mut Ui) -> bool) -> bool {
    let line = ui.text_style_height(&egui::TextStyle::Body);
    ui.vertical(|ui| {
        ui.add_space(((line - size) / 2.0).max(0.0) + 1.0);
        mark(ui)
    })
    .inner
}

/// studioMID: list view: a journal's templates as plain links, each with its heart, all shown (no picture, no scroll),
/// so many templates fit in little room.
fn template_text_list(ui: &mut Ui, title: &'static str, items: &'static [(&'static str, TemplateChoice)], picks: &Picks) {
    // 한 덩어리로 그려야 카드가 줄 수만큼 높아짐 (줄마다 따로 두면 줄 사이 간격만큼 카드 아래가 잘림)
    // 줄 사이 간격(item_spacing)은 카드 높이 계산에 들어가지 않아 줄이 많을수록 카드 아래가 잘렸음: 간격을 0으로 두고
    // 줄마다 높이를 직접 잡아 카드가 줄 수만큼 정확히 높아지게 함
    let _ = ui.vertical(|ui| {
        let row = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
        ui.spacing_mut().item_spacing.y = 0.0;
        for (label, choice) in items {
            text_list_row(ui, title, label, choice, picks, row);
        }
    });
}

/// One template link of the text list: its heart and its name.
fn text_list_row(ui: &mut Ui, title: &'static str, label: &'static str, choice: &TemplateChoice, picks: &Picks, height: f32) {
    {
        // 긴 이름은 카드 폭에서 다음 줄로 넘김 (한 줄로 두면 카드 끝에서 잘렸음), 점은 첫 줄 높이에 맞춤
        let _ = ui.horizontal_top(|ui| {
            ui.set_min_height(height);
            ui.add_space(2.0);
            let key = crate::mid_host::template_fav_key(label);
            let on = picks.borrow().1.contains(&key);
            let hover = if on { tl!("Remove from favorites") } else { tl!("Add to favorites: it moves to the top") };
            if top_mark(ui, 13.0, |ui| crate::mid_host::heart(ui, on, 13.0, &hover)) {
                crate::mid_host::toggle_favorite(&mut picks.borrow_mut().1, &key);
            }
            let _ = ui.vertical(|ui| {
                if clicked(&Link::new(tl!(label)).wrap(Wrap::Wrap).id_salt(("mid-text", title, label)).show(ui)) {
                    picks.borrow_mut().0 = Some(*choice);
                }
                if let Some(spec) = template_spec(label) {
                    spec_line(ui, spec);
                }
            });
        });
    }
}

/// The picture of the template a link opens, at most `width` wide (and 170 points high), with a thin frame.
fn template_preview(ui: &mut Ui, label: &str, width: f32) {
    let Some((name, bytes)) = preview_bytes(label) else { return };
    let Some(texture) = preview_texture(ui, name, bytes) else { return };
    let [w, h] = texture.size();
    let aspect = h as f32 / w.max(1) as f32;
    let mut size = egui::vec2(width.max(40.0), width.max(40.0) * aspect);
    if size.y > 170.0 {
        size = egui::vec2(170.0 / aspect, 170.0);
    }
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().image(texture.id(), rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
    ui.painter().rect_stroke(rect, 0.0, egui::Stroke::new(1.0, egui::Color32::from_gray(110)), egui::StrokeKind::Inside);
}

/// The preview's texture, decoded once and kept for the session.
fn preview_texture(ui: &Ui, name: &'static str, bytes: &'static [u8]) -> Option<egui::TextureHandle> {
    let id = egui::Id::unique(("mid-template-texture", name));
    if let Some(texture) = ui.ctx().data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(texture);
    }
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let color = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
    let texture = ui.ctx().load_texture(format!("mid-template-{name}"), color, egui::TextureOptions::LINEAR);
    ui.ctx().data_mut(|d| d.insert_temp(id, texture.clone()));
    Some(texture)
}

macro_rules! preview {
    ($file:literal) => {
        Some(($file, include_bytes!(concat!("../../assets/template-previews/", $file)) as &'static [u8]))
    };
}

/// The preview picture of each template link.
fn preview_bytes(label: &str) -> Option<(&'static str, &'static [u8])> {
    match label {
        "All three sizes" => preview!("figure-sizes.png"),
        "1 column (3.75 in)" => preview!("figure-1.png"),
        "1.5 columns (5.5 in)" => preview!("figure-15.png"),
        "2 columns (7.5 in)" => preview!("figure-2.png"),
        "Graphical abstract" => preview!("ymj-ga.png"),
        "Layout A: 3 panels" => preview!("ce-ga-a.png"),
        "Layout B: 3 panels, arrows" => preview!("ce-ga-b.png"),
        "Layout C: Aims and 2 rows" => preview!("ce-ga-c.png"),
        "Layout D: 2 panels" => preview!("ce-ga-d.png"),
        "Layout E: 2 panels, arrow" => preview!("ce-ga-e.png"),
        "Layout F: 1 panel" => preview!("ce-ga-f.png"),
        "Blank 16:9 graphical abstract" => preview!("jkms-blank.png"),
        "Elsevier visual abstract: 3 points" => preview!("elsevier-va.png"),
        "Elsevier graphical abstract: 1328 × 531 px" => preview!("elsevier-ga-size.png"),
        "Cell Press graphical abstract: 1200 px square" => preview!("cell-ga-size.png"),
        "STAR Protocols: steps in 2 columns" => preview!("star-ga-1.png"),
        "STAR Protocols: timeline" => preview!("star-ga-2.png"),
        "STAR Protocols: drawings to use" => preview!("star-ga-3.png"),
        "ACS TOC graphic: 3.25 × 1.75 in" => preview!("acs-toc.png"),
        "RSC TOC graphic: 8 × 4 cm" => preview!("rsc-toc.png"),
        _ => None,
    }
}

/// Open the template chosen in the Templates section; a step that fails says why in the status bar.
fn use_template(app: &mut VectorcraftApp, choice: TemplateChoice) {
    match choice {
        TemplateChoice::Pdf(name, bytes) => crate::io::open_bytes_reporting(app, name, bytes),
        TemplateChoice::Blank16x9(name) => {
            if let Err(e) = app.run("file.new", json!({ "width": 960, "height": 540, "units": "Inches", "name": name })) {
                app.status(e);
            }
        }
        TemplateChoice::Sized(name, width, height, units) => {
            if let Err(e) = app.run("file.new", json!({ "width": width, "height": height, "units": units, "name": name })) {
                app.status(e);
            }
        }
        TemplateChoice::Figure(boards) => {
            let Some(((width, name), rest)) = boards.split_first() else { return };
            let mut steps = vec![
                ("file.new", json!({ "width": width, "height": FIGURE_HEIGHT, "units": "Inches", "name": "Figure template" })),
                ("artboard.setProps", json!({ "index": 0, "name": name })),
            ];
            for (width, name) in rest {
                steps.push(("artboard.new", json!({ "width": width, "height": FIGURE_HEIGHT, "name": name })));
            }
            for (command, args) in steps {
                if let Err(e) = app.run(command, args) {
                    app.status(e);
                    return;
                }
            }
            if !rest.is_empty() {
                // Shows all the artboards; the document is made either way.
                let _ = app.run("view.fitAll", json!({}));
            }
        }
    }
}

/// MID Canvas's heading for the Home screen's recent files, "Recent Files", over the framework's "Recent". Outside
/// English, a language whose catalog does not translate it keeps the framework's translation.
// Workaround for craft-libs#4890: once the craft-libs pin includes it, the start screen's `recent_title` heads the
// list, and this word row is removed.
fn recent_words(lang: crate::i18n::Lang) -> Option<WordRows> {
    const ENGLISH: &str = "Recent Files";
    let shown = crate::i18n::tr(lang, ENGLISH);
    let word = ShellWords::word("startScreen.recent")?;
    (lang == crate::i18n::Lang::EN || shown != ENGLISH).then(|| WordRows::new().row(word, shown))
}

/// What the start screen's user did. A command that fails says why in the status bar (#6160).
fn run_action(app: &mut VectorcraftApp, action: StartAction) {
    fn run(app: &mut VectorcraftApp, id: &str, params: serde_json::Value) {
        if let Err(e) = app.run(id, params) {
            app.status(e);
        }
    }
    match action {
        StartAction::New => run(app, "file.newDialog", json!({})),
        StartAction::Open => run(app, "file.open", json!({})),
        // A failure is reported to the user there.
        StartAction::OpenRecent(path) => drop(crate::io::open_reporting(app, &path.to_string_lossy())),
        StartAction::UseTemplate(name) if name == NEW_DIALOG_CARD => run(app, "file.newDialog", json!({})),
        StartAction::UseTemplate(name) => run(app, "file.new", json!({ "preset": name })),
        StartAction::ClearRecent => run(app, "file.clearRecent", json!({})),
        StartAction::RemoveRecent(path) => app.ui.recent_files.retain(|recent| std::path::Path::new(recent) != path),
        StartAction::RevealRecent(path) => {
            // PLAN: `io::export` is a private module of `io`; `reveal_path` needs a re-export from io.rs (unowned).
            if let Err(e) = crate::io::export::reveal_path(app, &path.to_string_lossy()) {
                app.status(e);
            }
        }
        // The Home screen offers no pinned folders.
        _ => {}
    }
}

/// The Home screen's Learn section, after the new-file presets: a Column page section whose heading row ends in the
/// Quick skill guide link, which shows the Learn panel's list of skills (`learn.skills`), over a card per skill: its
/// title over its tutorials as links, each showing the panel at its steps (`learn.show`). The four cards stand in one
/// row in a column at its full `size.page.column` width, and two by two in a narrower one. The start screen may run
/// this twice in a pass, so it only draws and records the command chosen in `pressed`.
fn learn(ui: &mut Ui, pressed: &mut Option<(&'static str, serde_json::Value)>) {
    use crate::panels::learn::catalog::SKILLS;
    let (mut guide, mut tutorial) = (false, None);
    let across = if ui.available_width() + 0.5 >= Env::of(ui).tokens.size.page.column { FOUR } else { TWO };
    let section = Section::fixed(tl!("Learn")).quiet_header().header_gap(Gap::PageHeading);
    let _ = section.controls(|ui, _| guide |= clicked(&Link::new(tl!("Quick skill guide")).show(ui))).show(ui, |ui, _| {
        let _ = Grid::new(across).gap(Gap::Section).cells(CellAlign::Top).fill_width().show(ui, |ui, _| {
            for skill in SKILLS {
                let card = Stack::new().surface(SurfaceKind::Raised).pad(Pad::Regular).gap(Gap::Stack).fill_width();
                let _ = card.show(ui, |ui, _| {
                    let _ = Text::new(tl!(skill.title)).role(TypeRole::BodyStrong).show(ui);
                    let _ = Stack::new().gap(Gap::PageLink).show(ui, |ui, _| {
                        for t in skill.tutorials {
                            if clicked(&Link::new(tl!(t.title)).id_salt(t.id).show(ui)) {
                                tutorial = Some(t.id);
                            }
                        }
                    });
                });
            }
        });
    });
    if guide {
        *pressed = Some(("learn.skills", json!({})));
    } else if let Some(id) = tutorial {
        *pressed = Some(("learn.show", json!({ "tutorial": id })));
    }
}
