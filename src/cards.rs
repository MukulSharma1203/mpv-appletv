use gtk::prelude::*;
use gtk::{gio, glib, Align, Orientation};
use std::path::PathBuf;
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::Duration;

use crate::library::MediaItem;
use crate::thumbnails;

struct ThumbnailJob {
    path: PathBuf,
    result: mpsc::Sender<Option<PathBuf>>,
}

static WORKER: OnceLock<mpsc::Sender<ThumbnailJob>> =
    OnceLock::new();

fn worker() -> &'static mpsc::Sender<ThumbnailJob> {
    WORKER.get_or_init(|| {
        let (sender, receiver) =
            mpsc::channel::<ThumbnailJob>();

        let receiver = std::sync::Arc::new(
            Mutex::new(receiver)
        );

        for _ in 0..2 {
            let receiver = receiver.clone();

            std::thread::spawn(move || {
                loop {
                    let job = {
                        let lock = receiver.lock().unwrap();
                        lock.recv()
                    };

                    match job {
                        Ok(job) => {
                            let result =
                                thumbnails::generate(&job.path);

                            let _ = job.result.send(result);
                        }

                        Err(_) => break,
                    }
                }
            });
        }

        sender
    })
}

fn load_artwork(
    picture: &gtk::Picture,
    placeholder: &gtk::Image,
    path: &std::path::Path,
) {
    picture.set_filename(Some(path));
    picture.set_visible(true);
    placeholder.set_visible(false);
}

