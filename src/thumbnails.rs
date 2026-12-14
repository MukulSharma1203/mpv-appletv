use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::library::{is_video, is_movie};

fn cache_dir() -> PathBuf {
    let path = dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("mpv-appletv")
        .join("thumbnails");

    let _ = fs::create_dir_all(&path);

    path
}

fn path_hash(path: &Path) -> String {
    let mut hasher = DefaultHasher::new();
    path.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

pub fn custom_artwork(path: &Path) -> PathBuf {
    cache_dir().join(format!(
        "{}-custom.jpg",
        path_hash(path)
    ))
}

pub fn save_custom_artwork(
    media: &Path,
    image: &Path,
) -> Result<PathBuf, String> {
    let destination = custom_artwork(media);
    let temporary = destination.with_extension("tmp.jpg");

    let result = Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(image)
        .args([
            "-frames:v", "1",
            "-vf", "scale='min(1600,iw)':-2:flags=lanczos",
            "-q:v", "1",
        ])
        .arg(&temporary)
        .output()
        .map_err(|e| e.to_string())?;

    if !result.status.success() {
        let _ = fs::remove_file(&temporary);

        return Err(
            String::from_utf8_lossy(&result.stderr)
                .to_string()
        );
    }

    fs::rename(&temporary, &destination)
        .map_err(|e| e.to_string())?;

    Ok(destination)
}

pub fn first_video(path: &Path) -> Option<PathBuf> {
    if path.is_file() && is_video(path) {
        return Some(path.to_path_buf());
    }

    let mut entries: Vec<_> = fs::read_dir(path)
        .ok()?
        .flatten()
        .filter(|entry| {
            entry.file_type()
                .map(|t| !t.is_symlink())
                .unwrap_or(false)
        })
        .map(|entry| entry.path())
        .collect();

    entries.sort();

    for entry in &entries {
        if entry.is_file() && is_video(entry) {
            return Some(entry.clone());
        }
    }

    for entry in entries {
        if entry.is_dir() {
            if let Some(video) = first_video(&entry) {
                return Some(video);
            }
        }
    }

    None
}

fn duration(path: &Path) -> f64 {
    Command::new("ffprobe")
        .args([
            "-v", "error",
            "-show_entries", "format=duration",
            "-of", "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(path)
        .output()
        .ok()
        .and_then(|output| {
            String::from_utf8_lossy(&output.stdout)
                .trim()
                .parse::<f64>()
                .ok()
        })
        .filter(|value| value.is_finite() && *value > 0.0)
        .unwrap_or(0.0)
}

pub fn generate(path: &Path) -> Option<PathBuf> {
    let custom = custom_artwork(path);

    if custom.is_file() {
        return Some(custom);
    }

    if path.is_dir() {
        return crate::posters::fetch(path);
    }

    if is_movie(path) {
        if let Some(poster) = crate::posters::fetch_movie(path) {
            return Some(poster);
        }
    }

    let video = first_video(path)?;

    let mut hasher = DefaultHasher::new();

    path.hash(&mut hasher);
    video.hash(&mut hasher);

    if let Ok(metadata) = fs::metadata(&video) {
        metadata.len().hash(&mut hasher);

        if let Ok(modified) = metadata.modified() {
            modified.hash(&mut hasher);
        }
    }

    let destination = cache_dir().join(
        format!("{:016x}-hd.jpg", hasher.finish())
    );

    if destination.is_file() {
        return Some(destination);
    }

    let length = duration(&video);
    let timestamp = length * 0.25;

    let temporary = destination.with_extension("tmp.jpg");

    let result = Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel", "error",
            "-nostdin",
            "-y",
            "-threads", "1",
            "-ss",
        ])
        .arg(format!("{timestamp:.2}"))
        .arg("-i")
        .arg(&video)
        .args([
            "-map", "0:v:0",
            "-frames:v", "1",
            "-an",
            "-sn",
            "-vf",
            "scale=1280:720:force_original_aspect_ratio=increase:flags=lanczos,crop=1280:720",
            "-q:v", "2",
            "-threads", "1",
        ])
        .arg(&temporary)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .ok()?;

    if result.success() && temporary.is_file() {
        fs::rename(&temporary, &destination).ok()?;
        Some(destination)
    } else {
        let _ = fs::remove_file(&temporary);
        None
    }
}

pub fn save_url_artwork(
    media: &Path,
    url: &str,
) -> Result<PathBuf, String> {
    if !url.starts_with("https://")
        && !url.starts_with("http://")
    {
        return Err("Invalid image URL".to_string());
    }

    let temporary = cache_dir().join(format!(
        "{}-download.img",
        path_hash(media)
    ));

    let result = Command::new("curl")
        .args([
            "-fsSL",
            "--max-time", "30",
            "--max-filesize", "20971520",
            "--proto", "=http,https",
            "--proto-redir", "=http,https",
            "-o",
        ])
        .arg(&temporary)
        .arg(url)
        .output()
        .map_err(|e| e.to_string())?;

    if !result.status.success() {
        let _ = fs::remove_file(&temporary);
        return Err("Image download failed".to_string());
    }

    let result = save_custom_artwork(media, &temporary);

    let _ = fs::remove_file(&temporary);

    result
}