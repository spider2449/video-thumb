//! Renders every popup (dialogs, context menu, dropdown menus) headlessly in all
//! themes, both languages and two window sizes, then reports any widget that is
//! clipped, off screen, or whose text got elided.

use super::theme::PLATINUM_SETTING;
use super::{ContextMenu, MainWindow, ScreenshotDialog, SettingsDialog, TagManager};
use crate::app::App;
use crate::db::{Database, FileEntry, SafeMutexExt};
use crate::lang::Lang;
use eframe::egui;

const SCREENS: [[f32; 2]; 2] = [[1280.0, 720.0], [1024.0, 640.0]];
const THEMES: [&str; 3] = ["light", "dark", PLATINUM_SETTING];

struct Scenario {
    name: &'static str,
    setup: fn(&mut App, egui::Rect),
    /// Widgets (recorded with `audit_mark`) to click open, in order.
    clicks: &'static [&'static str],
}

fn sample_file(id: i64, path_id: i64) -> FileEntry {
    let name = "Summer Vacation 2026 - Beach Day.mp4";
    FileEntry {
        id,
        path_id,
        file_path: format!("D:\\Videos\\Movies\\{name}"),
        file_name: name.to_owned(),
        file_ext: "mp4".to_owned(),
        thumbnail_path: None,
        file_size: 734_003_200,
        modified_at: chrono::Utc::now(),
        rating: 3,
        has_custom_thumb: true,
        created_at: chrono::Utc::now(),
    }
}

fn build_app(lang: Lang, theme: &str) -> App {
    let mut app = App::from_db(Database::new_in_memory().unwrap());
    app.show_add_path = false;
    app.lang = lang;
    app.current_theme = theme.to_owned();
    let (movies, archive, file_id) = {
        let db = app.db.safe_lock();
        let movies = db.add_path("D:\\Videos\\Movies", "Movies").unwrap();
        let archive = db.add_path("E:\\Archive\\Family recordings", "Family recordings").unwrap();
        let file_id = db.upsert_file(&sample_file(0, movies)).unwrap();
        for (name, color) in [("Favourite", "#FF5733"), ("Holiday", "#3357FF"), ("To watch later", "#33FF57")] {
            db.create_tag(name, color).unwrap();
        }
        let tags = db.get_all_tags().unwrap();
        db.add_tag_to_file(file_id, tags[0].id).unwrap();
        (movies, archive, file_id)
    };
    let _ = archive;
    app.watched_paths = app.db.safe_lock().get_all_paths().unwrap();
    app.tags = app.db.safe_lock().get_all_tags().unwrap();
    app.current_path_id = Some(movies);
    app.files.insert(movies, std::sync::Arc::new(vec![sample_file(file_id, movies)]));
    app
}

fn file_of(app: &App) -> FileEntry {
    app.files.values().next().unwrap()[0].clone()
}

fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario { name: "main window", setup: |_, _| {}, clicks: &[] },
        Scenario {
            name: "add path dialog",
            setup: |app, _| {
                app.show_add_path = true;
                app.add_path_path = "D:\\Videos\\Some very long folder name\\sub folder".into();
                app.add_path_display_name = "Some very long folder name".into();
                app.add_path_error = Some(crate::lang::t(app.lang, "path_not_exist").into());
            },
            clicks: &[],
        },
        Scenario {
            name: "remove path confirm",
            setup: |app, _| {
                let path = &app.watched_paths[0];
                app.remove_path_confirm = Some((path.id, path.display_name.clone()));
            },
            clicks: &[],
        },
        Scenario {
            name: "remove file confirm",
            setup: |app, _| app.remove_file_confirm = Some((file_of(app), true)),
            clicks: &[],
        },
        Scenario {
            name: "settings dialog",
            setup: |app, _| {
                let mut dialog = SettingsDialog::new();
                dialog.load(app);
                dialog.player_path = "C:\\Program Files\\VideoLAN\\VLC\\vlc.exe".into();
                dialog.data_dir = "D:\\Cache\\video-viewer".into();
                dialog.error = Some(crate::lang::t(app.lang, "thumb_size_range").into());
                app.settings_dialog = Some(dialog);
                app.show_settings = true;
            },
            clicks: &[],
        },
        Scenario {
            name: "tag manager (new tag, tag list open)",
            setup: |app, _| {
                let mut manager = TagManager::new();
                manager.error = Some(crate::lang::t(app.lang, "tag_name_empty").into());
                app.tag_manager = Some(manager);
                app.show_tag_manager = true;
            },
            clicks: &["tag_manager_existing"],
        },
        Scenario {
            name: "tag manager (editing)",
            setup: |app, _| {
                let tag = app.tags[0].clone();
                let mut manager = TagManager::new();
                manager.editing_tag_id = Some(tag.id);
                manager.edit_name = tag.name;
                manager.edit_color = tag.color;
                app.tag_manager = Some(manager);
                app.show_tag_manager = true;
            },
            clicks: &[],
        },
        Scenario {
            name: "context menu (top left)",
            setup: |app, _| open_context_menu(app, egui::pos2(120.0, 140.0)),
            clicks: &["context_move_to"],
        },
        Scenario {
            name: "context menu (bottom right)",
            setup: |app, screen| open_context_menu(app, screen.max - egui::vec2(40.0, 40.0)),
            clicks: &[],
        },
        Scenario {
            name: "context menu tag dropdown",
            setup: |app, _| open_context_menu(app, egui::pos2(120.0, 140.0)),
            clicks: &["context_add_tag"],
        },
        Scenario {
            name: "screenshot dialog",
            setup: |app, _| {
                let mut dialog = ScreenshotDialog::default();
                dialog.file = file_of(app);
                dialog.last_preview_time = dialog.current_time;
                app.screenshot_dialog = Some(dialog);
            },
            clicks: &[],
        },
        Scenario { name: "sort menu", setup: |_, _| {}, clicks: &["menu_sort"] },
        Scenario { name: "rating menu", setup: |_, _| {}, clicks: &["menu_rating"] },
        Scenario { name: "tag filter menu", setup: |_, _| {}, clicks: &["menu_tag"] },
        Scenario { name: "theme menu", setup: |_, _| {}, clicks: &["menu_theme"] },
    ]
}

fn open_context_menu(app: &mut App, pos: egui::Pos2) {
    let mut menu = ContextMenu::new();
    menu.file = Some(file_of(app));
    menu.click_pos = pos;
    app.context_menu = Some(menu);
}

fn frame(ctx: &egui::Context, app: &mut App, screen: egui::Rect, events: Vec<egui::Event>) -> egui::FullOutput {
    // Advance the clock so collapse/expand animations finish.
    let time = ctx.input(|input| input.time) + 1.0 / 30.0;
    ctx.run(
        egui::RawInput { screen_rect: Some(screen), events, time: Some(time), ..Default::default() },
        |ctx| {
            MainWindow::show_main(ctx, app);
        },
    )
}

fn click(ctx: &egui::Context, app: &mut App, screen: egui::Rect, pos: egui::Pos2) {
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame(ctx, app, screen, vec![egui::Event::PointerMoved(pos)]);
    frame(ctx, app, screen, vec![button(true)]);
    frame(ctx, app, screen, vec![button(false)]);
    // Move away so hover tooltips don't cover the popup.
    frame(ctx, app, screen, vec![egui::Event::PointerGone]);
}