pub fn media_card(item: &MediaItem) -> gtk::Button {
    let card = gtk::Button::new();
    card.add_css_class("media-card");

    let content = gtk::Box::new(
        Orientation::Vertical,
        8,
    );

    let movie = crate::library::is_movie(&item.path);

    let portrait = item.is_folder || movie;

    let (width, height) = if portrait {
        (260, 390)
    } else {
        (386, 217)
    };

    content.set_size_request(width, -1);
    content.set_hexpand(true);

    card.set_hexpand(true);
    card.set_halign(Align::Fill);

    if portrait {
        card.add_css_class("portrait-card");
    } else {
        card.add_css_class("landscape-card");
    }

    let artwork = gtk::Overlay::new();

    artwork.add_css_class("artwork");
    artwork.set_size_request(width, height);
    artwork.set_hexpand(true);
    artwork.set_vexpand(false);
    artwork.set_halign(Align::Fill);
    artwork.set_overflow(gtk::Overflow::Hidden);

    let picture = gtk::Picture::new();

    picture.set_content_fit(
        gtk::ContentFit::Cover
    );

    picture.set_can_shrink(true);
    picture.set_hexpand(false);
    picture.set_vexpand(false);
    picture.set_size_request(width, height);

    let artwork_base = gtk::Box::new(
        Orientation::Vertical,
        0,
    );

    artwork_base.set_size_request(width, height);

    artwork.set_child(Some(&artwork_base));

    picture.set_halign(Align::Fill);
    picture.set_valign(Align::Fill);
    picture.set_hexpand(true);
    picture.set_vexpand(true);
    picture.set_can_shrink(true);

    artwork.add_overlay(&picture);
    artwork.set_measure_overlay(&picture, false);

    let placeholder = gtk::Image::from_icon_name(
        if item.is_folder {
            "folder-videos-symbolic"
        } else {
            "video-x-generic-symbolic"
        }
    );

    placeholder.set_pixel_size(44);
    placeholder.set_halign(Align::Center);
    placeholder.set_valign(Align::Center);

    artwork.add_overlay(&placeholder);

    let badge = gtk::Label::new(Some(
        if item.is_folder {
            "COLLECTION"
        } else if movie {
            "MOVIE"
        } else {
            "VIDEO"
        }
    ));

    badge.add_css_class("artwork-badge");
    badge.set_halign(Align::Start);
    badge.set_valign(Align::Start);
    badge.set_margin_top(10);
    badge.set_margin_start(10);

    artwork.add_overlay(&badge);

    if item.is_folder {
        let add = gtk::Button::with_label("+");

        add.add_css_class("add-artwork");
        add.set_halign(Align::End);
        add.set_valign(Align::Start);
        add.set_margin_top(10);
        add.set_margin_end(10);
        add.set_tooltip_text(Some("Change Artwork"));
        add.set_can_target(true);

        let path = item.path.clone();
        let weak_card = card.downgrade();

        let gesture = gtk::GestureClick::new();

        gesture.set_button(1);

        gesture.set_propagation_phase(
            gtk::PropagationPhase::Capture
        );

        gesture.connect_pressed(move |gesture, _, _, _| {
            gesture.set_state(
                gtk::EventSequenceState::Claimed
            );

            let window = weak_card.upgrade()
                .and_then(|c| c.root())
                .and_then(|r| {
                    r.downcast::<gtk::Window>().ok()
                });

            artwork_dialog(
                window.as_ref(),
                path.clone(),
            );
        });

        add.add_controller(gesture);

        artwork.add_overlay(&add);
        artwork.set_measure_overlay(&add, false);
    }

    let play_icon = gtk::Image::from_icon_name(
        if item.is_folder {
            "folder-open-symbolic"
        } else {
            "media-playback-start-symbolic"
        }
    );

    play_icon.add_css_class("card-play-icon");
    play_icon.set_pixel_size(22);
    play_icon.set_halign(Align::Center);
    play_icon.set_valign(Align::Center);
    play_icon.set_opacity(0.0);

    artwork.add_overlay(&play_icon);

    let motion = gtk::EventControllerMotion::new();

    {
        let play_icon = play_icon.clone();

        motion.connect_enter(move |_, _, _| {
            play_icon.set_opacity(1.0);
        });
    }

    {
        let play_icon = play_icon.clone();

        motion.connect_leave(move |_| {
            play_icon.set_opacity(0.0);
        });
    }

    card.add_controller(motion);

    if let Some(path) = &item.artwork {
        load_artwork(
            &picture,
            &placeholder,
            path,
        );
    } else {
        let (sender, receiver) =
            mpsc::channel::<Option<PathBuf>>();

        let _ = worker().send(ThumbnailJob {
            path: item.path.clone(),
            result: sender,
        });

        let picture = picture.downgrade();
        let placeholder = placeholder.downgrade();

        glib::timeout_add_local(
            Duration::from_millis(150),
            move || {
                let Some(picture) = picture.upgrade() else {
                    return glib::ControlFlow::Break;
                };

                let Some(placeholder) =
                    placeholder.upgrade() else {
                    return glib::ControlFlow::Break;
                };

                match receiver.try_recv() {
                    Ok(Some(path)) => {
                        load_artwork(
                            &picture,
                            &placeholder,
                            &path,
                        );

                        glib::ControlFlow::Break
                    }

                    Ok(None) => glib::ControlFlow::Break,

                    Err(mpsc::TryRecvError::Empty) => {
                        glib::ControlFlow::Continue
                    }

                    Err(_) => glib::ControlFlow::Break,
                }
            }
        );
    }

    content.append(&artwork);
    if !item.is_folder {
        let progress = gtk::ProgressBar::new();

        progress.add_css_class("watch-progress");
        progress.set_show_text(false);
        progress.set_hexpand(true);
        progress.set_size_request(-1, 4);
        progress.set_visible(false);

        if let Some(entry) = crate::history::get(&item.path) {
            progress.set_fraction(entry.progress());
            progress.set_visible(entry.position > 0.0);
        }

        content.append(&progress);

        let path = item.path.clone();
        let weak_progress = progress.downgrade();

        glib::timeout_add_local(
            Duration::from_secs(2),
            move || {
                let Some(progress) = weak_progress.upgrade() else {
                    return glib::ControlFlow::Break;
                };

                if let Some(entry) = crate::history::get(&path) {
                    progress.set_fraction(entry.progress());
                    progress.set_visible(entry.position > 0.0);
                } else {
                    progress.set_visible(false);
                }

                glib::ControlFlow::Continue
            },
        );
    }

    let title = gtk::Label::new(Some(&item.title));

    title.add_css_class("card-title");
    title.set_xalign(0.0);

    title.set_ellipsize(
        gtk::pango::EllipsizeMode::End
    );

    title.set_max_width_chars(25);
    title.set_tooltip_text(Some(&item.title));

    content.append(&title);

    let subtitle = gtk::Label::new(
        Some(&item.subtitle)
    );

    subtitle.add_css_class("card-subtitle");
    subtitle.set_xalign(0.0);

    content.append(&subtitle);

    card.set_child(Some(&content));

    let gesture = gtk::GestureClick::new();
    gesture.set_button(3);

    {
        let card = card.downgrade();
        let path = item.path.clone();

        gesture.connect_pressed(move |gesture, _, x, y| {
            gesture.set_state(
                gtk::EventSequenceState::Claimed
            );

            let Some(card) = card.upgrade() else {
                return;
            };

            let popover = gtk::Popover::new();

            popover.add_css_class("artwork-menu");
            popover.set_parent(&card);
            popover.set_has_arrow(false);

            popover.set_pointing_to(Some(
                &gtk::gdk::Rectangle::new(
                    x as i32,
                    y as i32,
                    1,
                    1,
                )
            ));

            let menu = gtk::Box::new(
                Orientation::Vertical,
                4,
            );

            let change = gtk::Button::with_label(
                "Change Artwork"
            );

            change.add_css_class("secondary-button");

            let open = gtk::Button::with_label(
                "Open Location"
            );

            open.add_css_class("secondary-button");

            menu.append(&change);
            menu.append(&open);

            popover.set_child(Some(&menu));

            {
                let path = path.clone();
                let popover = popover.downgrade();
                let card = card.downgrade();

                change.connect_clicked(move |_| {
                    if let Some(popover) = popover.upgrade() {
                        popover.popdown();
                    }

                    let Some(card) = card.upgrade() else {
                        return;
                    };

                    let window = card.root()
                        .and_then(|root| {
                            root.downcast::<gtk::Window>().ok()
                        });

                    let dialog = gtk::FileDialog::builder()
                        .title("Choose Artwork")
                        .modal(true)
                        .build();

                    let filter = gtk::FileFilter::new();

                    filter.set_name(Some("Images"));
                    filter.add_mime_type("image/*");

                    let filters =
                        gio::ListStore::new::<gtk::FileFilter>();

                    filters.append(&filter);

                    dialog.set_filters(Some(&filters));

                    let path = path.clone();

                    dialog.open(
                        window.as_ref(),
                        None::<&gio::Cancellable>,
                        move |result| {
                            if let Ok(file) = result {
                                if let Some(image) = file.path() {
                                    std::thread::spawn(move || {
                                        match thumbnails::save_custom_artwork(
                                            &path,
                                            &image,
                                        ) {
                                            Ok(_) => {
                                                println!(
                                                    "Artwork saved. Refresh library."
                                                );
                                            }

                                            Err(error) => {
                                                eprintln!(
                                                    "Artwork error: {error}"
                                                );
                                            }
                                        }
                                    });
                                }
                            }
                        },
                    );
                });
            }

            {
                let path = path.clone();
                let popover = popover.downgrade();

                open.connect_clicked(move |_| {
                    if let Some(popover) = popover.upgrade() {
                        popover.popdown();
                    }

                    let location = if path.is_dir() {
                        path.clone()
                    } else {
                        path.parent()
                            .unwrap_or(&path)
                            .to_path_buf()
                    };

                    let _ = std::process::Command::new(
                        "xdg-open"
                    )
                    .arg(location)
                    .spawn();
                });
            }

            popover.connect_closed(|popover| {
                popover.unparent();
            });

            popover.popup();
        });
    }

    card.add_controller(gesture);

    let weak_card = card.downgrade();
    let weak_content = content.downgrade();
    let weak_artwork = artwork.downgrade();
    let weak_base = artwork_base.downgrade();
    let weak_picture = picture.downgrade();

    let previous_width = std::cell::Cell::new(0);

    card.add_tick_callback(move |_, _| {
        let Some(card) = weak_card.upgrade() else {
            return glib::ControlFlow::Break;
        };

        let Some(content) = weak_content.upgrade() else {
            return glib::ControlFlow::Break;
        };

        let Some(artwork) = weak_artwork.upgrade() else {
            return glib::ControlFlow::Break;
        };

        let Some(base) = weak_base.upgrade() else {
            return glib::ControlFlow::Break;
        };

        let Some(picture) = weak_picture.upgrade() else {
            return glib::ControlFlow::Break;
        };

        let width = card.width() - 12;

        if width < 100 || width == previous_width.get() {
            return glib::ControlFlow::Continue;
        }

        previous_width.set(width);

        let height = if portrait {
            width * 3 / 2
        } else {
            width * 9 / 16
        };

        content.set_size_request(100, -1);
        artwork.set_size_request(100, height);
        base.set_size_request(100, height);
        picture.set_size_request(-1, -1);

        glib::ControlFlow::Continue
    });

    card
}

