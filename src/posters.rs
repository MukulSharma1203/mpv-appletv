use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::Duration;

use serde_json::Value;

use crate::thumbnails;

static SEARCH_LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone)]
struct Candidate {
    title: String,
    url: String,
    score: f64,
}

fn keywords(name: &str) -> Vec<String> {
    let cleaned: String = name
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c
            } else {
                ' '
            }
        })
        .collect();

    let mut result = Vec::new();

    for word in cleaned.split_whitespace() {
        if matches!(
            word,
            "season" | "complete" | "1080p" |
            "2160p" | "720p" | "480p" |
            "bluray" | "webrip" | "web" |
            "dl" | "h264" | "h265" |
            "x264" | "x265" | "hevc" |
            "aac" | "dual" | "audio" |
            "dub" | "sub" | "nf" |
            "10bit" | "8bit" | "remux"
        ) {
            break;
        }

        let bytes = word.as_bytes();

        if bytes.len() >= 3
            && bytes[0] == b's'
            && bytes[1].is_ascii_digit()
            && bytes[2].is_ascii_digit()
        {
            break;
        }

        result.push(word.to_string());
    }

    result
}

fn similarity(
    query: &[String],
    title: &str,
) -> f64 {
    let words = keywords(title);

    if query.is_empty() || words.is_empty() {
        return 0.0;
    }

    if query.join("") == words.join("") {
        return 100.0;
    }

    let a: HashSet<_> = query.iter().collect();
    let b: HashSet<_> = words.iter().collect();

    let matched = a.intersection(&b).count();

    if matched == 0 {
        return 0.0;
    }

    let coverage =
        matched as f64 / a.len() as f64;

    let precision =
        matched as f64 / b.len() as f64;

    let mut score =
        coverage * 70.0 + precision * 30.0;

    if matched == 1 && a.len() > 1 {
        score *= 0.5;
    }

    if words.starts_with(query) {
        score += 5.0;
    }

    score.min(99.0)
}

fn request(
    endpoint: &str,
    query: &str,
) -> Option<Value> {
    let output = Command::new("curl")
        .args([
            "-fsSL",
            "--connect-timeout", "5",
            "--max-time", "12",
            "--user-agent", "MPV-AppleTV/0.1",
            "--get",
            "--data-urlencode",
        ])
        .arg(format!("q={query}"))
        .arg(endpoint)
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    serde_json::from_slice(&output.stdout).ok()
}

fn search_tvmaze(
    query: &str,
    original: &[String],
    candidates: &mut Vec<Candidate>,
) {
    let Some(results) = request(
        "https://api.tvmaze.com/search/shows",
        query,
    ) else {
        return;
    };

    let Some(results) = results.as_array() else {
        return;
    };

    for result in results {
        let show = &result["show"];

        let Some(title) = show["name"].as_str() else {
            continue;
        };

        let Some(url) = show["image"]["original"]
            .as_str()
            .or_else(|| {
                show["image"]["medium"].as_str()
            })
        else {
            continue;
        };

        candidates.push(Candidate {
            title: title.to_string(),
            url: url.to_string(),
            score: similarity(original, title),
        });
    }
}

fn search_anime(
    query: &str,
    original: &[String],
    candidates: &mut Vec<Candidate>,
) {
    std::thread::sleep(
        Duration::from_millis(1100)
    );

    let Some(results) = request(
        "https://api.jikan.moe/v4/anime",
        query,
    ) else {
        return;
    };

    let Some(results) = results["data"].as_array()
    else {
        return;
    };

    for anime in results {
        let Some(url) =
            anime["images"]["jpg"]["large_image_url"]
                .as_str()
                .or_else(|| {
                    anime["images"]["jpg"]["image_url"]
                        .as_str()
                })
        else {
            continue;
        };

        let mut titles = Vec::new();

        for key in [
            "title",
            "title_english",
            "title_japanese",
        ] {
            if let Some(title) = anime[key].as_str() {
                titles.push(title);
            }
        }

        if let Some(aliases) = anime["titles"].as_array() {
            for alias in aliases {
                if let Some(title) = alias["title"].as_str() {
                    titles.push(title);
                }
            }
        }

        for title in titles {
            candidates.push(Candidate {
                title: title.to_string(),
                url: url.to_string(),
                score: similarity(original, title),
            });
        }
    }
}

