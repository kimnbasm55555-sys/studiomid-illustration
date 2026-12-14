use craft::behavior::{ColumnWidth, IconId};
use craft::i18n::WordSet as _;
use craft::ui::buttons::{Link, LinkLook};
use craft::ui::contract::{Bind, Gap, Pad, Props as _, Show as _, ShowContainer as _, clicked};
use craft::ui::display::Text;
use craft::ui::layout::CellAlign;
use craft::ui::layout_components::{Grid, Stack};
use craft::ui::runtime::env::{Env, Overrides, WordRows, WordsOverride, with_env};
use craft::ui::sections::Section;
use craft::ui::shell::{RecentFile, ShellWords, StartAction, StartLayout, StartLink, StartPlace, StartScreen, Template};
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
    let mut chosen = None;
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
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
    let start = StartScreen::new(Bind::bound(&mut app.ui.home_view), Bind::bound(&mut app.ui.home_sort), &recent)
        .layout(StartLayout::Column)
        .title(tl!("Welcome to studioMID Illustration"))
        .subtitle(tl!("Vector illustration — fast, open, scriptable."))
        .new_label(tl!("New file"))
        .open_label(tl!("Open"))
        .max_recent(6)
        .templates(&templates)
        .templates_title(tl!("Quickly start a new file"))
        .links(&links)
        .links_title(tl!("Community"))
        .section(StartPlace::BeforeRecent, |ui, _| journal_templates(ui, &mut chosen))
        .section(StartPlace::AfterSections, |ui, _| learn(ui, &mut pressed));
    let out = with_env(&mut child, set_env, |ui| start.show(ui));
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

/// The Templates section's cards: a title over its templates. The journals' own templates are in
/// `assets/journal-templates` (its README says where each came from).
const TEMPLATE_CARDS: &[(&str, &[(&str, TemplateChoice)])] = &[
    (
        "Figure sizes",
        &[
            ("All three sizes", TemplateChoice::Figure(&[FIGURE_1, FIGURE_15, FIGURE_2])),
            ("1 column (3.75 in)", TemplateChoice::Figure(&[FIGURE_1])),
            ("1.5 columns (5.5 in)", TemplateChoice::Figure(&[FIGURE_15])),
            ("2 columns (7.5 in)", TemplateChoice::Figure(&[FIGURE_2])),
        ],
    ),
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
    (
        "Journal of Korean Medical Science (JKMS)",
        &[("Blank 16:9 graphical abstract", TemplateChoice::Blank16x9("JKMS graphical abstract"))],
    ),
];

/// studioMID: the Templates section right under New and Open: figure sizes and the journals' graphical abstract
/// templates, a card each, as the Learn section draws its cards. It records the template chosen in `chosen`.
fn journal_templates(ui: &mut Ui, chosen: &mut Option<TemplateChoice>) {
    let across = if ui.available_width() + 0.5 >= Env::of(ui).tokens.size.page.column { FOUR } else { TWO };
    let section = Section::fixed(tl!("Templates")).quiet_header().header_gap(Gap::PageHeading);
    let _ = section.show(ui, |ui, _| {
        let _ = Stack::new().gap(Gap::Stack).fill_width().show(ui, |ui, _| {
            let _ = Grid::new(across).gap(Gap::Section).cells(CellAlign::Top).fill_width().show(ui, |ui, _| {
                for (title, items) in TEMPLATE_CARDS {
                    let card = Stack::new().surface(SurfaceKind::Raised).pad(Pad::Regular).gap(Gap::Stack).fill_width();
                    let _ = card.show(ui, |ui, _| {
                        let _ = Text::new(tl!(*title)).role(TypeRole::BodyStrong).show(ui);
                        let _ = Stack::new().gap(Gap::PageLink).show(ui, |ui, _| {
                            for (label, choice) in *items {
                                if clicked(&Link::new(tl!(*label)).id_salt(*label).show(ui)) {
                                    *chosen = Some(*choice);
                                }
                            }
                        });
                    });
                }
            });
            let _ = Text::new(tl!("JKMS has no official template, so it opens a blank 16:9 page. Journals change their templates: check the journal's instructions for authors before you submit."))
                .role(TypeRole::Caption)
                .show(ui);
        });
    });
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

/// studioMID Illustration's heading for the Home screen's recent files, "Recent Files", over the framework's "Recent". Outside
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
