use std::fs;
use std::path::{Path, PathBuf};

use crate::thumbnails;

#[derive(Clone, Debug)]
pub struct MediaItem {
    pub path: PathBuf,
    pub title: String,
    pub subtitle: String,
    pub is_folder: bool,
    pub artwork: Option<PathBuf>,
}

pub fn is_video(path: &Path) -> bool {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    matches!(
        extension.as_str(),
        "mkv" | "mp4" | "avi" | "mov" |
        "webm" | "m4v" | "ts" | "wmv" |
        "flv" | "mpg" | "mpeg"
    )
}

pub fn clean_title(name: &str) -> String {
    let mut title = name.to_string();

    if is_video(Path::new(name)) {
        title = Path::new(name)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
    }

    let lowercase = title.to_ascii_lowercase();
    let mut end = title.len();

    for marker in [
        "1080p", "2160p", "720p", "480p",
        "web-dl", "webrip", "bluray",
        "h264", "h265", "x264", "x265",
    ] {
        if let Some(index) = lowercase.find(marker) {
            end = end.min(index);
        }
    }

    title.truncate(end);

    title
        .replace('.', " ")
        .replace('_', " ")
        .trim_matches(|c: char| {
            c.is_whitespace() || c == '-'
        })
        .to_string()
}

pub fn find_artwork(path: &Path) -> Option<PathBuf> {
    let custom = thumbnails::custom_artwork(path);

    if custom.is_file() {
        return Some(custom);
    }

    if path.is_dir() {
        for name in [
            "poster.jpg",
            "poster.jpeg",
            "poster.png",
            "poster.webp",
            "cover.jpg",
            "cover.png",
            "folder.jpg",
            "folder.png",
            "thumbnail.jpg",
            "thumbnail.png",
            "fanart.jpg",
        ] {
            let image = path.join(name);

            if image.is_file() {
                return Some(image);
            }
        }
    } else {
        for extension in ["jpg", "jpeg", "png", "webp"] {
            let image = path.with_extension(extension);

            if image.is_file() {
                return Some(image);
            }
        }
    }

    None
}

fn count_media(path: &Path) -> usize {
    let mut count = 0;

    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let p = entry.path();

            if entry.file_type()
                .map(|t| t.is_symlink())
                .unwrap_or(true)
            {
                continue;
            }

            if p.is_dir() {
                count += count_media(&p);
            } else if is_video(&p) {
                count += 1;
            }
        }
    }

    count
}

pub fn scan_folder(path: &Path) -> Vec<MediaItem> {
    let mut items = Vec::new();

    let entries = match fs::read_dir(path) {
        Ok(entries) => entries,
        Err(_) => return items,
    };

    for entry in entries.flatten() {
        let p = entry.path();

        let name = entry
            .file_name()
            .to_string_lossy()
            .to_string();

        if name.starts_with('.') {
            continue;
        }

        if entry.file_type()
            .map(|t| t.is_symlink())
            .unwrap_or(true)
        {
            continue;
        }

        if p.is_dir() {
            let count = count_media(&p);

            if count == 0 {
                continue;
            }

            items.push(MediaItem {
                title: clean_title(&name),
                subtitle: format!(
                    "{} {}",
                    count,
                    if count == 1 {
                        "video"
                    } else {
                        "videos"
                    }
                ),
                artwork: find_artwork(&p),
                path: p,
                is_folder: true,
            });
        } else if is_video(&p) {
            items.push(MediaItem {
                title: clean_title(&name),
                subtitle: "Movie / Episode".to_string(),
                artwork: find_artwork(&p),
                path: p,
                is_folder: false,
            });
        }
    }

    items.sort_by(|a, b| {
        b.is_folder
            .cmp(&a.is_folder)
            .then_with(|| {
                a.title.to_lowercase()
                    .cmp(&b.title.to_lowercase())
            })
    });

    items
}
pub fn is_movie(path: &Path) -> bool {
    if !path.is_file() || !is_video(path) {
        return false;
    }

    let name = path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();

    let bytes = name.as_bytes();

    for i in 0..bytes.len() {
        if bytes[i] == b's' {
            let mut j = i + 1;

            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }

            if j > i + 1
                && j + 1 < bytes.len()
                && bytes[j] == b'e'
                && bytes[j + 1].is_ascii_digit()
            {
                return false;
            }
        }
    }

    if name.contains("episode")
        || name.contains(" ep ")
        || name.contains(".ep.")
        || name.contains("_ep")
    {
        return false;
    }

    let Some(parent) = path.parent() else {
        return true;
    };

    let count = fs::read_dir(parent)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| {
            entry.path().is_file()
                && is_video(&entry.path())
        })
        .count();

    if count <= 1 {
        return true;
    }

    name.split(|c: char| !c.is_alphanumeric())
        .any(|word| {
            word.len() == 4
                && word.parse::<u32>()
                    .map(|year| (1900..=2035).contains(&year))
                    .unwrap_or(false)
        })
}