fn audit(theme: &str, lang: Lang, size: [f32; 2], scenario: &Scenario) -> Vec<String> {
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
    let ctx = egui::Context::default();
    crate::setup_fonts(&ctx);
    super::theme::apply(&ctx, theme);
    let mut app = build_app(lang, theme);
    (scenario.setup)(&mut app, screen);

    let mut problems = Vec::new();
    for _ in 0..3 {
        frame(&ctx, &mut app, screen, vec![]);
    }
    let layers_before = popup_layers(&ctx).len();
    for name in scenario.clicks {
        let rect = ctx.data(|data| data.get_temp::<egui::Rect>(egui::Id::new(("popup_audit", *name))));
        match rect {
            Some(rect) => click(&ctx, &mut app, screen, rect.center()),
            None => problems.push(format!("cannot find `{name}` to click")),
        }
    }
    let output = (0..15).map(|_| frame(&ctx, &mut app, screen, vec![])).last().unwrap();

    let popup_layers = popup_layers(&ctx);
    if scenario.name != "main window" && popup_layers.is_empty() {
        problems.push("popup did not open".to_owned());
    }
    // Dropdowns open a popup layer of their own.
    let dropdowns = scenario.clicks.iter().filter(|name| name.starts_with("menu_") || **name == "context_add_tag").count();
    if popup_layers.len() < layers_before + dropdowns {
        problems.push(format!("dropdown did not open ({} popup layers, expected {})", popup_layers.len(), layers_before + dropdowns));
    }

    let popup_rects: Vec<egui::Rect> = popup_layers
        .iter()
        .filter_map(|layer| ctx.memory(|mem| mem.area_rect(layer.id)))
        .collect();
    for rect in &popup_rects {
        if !screen.expand(0.5).contains_rect(*rect) {
            problems.push(format!("popup {rect:?} extends past the screen {screen:?}"));
        }
    }

    // Text edits scroll their own content, so text clipped to one is expected.
    let mut text_edits = Vec::new();
    ctx.viewport(|vp| {
        for layer in &popup_layers {
            for widget in vp.this_pass.widgets.get_layer(*layer) {
                // egui registers an area's move handle before constraining it on screen.
                if widget.rect.width() <= 0.0 || widget.rect.height() <= 0.0 || widget.id == layer.id.with("move") {
                    continue;
                }
                if widget.sense.is_focusable() && widget.sense.senses_drag() {
                    text_edits.push(widget.rect);
                }
                let visible = widget.interact_rect;
                let cut = (visible.left() - widget.rect.left())
                    .max(widget.rect.right() - visible.right())
                    .max(visible.top() - widget.rect.top())
                    .max(widget.rect.bottom() - visible.bottom());
                if !visible.is_positive() || cut > 0.5 {
                    problems.push(format!(
                        "widget {:?} clipped by {cut:.1}px: full {:?}, visible {:?}",
                        widget.id, widget.rect, widget.interact_rect
                    ));
                }
            }
        }
    });

    // Text inside popups: elided or cut by its clip rectangle.
    for clipped in &output.shapes {
        let mut texts = Vec::new();
        collect_text(&clipped.shape, &mut texts);
        for (rect, text, elided) in texts {
            if !popup_rects.iter().any(|popup| popup.contains_rect(rect.shrink(1.0))) {
                continue;
            }
            if elided {
                problems.push(format!("text elided: {text:?}"));
            }
            let in_text_edit = text_edits.iter().any(|edit| edit.expand(1.0).contains_rect(clipped.clip_rect));
            if !in_text_edit && !clipped.clip_rect.expand(1.0).contains_rect(rect) {
                problems.push(format!("text clipped: {text:?} at {rect:?}, clip {:?}", clipped.clip_rect));
            }
        }
    }
    problems.sort();
    problems.dedup();
    problems
}

/// Layers drawn above the background panels: windows, menus, popups.
fn popup_layers(ctx: &egui::Context) -> Vec<egui::LayerId> {
    ctx.viewport(|vp| {
        vp.this_pass
            .widgets
            .layers()
            .map(|(layer, _)| *layer)
            .filter(|layer| !matches!(layer.order, egui::Order::Background | egui::Order::Tooltip))
            .collect()
    })
}

fn collect_text(shape: &egui::Shape, out: &mut Vec<(egui::Rect, String, bool)>) {
    match shape {
        egui::Shape::Text(text) => {
            if !text.galley.text().trim().is_empty() {
                out.push((text.visual_bounding_rect(), text.galley.text().to_owned(), text.galley.elided));
            }
        }
        egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect_text(shape, out)),
        _ => {}
    }
}

#[test]
fn every_popup_is_fully_visible() {
    let mut report = Vec::new();
    for scenario in scenarios() {
        for theme in THEMES {
            for lang in Lang::all() {
                for size in SCREENS {
                    let problems = audit(theme, *lang, size, &scenario);
                    if !problems.is_empty() {
                        report.push(format!(
                            "[{} | {theme} | {} | {}x{}]\n  {}",
                            scenario.name,
                            lang.as_setting(),
                            size[0],
                            size[1],
                            problems.join("\n  ")
                        ));
                    }
                }
            }
        }
    }
    assert!(report.is_empty(), "{} popup layouts have problems:\n{}", report.len(), report.join("\n"));
}
