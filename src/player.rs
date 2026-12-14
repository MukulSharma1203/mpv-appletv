use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

use crate::history;

static SESSION: AtomicU64 = AtomicU64::new(0);

fn natural_key(name: &str) -> String {
    let mut result = String::new();
    let mut digits = String::new();

    for c in name.to_lowercase().chars() {
        if c.is_ascii_digit() {
            digits.push(c);
        } else {
            if !digits.is_empty() {
                result.push_str(&format!("{:0>20}", digits));
                digits.clear();
            }

            result.push(c);
        }
    }

    if !digits.is_empty() {
        result.push_str(&format!("{:0>20}", digits));
    }

    result
}

fn playlist(path: &Path) -> Vec<PathBuf> {
    if crate::library::is_movie(path) {
        return vec![path.to_path_buf()];
    }
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_default()
            .join(path)
    };

    let mut videos: Vec<PathBuf> = path.parent()
        .and_then(|p| std::fs::read_dir(p).ok())
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.is_file() && matches!(
                p.extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_lowercase()
                    .as_str(),
                "mkv" | "mp4" | "avi" | "webm" |
                "mov" | "m4v" | "ts" | "wmv" | "flv"
            )
        })
        .collect();

    videos.sort_by_cached_key(|p| {
        natural_key(
            &p.file_name()
                .unwrap_or_default()
                .to_string_lossy()
        )
    });

    if let Some(index) = videos.iter().position(|p| p == &path) {
        videos.split_off(index)
    } else {
        vec![path]
    }
}

pub fn play(path: &Path) {
    let videos = playlist(path);

    thread::spawn(move || {
        let id = SESSION.fetch_add(1, Ordering::Relaxed);

        let socket = std::env::temp_dir().join(format!(
            "mpv-appletv-{}-{}.sock",
            std::process::id(),
            id
        ));

        let resumes: Vec<f64> = videos.iter()
            .map(|p| history::resume_position(p))
            .collect();

        let mut child = match Command::new("mpv")
            .arg(format!(
                "--config-dir={}",
                std::env::var_os("MPV_APPLETV_CONFIG_DIR")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| {
                        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                            .join("mpv")
                    })
                    .display()
            ))
            .arg("--fullscreen")
            .arg("--no-resume-playback")
            .arg("--keep-open=always")
            .arg(format!(
                "--input-ipc-server={}",
                socket.display()
            ))
            .env(
                "APPLETV_RESUMES",
                serde_json::to_string(&resumes)
                    .unwrap_or_else(|_| "[]".into())
            )
            .arg("--")
            .args(&videos)
            .spawn()
        {
            Ok(child) => child,

            Err(error) => {
                eprintln!("MPV launch failed: {error}");
                return;
            }
        };

        let mut connection = None;

        for _ in 0..100 {
            if let Ok(stream) = UnixStream::connect(&socket) {
                connection = Some(stream);
                break;
            }

            if matches!(child.try_wait(), Ok(Some(_))) {
                break;
            }

            thread::sleep(Duration::from_millis(100));
        }

        if let Some(stream) = connection {
            let mut reader = BufReader::new(stream);
            let mut line = String::new();

            loop {
                line.clear();

                match reader.read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }

                let Ok(event) =
                    serde_json::from_str::<Value>(&line)
                else {
                    continue;
                };

                if event["event"].as_str() != Some("client-message") {
                    continue;
                }

                let Some(args) = event["args"].as_array() else {
                    continue;
                };

                if args.len() != 4
                    || args[0].as_str() != Some("appletv-history")
                {
                    continue;
                }

                let Some(index) = args[1]
                    .as_str()
                    .and_then(|s| s.parse::<usize>().ok())
                else {
                    continue;
                };

                let Some(position) = args[2]
                    .as_str()
                    .and_then(|s| s.parse::<f64>().ok())
                else {
                    continue;
                };

                let Some(duration) = args[3]
                    .as_str()
                    .and_then(|s| s.parse::<f64>().ok())
                else {
                    continue;
                };

                if let Some(path) = videos.get(index) {
                    let _ = history::save(
                        path,
                        position,
                        duration,
                    );
                }
            }
        } else {
            eprintln!("MPV history connection failed");
        }

        let _ = child.wait();
        let _ = std::fs::remove_file(&socket);
    });
}