fn artwork_dialog(
    parent: Option<&gtk::Window>,
    path: PathBuf,
) {
    let dialog = gtk::Window::builder()
        .title("Change Artwork")
        .default_width(420)
        .modal(true)
        .resizable(false)
        .build();

    dialog.set_transient_for(parent);

    let content = gtk::Box::new(
        Orientation::Vertical,
        16,
    );

    content.set_margin_top(28);
    content.set_margin_bottom(28);
    content.set_margin_start(28);
    content.set_margin_end(28);

    let title = gtk::Label::new(
        Some("Customize Artwork")
    );

    title.add_css_class("section-title");
    title.set_xalign(0.0);

    content.append(&title);

    let local = gtk::Button::with_label(
        "Choose Image from Device"
    );

    local.add_css_class("primary-button");

    content.append(&local);

    let separator = gtk::Label::new(
        Some("or paste an image link")
    );

    separator.add_css_class("muted");

    content.append(&separator);

    let entry = gtk::Entry::new();

    entry.set_placeholder_text(
        Some("https://example.com/poster.jpg")
    );

    entry.add_css_class("search");

    content.append(&entry);

    let download = gtk::Button::with_label(
        "Download Artwork"
    );

    download.add_css_class("secondary-button");

    content.append(&download);

    let status = gtk::Label::new(None);
    status.add_css_class("muted");
    status.set_wrap(true);

    content.append(&status);

    {
        let path = path.clone();
        let dialog = dialog.downgrade();
        let status = status.clone();

        local.connect_clicked(move |_| {
            let chooser = gtk::FileDialog::builder()
                .title("Choose Poster")
                .modal(true)
                .build();

            let filter = gtk::FileFilter::new();

            filter.add_mime_type("image/*");

            let filters =
                gio::ListStore::new::<gtk::FileFilter>();

            filters.append(&filter);

            chooser.set_filters(Some(&filters));

            let path = path.clone();
            let status = status.clone();

            chooser.open(
                dialog.upgrade().as_ref(),
                None::<&gio::Cancellable>,
                move |result| {
                    if let Ok(file) = result {
                        if let Some(image) = file.path() {
                            match thumbnails::save_custom_artwork(
                                &path, &image
                            ) {
                                Ok(_) => status.set_text(
                                    "Saved. Refresh your library."
                                ),
                                Err(e) => status.set_text(&e),
                            }
                        }
                    }
                },
            );
        });
    }

    {
        let path = path.clone();
        let status = status.clone();

        download.connect_clicked(move |button| {
            let url = entry.text().to_string();

            if url.trim().is_empty() {
                status.set_text("Enter an image URL.");
                return;
            }

            button.set_sensitive(false);
            status.set_text("Downloading artwork...");

            let (sender, receiver) =
                mpsc::channel::<Result<PathBuf, String>>();

            let path = path.clone();

            std::thread::spawn(move || {
                let result =
                    thumbnails::save_url_artwork(
                        &path, url.trim()
                    );

                let _ = sender.send(result);
            });

            let status = status.clone();
            let button = button.clone();

            glib::timeout_add_local(
                Duration::from_millis(100),
                move || {
                    match receiver.try_recv() {
                        Ok(result) => {
                            match result {
                                Ok(_) => status.set_text(
                                    "Saved. Refresh your library."
                                ),
                                Err(e) => status.set_text(&e),
                            }

                            button.set_sensitive(true);

                            glib::ControlFlow::Break
                        }

                        Err(mpsc::TryRecvError::Empty) => {
                            glib::ControlFlow::Continue
                        }

                        Err(_) => {
                            button.set_sensitive(true);
                            status.set_text("Download failed.");

                            glib::ControlFlow::Break
                        }
                    }
                },
            );
        });
    }

    dialog.set_child(Some(&content));
    dialog.set_application(
        parent.and_then(|p| p.application()).as_ref()
    );

    dialog.present();
}