pub fn fetch(path: &Path) -> Option<PathBuf> {
    if !path.is_dir() {
        return None;
    }

    let _lock = SEARCH_LOCK.lock().ok()?;

    let existing = thumbnails::custom_artwork(path);

    if existing.is_file() {
        return Some(existing);
    }

    let name = path.file_name()?
        .to_string_lossy();

    let words = keywords(&name);

    if words.is_empty() {
        return None;
    }

    let full_query = words.join(" ");

    let mut candidates = Vec::new();

    search_tvmaze(
        &full_query,
        &words,
        &mut candidates,
    );

    if !candidates.iter().any(|c| c.score >= 100.0) {
        search_anime(
            &full_query,
            &words,
            &mut candidates,
        );
    }

    if !candidates.iter().any(|c| c.score >= 90.0) {
        let mut searched = HashSet::new();

        for word in &words {
            if word.len() < 3
                || !searched.insert(word.clone())
            {
                continue;
            }

            search_tvmaze(
                word,
                &words,
                &mut candidates,
            );

            search_anime(
                word,
                &words,
                &mut candidates,
            );

            if candidates.iter().any(|c| c.score >= 100.0) {
                break;
            }
        }
    }

    candidates.sort_by(|a, b| {
        b.score.total_cmp(&a.score)
    });

    let mut attempted = HashSet::new();

    for candidate in candidates {
        if candidate.score < 65.0 {
            continue;
        }

        if !attempted.insert(candidate.url.clone()) {
            continue;
        }

        println!(
            "Poster match: {} -> {} ({:.1}%)",
            full_query,
            candidate.title,
            candidate.score,
        );

        let existing = thumbnails::custom_artwork(path);

        if existing.is_file() {
            return Some(existing);
        }

        if let Ok(image) = thumbnails::save_url_artwork(
            path,
            &candidate.url,
        ) {
            return Some(image);
        }
    }

    None
}
pub fn fetch_movie(path: &Path) -> Option<PathBuf> {
    let _lock = SEARCH_LOCK.lock().ok()?;

    let existing = thumbnails::custom_artwork(path);

    if existing.is_file() {
        return Some(existing);
    }

    let name = path.file_stem()?.to_string_lossy();

    let cleaned = crate::library::clean_title(&name);

    let mut words = keywords(&cleaned);
    let mut year = None;

    if let Some(index) = words.iter().position(|word| {
        word.len() == 4
            && word.parse::<u32>()
                .map(|y| (1900..=2035).contains(&y))
                .unwrap_or(false)
    }) {
        if index > 0 {
            year = words[index].parse::<u32>().ok();
            words.truncate(index);
        }
    }

    if words.is_empty() {
        return None;
    }

    let query = words.join(" ");

    if let Some(url) = search_wikipedia(&query,year) {
        if let Ok(image) = thumbnails::save_url_artwork(
            path,
            &url,
        ) {
            return Some(image);
        }
    }

    let output = Command::new("curl")
        .args([
            "-fsSL",
            "--connect-timeout", "5",
            "--max-time", "15",
            "--get",
            "--data-urlencode",
        ])
        .arg(format!("term={query}"))
        .args([
            "--data-urlencode", "entity=movie",
            "--data-urlencode", "media=movie",
            "--data-urlencode", "limit=25",
            "--data-urlencode", "country=US",
            "https://itunes.apple.com/search",
        ])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let response: Value =
        serde_json::from_slice(&output.stdout).ok()?;

    let results = response["results"].as_array()?;

    let mut candidates = Vec::new();

    for movie in results {
        let Some(title) = movie["trackName"].as_str() else {
            continue;
        };

        let Some(url) = movie["artworkUrl100"].as_str() else {
            continue;
        };

        let mut score = similarity(&words,title);

        if score < 75.0 {
            continue;
        }

        if let Some(expected) = year {
            let actual = movie["releaseDate"]
                .as_str()
                .and_then(|date| date.get(..4))
                .and_then(|value| value.parse::<u32>().ok());

            if let Some(actual) = actual {
                let difference = expected.abs_diff(actual);

                if difference == 0 {
                    score += 25.0;
                } else if difference == 1 {
                    score += 10.0;
                } else {
                    score -= 35.0;
                }
            }
        }

        let url = url
            .replace("100x100bb","600x600bb")
            .replace("100x100","600x600");

        candidates.push(Candidate {
            title: title.to_string(),
            url,
            score,
        });
    }

    candidates.sort_by(|a,b| {
        b.score.total_cmp(&a.score)
    });

    for candidate in candidates {
        if candidate.score < 75.0 {
            continue;
        }

        println!(
            "iTunes poster: {} -> {}",
            query,
            candidate.title
        );

        if let Ok(image) = thumbnails::save_url_artwork(
            path,
            &candidate.url,
        ) {
            return Some(image);
        }
    }

    None
}
fn search_wikipedia(
    query: &str,
    year: Option<u32>,
) -> Option<String> {
    let search = match year {
        Some(year) => format!("{query} {year} film"),
        None => format!("{query} film"),
    };

    let output = Command::new("curl")
        .args([
            "-fsSL",
            "--connect-timeout", "5",
            "--max-time", "15",
            "--user-agent", "MPV-AppleTV/0.1",
            "--get",
            "--data-urlencode", "action=query",
            "--data-urlencode", "generator=search",
            "--data-urlencode", "gsrnamespace=0",
            "--data-urlencode", "gsrlimit=5",
            "--data-urlencode", "prop=pageimages",
            "--data-urlencode", "piprop=original|thumbnail",
            "--data-urlencode", "pilicense=any",
            "--data-urlencode", "pithumbsize=1000",
            "--data-urlencode", "format=json",
            "--data-urlencode", "formatversion=2",
            "--data-urlencode",
        ])
        .arg(format!("gsrsearch={search}"))
        .arg("https://en.wikipedia.org/w/api.php")
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let response: Value =
        serde_json::from_slice(&output.stdout).ok()?;

    let pages = response["query"]["pages"].as_array()?;

    let words = keywords(query);

    let mut candidates = Vec::new();

    for page in pages {
        let Some(title) = page["title"].as_str() else {
            continue;
        };

        let lower = title.to_lowercase();

        if !lower.contains("film") {
            continue;
        }

        let clean = title.split('(')
            .next()
            .unwrap_or(title)
            .trim();

        let mut score = similarity(&words, clean);

        if score < 85.0 {
            continue;
        }

        if let Some(year) = year {
            if title.contains(&year.to_string()) {
                score += 25.0;
            }
        }

        let image = &page["original"];

        let width = image["width"].as_u64().unwrap_or(0);
        let height = image["height"].as_u64().unwrap_or(0);

        if width == 0 || height <= width {
            continue;
        }

        let Some(url) = image["source"].as_str() else {
            continue;
        };

        candidates.push(Candidate {
            title: title.to_string(),
            url: url.to_string(),
            score,
        });
    }

    candidates.sort_by(|a,b| {
        b.score.total_cmp(&a.score)
    });

    let candidate = candidates.first()?;

    println!(
        "Wikipedia poster: {} -> {}",
        query,
        candidate.title
    );

    Some(candidate.url.clone())
}