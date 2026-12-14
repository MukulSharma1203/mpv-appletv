mod config;
mod library;
mod thumbnails;
mod cards;
mod posters;
mod history;
mod player;

use adw::prelude::*;
use gtk::gio;
use gtk::glib;
use gtk::gdk;
use gtk::{
    Align, Orientation, SelectionMode,
};

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use library::MediaItem;

struct State {
    base: Option<PathBuf>,
    current: Option<PathBuf>,
    items: Vec<MediaItem>,
}

type SharedState = Rc<RefCell<State>>;

fn label(text: &str, class: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class(class);
    label.set_xalign(0.0);
    label
}

fn button(text: &str, class: &str) -> gtk::Button {
    let button = gtk::Button::with_label(text);
    button.add_css_class(class);
    button
}

fn clear_box(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

fn clear_grid(grid: &gtk::FlowBox) {
    while let Some(child) = grid.first_child() {
        grid.remove(&child);
    }
}

fn play_video(path: &Path) {
    player::play(path);
}

fn media_card(item: &MediaItem) -> gtk::Button {
    let card = gtk::Button::new();
    card.add_css_class("media-card");

    let content = gtk::Box::new(
        Orientation::Vertical,
        8,
    );

    content.set_size_request(240, -1);

    let artwork = gtk::Box::new(
        Orientation::Vertical,
        0,
    );

    artwork.add_css_class("artwork");
    artwork.set_size_request(240, 145);
    artwork.set_overflow(gtk::Overflow::Hidden);

    if let Some(path) = &item.artwork {
        let picture = gtk::Picture::for_filename(path);

        picture.set_content_fit(
            gtk::ContentFit::Cover,
        );

        picture.set_hexpand(true);
        picture.set_vexpand(true);

        artwork.append(&picture);
    } else {
        let icon = gtk::Image::from_icon_name(
            if item.is_folder {
                "folder-videos-symbolic"
            } else {
                "video-x-generic-symbolic"
            },
        );

        icon.set_pixel_size(52);
        icon.set_halign(Align::Center);
        icon.set_valign(Align::Center);
        icon.set_vexpand(true);
        icon.set_hexpand(true);

        artwork.append(&icon);
    }

    content.append(&artwork);

    let title = label(&item.title, "card-title");

    title.set_ellipsize(
        gtk::pango::EllipsizeMode::End,
    );

    title.set_max_width_chars(25);
    title.set_tooltip_text(Some(&item.title));

    content.append(&title);

    let subtitle = label(
        &item.subtitle,
        "card-subtitle",
    );

    content.append(&subtitle);

    card.set_child(Some(&content));

    card
}

fn populate_grid(
    grid: &gtk::FlowBox,
    state: &SharedState,
    title: &gtk::Label,
    location: &gtk::Label,
    query: &str,
) {
    clear_grid(grid);

    let items = state.borrow().items.clone();

    let query = query.to_lowercase();

    for item in items {
        if !item.title.to_lowercase().contains(&query) {
            continue;
        }

        let card = cards::media_card(&item);

        let state = state.clone();
        let grid_clone = grid.clone();
        let title = title.clone();
        let location = location.clone();

        card.connect_clicked(move |_| {
            if item.is_folder {
                open_folder(
                    &item.path,
                    &state,
                    &grid_clone,
                    &title,
                    &location,
                );
            } else {
                play_video(&item.path);
            }
        });

        grid.insert(&card, -1);
    }
}

fn open_folder(
    path: &Path,
    state: &SharedState,
    grid: &gtk::FlowBox,
    title: &gtk::Label,
    location: &gtk::Label,
) {
    let items = library::scan_folder(path);
    let folders_only = !items.is_empty()
        && items.iter().all(|item| {
            item.is_folder || library::is_movie(&item.path)
        });

    grid.set_halign(Align::Fill);
    grid.set_hexpand(true);
    grid.set_homogeneous(true);
    grid.set_column_spacing(8);
    if folders_only {
        grid.set_row_spacing(16);
    } else {
        grid.set_row_spacing(12);
    }

    let is_home = {
        let mut s = state.borrow_mut();

        s.current = Some(path.to_path_buf());
        s.items = items;

        s.base.as_deref() == Some(path)
    };

    if is_home {
        title.set_text("Your Library");
    } else {
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Library");

        title.set_text(
            &library::clean_title(name),
        );
    }

    location.set_text(
        &path.to_string_lossy(),
    );

    populate_grid(
        grid,
        state,
        title,
        location,
        "",
    );
}

fn choose_folder(
    window: &adw::ApplicationWindow,
    state: &SharedState,
    grid: &gtk::FlowBox,
    title: &gtk::Label,
    location: &gtk::Label,
    hero: &gtk::Box,
) {
    let dialog = gtk::FileDialog::builder()
        .title("Choose your media library")
        .modal(true)
        .build();

    let state = state.clone();
    let grid = grid.clone();
    let title = title.clone();
    let location = location.clone();
    let hero = hero.clone();

    dialog.select_folder(
        Some(window),
        None::<&gio::Cancellable>,
        move |result| {
            if let Ok(folder) = result {
                if let Some(path) = folder.path() {
                    state.borrow_mut().base =
                        Some(path.clone());

                    config::save(&config::Config {
                        library_path: Some(
                            path.clone(),
                        ),
                    });

                    hero.set_visible(false);

                    open_folder(
                        &path,
                        &state,
                        &grid,
                        &title,
                        &location,
                    );
                }
            }
        },
    );
}

fn build_ui(app: &adw::Application) {
    let provider = gtk::CssProvider::new();

    provider.load_from_data(
        include_str!("../assets/style.css"),
    );

    if let Some(display) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    let saved = config::load();

    let base = saved.library_path
        .filter(|p| p.is_dir());

    let state = Rc::new(RefCell::new(State {
        base: base.clone(),
        current: base.clone(),
        items: Vec::new(),
    }));

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("MPV Library")
        .default_width(1320)
        .default_height(850)
        .build();

    let root = gtk::Box::new(
        Orientation::Vertical,
        0,
    );

    window.set_decorated(false);

    let layout = gtk::Box::new(
        Orientation::Horizontal,
        0,
    );

    layout.set_vexpand(true);

    let sidebar = gtk::Box::new(
        Orientation::Vertical,
        12,
    );

    sidebar.add_css_class("navigation");
    sidebar.set_size_request(215, -1);
    let traffic_lights = gtk::Box::new(
    Orientation::Horizontal,
    9,
);

traffic_lights.add_css_class("traffic-lights");

let close = gtk::Button::new();
close.add_css_class("traffic-close");
close.set_tooltip_text(Some("Close"));

let minimize = gtk::Button::new();
minimize.add_css_class("traffic-minimize");
minimize.set_tooltip_text(Some("Minimize"));

let maximize = gtk::Button::new();
maximize.add_css_class("traffic-maximize");
maximize.set_tooltip_text(Some("Maximize"));

{
    let window = window.clone();

    close.connect_clicked(move |_| {
        window.close();
    });
}

{
    let window = window.clone();

    minimize.connect_clicked(move |_| {
        window.minimize();
    });
}

{
    let window = window.clone();

    maximize.connect_clicked(move |_| {
        if window.is_maximized() {
            window.unmaximize();
        } else {
            window.maximize();
        }
    });
}

traffic_lights.append(&close);
traffic_lights.append(&minimize);
traffic_lights.append(&maximize);

sidebar.append(&traffic_lights);

let drag_area = gtk::WindowHandle::new();
drag_area.set_size_request(-1, 20);

sidebar.append(&drag_area);

    let brand = label("mpv.", "brand");

    sidebar.append(&brand);

    let brand_subtitle = label(
        "MEDIA LIBRARY",
        "brand-subtitle",
    );

    brand_subtitle.set_margin_bottom(30);

    sidebar.append(&brand_subtitle);

    let home_button = button(
        "Library",
        "nav-button",
    );

    home_button.add_css_class("nav-active");

    sidebar.append(&home_button);

    let folder_button = button(
        "Change Library",
        "nav-button",
    );

    sidebar.append(&folder_button);

    let spacer = gtk::Box::new(
        Orientation::Vertical,
        0,
    );

    spacer.set_vexpand(true);

    sidebar.append(&spacer);

    sidebar.append(&label(
        "Powered by MPV",
        "muted",
    ));

    layout.append(&sidebar);

    let scrolled = gtk::ScrolledWindow::builder()
        .hexpand(true)
        .vexpand(true)
        .hscrollbar_policy(
            gtk::PolicyType::Never,
        )
        .build();

    let main = gtk::Box::new(
        Orientation::Vertical,
        24,
    );

    main.add_css_class("main-content");

    let top = gtk::Box::new(
        Orientation::Horizontal,
        12,
    );

    let headings = gtk::Box::new(
        Orientation::Vertical,
        5,
    );

    headings.set_hexpand(true);

    let page_title = label(
        "Your Library",
        "page-title",
    );
    page_title.set_ellipsize(
        gtk::pango::EllipsizeMode::End,
    );

    page_title.set_max_width_chars(40);

    let location = label(
        "Your movies. Your collection.",
        "muted",
    );

    location.set_ellipsize(
        gtk::pango::EllipsizeMode::Middle,
    );

    headings.append(&page_title);
    headings.append(&location);

    top.append(&headings);

    let search = gtk::SearchEntry::new();

    search.add_css_class("search");
    search.set_placeholder_text(
        Some("Search library"),
    );

    search.set_size_request(230, -1);
    search.set_valign(Align::Center);

    top.append(&search);

    main.append(&top);

    let hero = gtk::Box::new(
        Orientation::Vertical,
        16,
    );

    hero.add_css_class("hero");
    hero.set_size_request(-1, 270);

    hero.append(&label(
        "YOUR PERSONAL CINEMA",
        "hero-caption",
    ));

    let hero_title = label(
        "Everything you love.\nOne beautiful place.",
        "hero-title",
    );

    hero_title.set_wrap(true);

    hero.append(&hero_title);

    let description = label(
        "Choose a folder containing your movies and TV shows.",
        "hero-description",
    );

    description.set_wrap(true);

    hero.append(&description);

    let select_button = button(
        "Choose Library Folder",
        "primary-button",
    );

    select_button.set_halign(Align::Start);

    hero.append(&select_button);

    main.append(&hero);

    let section = gtk::Box::new(
        Orientation::Horizontal,
        12,
    );

    let section_title = label(
        "Browse",
        "section-title",
    );

    section_title.set_hexpand(true);

    section.append(&section_title);

    let back_button = button(
        "← Back",
        "secondary-button",
    );

    section.append(&back_button);

    let refresh_button = button(
        "Refresh",
        "secondary-button",
    );

    section.append(&refresh_button);

    main.append(&section);

    let grid = gtk::FlowBox::builder()
        .selection_mode(SelectionMode::None)
        .homogeneous(false)
        .column_spacing(18)
        .row_spacing(20)
        .min_children_per_line(1)
        .max_children_per_line(8)
        .valign(Align::Start)
        .build();

    grid.set_halign(Align::Fill);
    grid.set_valign(Align::Start);
    grid.set_hexpand(true);
    grid.set_vexpand(false);

    main.append(&grid);
    let weak_grid = grid.downgrade();
    let weak_main = main.downgrade();
    let responsive_state = state.clone();

    let previous_columns = std::cell::Cell::new(0);

    main.add_tick_callback(move |_, _| {
        let Some(grid) = weak_grid.upgrade() else {
            return glib::ControlFlow::Break;
        };

        let Some(main) = weak_main.upgrade() else {
            return glib::ControlFlow::Break;
        };

        let width = main.width() - 88;

        if width <= 0 {
            return glib::ControlFlow::Continue;
        }

        let portrait = {
            let state = responsive_state.borrow();

            state.items.iter().all(|item| {
                item.is_folder ||
                library::is_movie(&item.path)
            })
        };

        let target = if portrait {
            272
        } else {
            340
        };

        let columns = ((width + 8) / (target + 8))
            .clamp(1, 8) as u32;

        if columns != previous_columns.get() {
            grid.set_min_children_per_line(1);
            grid.set_max_children_per_line(columns);
            previous_columns.set(columns);
        }

        glib::ControlFlow::Continue
    });

    scrolled.set_child(Some(&main));

    layout.append(&scrolled);

    root.append(&layout);

    window.set_content(Some(&root));

    for trigger in [
        select_button.clone(),
        folder_button.clone(),
    ] {
        let window = window.clone();
        let state = state.clone();
        let grid = grid.clone();
        let title = page_title.clone();
        let location = location.clone();
        let hero = hero.clone();

        trigger.connect_clicked(move |_| {
            choose_folder(
                &window,
                &state,
                &grid,
                &title,
                &location,
                &hero,
            );
        });
    }

    {
        let state = state.clone();
        let grid = grid.clone();
        let title = page_title.clone();
        let location = location.clone();

        home_button.connect_clicked(move |_| {
            let base = state.borrow().base.clone();

            if let Some(path) = base {
                open_folder(
                    &path,
                    &state,
                    &grid,
                    &title,
                    &location,
                );
            }
        });
    }

    {
        let state = state.clone();
        let grid = grid.clone();
        let title = page_title.clone();
        let location = location.clone();

        back_button.connect_clicked(move |_| {
            let parent = {
                let s = state.borrow();

                match (&s.current, &s.base) {
                    (Some(current), Some(base))
                        if current != base =>
                    {
                        current.parent()
                            .filter(|p| p.starts_with(base))
                            .map(Path::to_path_buf)
                    }

                    _ => None,
                }
            };

            if let Some(path) = parent {
                open_folder(
                    &path,
                    &state,
                    &grid,
                    &title,
                    &location,
                );
            }
        });
    }

    {
        let state = state.clone();
        let grid = grid.clone();
        let title = page_title.clone();
        let location = location.clone();

        refresh_button.connect_clicked(move |_| {
            let current =
                state.borrow().current.clone();

            if let Some(path) = current {
                open_folder(
                    &path,
                    &state,
                    &grid,
                    &title,
                    &location,
                );
            }
        });
    }

    {
        let state = state.clone();
        let grid = grid.clone();
        let title = page_title.clone();
        let location = location.clone();

        search.connect_search_changed(move |entry| {
            populate_grid(
                &grid,
                &state,
                &title,
                &location,
                &entry.text(),
            );
        });
    }

    if let Some(path) = base {
        hero.set_visible(false);

        open_folder(
            &path,
            &state,
            &grid,
            &page_title,
            &location,
        );
    }

    window.present();
}

fn main() -> glib::ExitCode {
    if let Err(error) = history::initialize() {
        eprintln!("History database error: {error}");
    }
    let app = adw::Application::builder()
        .application_id("io.github.mpv.appletv")
        .build();

    app.connect_startup(|_| {
        adw::StyleManager::default()
            .set_color_scheme(adw::ColorScheme::ForceDark);
    });

    app.connect_activate(build_ui);

    app.run()
}