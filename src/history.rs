use rusqlite::{params, Connection, Result};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct WatchEntry {
    pub path: PathBuf,
    pub position: f64,
    pub duration: f64,
    pub updated_at: i64,
    pub completed: bool,
}

impl WatchEntry {
    pub fn progress(&self) -> f64 {
        if self.duration <= 0.0 {
            return 0.0;
        }

        (self.position / self.duration).clamp(0.0, 1.0)
    }
}

pub fn database_path() -> PathBuf {
    let directory = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("mpv-appletv");

    let _ = fs::create_dir_all(&directory);

    directory.join("history.db")
}

fn connect() -> Result<Connection> {
    let connection = Connection::open(database_path())?;

    connection.busy_timeout(
        std::time::Duration::from_secs(5)
    )?;

    connection.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS watch_history (
            path TEXT PRIMARY KEY,
            position REAL NOT NULL DEFAULT 0,
            duration REAL NOT NULL DEFAULT 0,
            updated_at INTEGER NOT NULL DEFAULT 0,
            completed INTEGER NOT NULL DEFAULT 0
        );

        CREATE INDEX IF NOT EXISTS history_recent
        ON watch_history(updated_at DESC);
        "
    )?;

    Ok(connection)
}

pub fn initialize() -> Result<()> {
    connect()?;
    Ok(())
}

pub fn save(
    path: &Path,
    position: f64,
    duration: f64,
) -> Result<()> {
    if !position.is_finite()
        || !duration.is_finite()
        || duration <= 0.0
    {
        return Ok(());
    }

    let connection = connect()?;

    let position = position.clamp(0.0, duration);

    let completed = position / duration >= 0.95;

    connection.execute(
        "
        INSERT INTO watch_history (
            path,
            position,
            duration,
            updated_at,
            completed
        )
        VALUES (?1, ?2, ?3, unixepoch(), ?4)
        ON CONFLICT(path) DO UPDATE SET
            position = excluded.position,
            duration = excluded.duration,
            updated_at = excluded.updated_at,
            completed = excluded.completed
        ",
        params![
            path.to_string_lossy().as_ref(),
            position,
            duration,
            completed
        ],
    )?;

    Ok(())
}

pub fn get(path: &Path) -> Option<WatchEntry> {
    let connection = connect().ok()?;

    connection.query_row(
        "
        SELECT path, position, duration,
               updated_at, completed
        FROM watch_history
        WHERE path = ?1
        ",
        params![path.to_string_lossy().as_ref()],
        |row| {
            Ok(WatchEntry {
                path: PathBuf::from(
                    row.get::<_, String>(0)?
                ),
                position: row.get(1)?,
                duration: row.get(2)?,
                updated_at: row.get(3)?,
                completed: row.get(4)?,
            })
        },
    ).ok()
}

pub fn resume_position(path: &Path) -> f64 {
    get(path)
        .filter(|entry| !entry.completed)
        .map(|entry| entry.position)
        .unwrap_or(0.0)
}

pub fn continue_watching() -> Vec<WatchEntry> {
    let Ok(connection) = connect() else {
        return Vec::new();
    };

    let Ok(mut statement) = connection.prepare(
        "
        SELECT path, position, duration,
               updated_at, completed
        FROM watch_history
        WHERE completed = 0
          AND position >= 5
        ORDER BY updated_at DESC
        LIMIT 50
        "
    ) else {
        return Vec::new();
    };

    let Ok(rows) = statement.query_map([], |row| {
        Ok(WatchEntry {
            path: PathBuf::from(
                row.get::<_, String>(0)?
            ),
            position: row.get(1)?,
            duration: row.get(2)?,
            updated_at: row.get(3)?,
            completed: row.get(4)?,
        })
    }) else {
        return Vec::new();
    };

    rows.filter_map(|row| row.ok())
        .filter(|entry| entry.path.is_file())
        .collect()
}

pub fn reset(path: &Path) -> Result<()> {
    let connection = connect()?;

    connection.execute(
        "DELETE FROM watch_history WHERE path = ?1",
        params![path.to_string_lossy().as_ref()],
    )?;

    Ok(())
}