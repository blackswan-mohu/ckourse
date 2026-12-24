use rusqlite::{params, Connection, Result as SqlResult};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;

use crate::parser::{ParsedCourse, ParsedResource};

// --- Stable identity helpers (decouple learning records from media files) ---

/// Normalize a name/path fragment to alphanumerics (CJK kept) lower-cased.
pub(crate) fn norm_key(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_alphanumeric() {
            for lc in c.to_lowercase() {
                out.push(lc);
            }
        }
    }
    out
}

/// Extract an 11-char YouTube id from a `[xxxxxxxxxxx]` suffix/segment.
pub(crate) fn yt_id(path: &str) -> Option<String> {
    let bytes = path.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'[' {
            if let Some(rel) = path[i + 1..].find(']') {
                let inner = &path[i + 1..i + 1 + rel];
                if inner.len() == 11
                    && inner
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                {
                    return Some(inner.to_string());
                }
            }
        }
        i += 1;
    }
    None
}

/// Last `n` path components, each normalized and joined by '/'.
/// Uses only the tail so a different machine root does not change the key.
pub(crate) fn path_tail_key(path: &str, n: usize) -> String {
    let comps: Vec<&str> = path
        .split(['/', '\\'])
        .map(str::trim)
        .filter(|x| !x.is_empty() && *x != ":")
        .collect();
    let start = comps.len().saturating_sub(n);
    comps[start..]
        .iter()
        .map(|seg| norm_key(seg))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

/// Stable course key from its import folder (tail) or title fallback.
pub(crate) fn course_key_for(folder_path: &str, title: &str) -> String {
    let tail = path_tail_key(folder_path, 2);
    if !tail.is_empty() {
        format!("dir:{}", tail)
    } else {
        format!("title:{}", norm_key(title))
    }
}

/// Stable resource key for a video file: YouTube id when present, else path sig.
pub(crate) fn resource_key_for(video_path: &str) -> String {
    if let Some(id) = yt_id(video_path) {
        return format!("yt:{}", id);
    }
    let p = Path::new(video_path);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let parent = p.parent().and_then(|x| x.file_name()).and_then(|s| s.to_str()).unwrap_or("");
    let sk = norm_key(stem);
    if !sk.is_empty() {
        format!("file:{}/{}", norm_key(parent), sk)
    } else {
        format!("path:{}", norm_key(video_path))
    }
}

/// Stable lesson key inside a course. Order + title survive re-imports/renames of root.
pub(crate) fn lesson_key_for(course_key: &str, sort_order: i64, title: &str) -> String {
    format!("{}#L{:03}-{}", course_key, sort_order, norm_key(title))
}

fn media_source_for(uri: &str) -> &'static str {
    if uri.starts_with("gdrive:") {
        "drive"
    } else if uri.starts_with(crate::remote::URI_PREFIX) {
        "remote"
    } else {
        "local"
    }
}

// --- Database state ---

pub struct DbState {
    pub conn: Mutex<Connection>,
}

// --- API types (sent to/from frontend) ---

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Course {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub completed_lessons: i64,
    pub total_lessons: i64,
    pub status: String,
    pub accent_color: String,
    pub last_watched: Option<String>,
    pub category: String,
    pub folder_path: String,
    pub description: Option<String>,
    pub thumbnail_path: Option<String>,
    pub bookmarked: bool,
    pub series_id: Option<i64>,
    pub series_name: Option<String>,
    pub course_key: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Series {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub accent_color: String,
    pub sort_order: i64,
    pub course_count: i64,
    pub completed_count: i64,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CourseDetail {
    pub course_id: i64,
    pub total_duration: i64,
    pub resources: Vec<Resource>,
    pub sections: Vec<Section>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    pub id: i64,
    pub title: String,
    pub lessons: Vec<Lesson>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Lesson {
    pub id: i64,
    pub title: String,
    pub duration: i64,
    pub completed: bool,
    pub is_last_watched: bool,
    pub video_path: String,
    pub last_position: f64,
    pub favorited: bool,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Resource {
    pub id: i64,
    /// `None` for course-level resources, the owning lesson otherwise.
    pub lesson_id: Option<i64>,
    pub title: String,
    #[serde(rename = "type")]
    pub resource_type: String,
    pub path: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: i64,
    pub course_id: i64,
    pub lesson_id: i64,
    pub lesson_title: String,
    pub content: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct NoteWithCourse {
    pub id: i64,
    pub course_id: i64,
    pub lesson_id: i64,
    pub lesson_title: String,
    pub content: String,
    pub created_at: String,
    pub updated_at: String,
    pub course_title: String,
    pub accent_color: String,
    /// Empty when the lesson no longer exists
    pub video_path: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub kind: String, // "course" | "lesson"
    pub course_id: i64,
    pub course_title: String,
    pub accent_color: String,
    pub lesson_id: Option<i64>,
    pub lesson_title: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Subtitle {
    pub id: i64,
    pub lesson_id: i64,
    pub path: String,
    pub language: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveCourseInput {
    pub title: String,
    pub author: String,
    pub accent_color: String,
    pub category: String,
}

// --- Database initialization ---

pub fn init_db(app_data_dir: &Path) -> SqlResult<Connection> {
    std::fs::create_dir_all(app_data_dir).ok();
    let db_path = app_data_dir.join("ckourse.db");
    let conn = Connection::open(db_path)?;

    conn.execute_batch("PRAGMA journal_mode = WAL;")?;
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    conn.execute_batch("PRAGMA synchronous = NORMAL;")?;
    conn.execute_batch("PRAGMA busy_timeout = 5000;")?;

    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS courses (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            author TEXT NOT NULL DEFAULT '',
            accent_color TEXT NOT NULL DEFAULT '#61DAFB',
            category TEXT NOT NULL DEFAULT 'other',
            description TEXT,
            thumbnail_path TEXT,
            folder_path TEXT NOT NULL,
            source_type TEXT NOT NULL DEFAULT 'local',
            last_watched TEXT,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS sections (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            course_id INTEGER NOT NULL REFERENCES courses(id) ON DELETE CASCADE,
            title TEXT NOT NULL,
            sort_order INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS lessons (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            section_id INTEGER NOT NULL REFERENCES sections(id) ON DELETE CASCADE,
            title TEXT NOT NULL,
            video_path TEXT NOT NULL,
            sort_order INTEGER NOT NULL DEFAULT 0,
            completed INTEGER NOT NULL DEFAULT 0,
            is_last_watched INTEGER NOT NULL DEFAULT 0,
            duration INTEGER NOT NULL DEFAULT 0,
            last_position REAL NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS subtitles (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            lesson_id INTEGER NOT NULL REFERENCES lessons(id) ON DELETE CASCADE,
            path TEXT NOT NULL,
            language TEXT,
            is_positional_match INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS resources (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            course_id INTEGER,
            lesson_id INTEGER,
            title TEXT NOT NULL,
            path TEXT NOT NULL,
            resource_type TEXT NOT NULL DEFAULT 'other'
        );

        CREATE TABLE IF NOT EXISTS notes (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            course_id INTEGER NOT NULL REFERENCES courses(id) ON DELETE CASCADE,
            lesson_id INTEGER NOT NULL,
            lesson_title TEXT NOT NULL,
            content TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS bookmarks (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            course_id INTEGER NOT NULL UNIQUE REFERENCES courses(id) ON DELETE CASCADE,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS favorites (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            lesson_id INTEGER NOT NULL UNIQUE REFERENCES lessons(id) ON DELETE CASCADE,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS activity_log (
            date TEXT PRIMARY KEY
        );

        CREATE TABLE IF NOT EXISTS settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS custom_categories (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL UNIQUE
        );

        CREATE TABLE IF NOT EXISTS servers (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            kind TEXT NOT NULL,
            host TEXT NOT NULL DEFAULT '',
            port INTEGER NOT NULL DEFAULT 22,
            username TEXT NOT NULL DEFAULT '',
            base_path TEXT NOT NULL DEFAULT '/',
            bucket TEXT NOT NULL DEFAULT '',
            region TEXT NOT NULL DEFAULT '',
            path_style INTEGER NOT NULL DEFAULT 1,
            host_fingerprint TEXT,
            created_at TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_sections_course_id ON sections(course_id);
        CREATE INDEX IF NOT EXISTS idx_lessons_section_id ON lessons(section_id);
        CREATE INDEX IF NOT EXISTS idx_lessons_completed ON lessons(completed);
        CREATE INDEX IF NOT EXISTS idx_notes_course_id ON notes(course_id);
        CREATE INDEX IF NOT EXISTS idx_subtitles_lesson_id ON subtitles(lesson_id);
        CREATE INDEX IF NOT EXISTS idx_resources_course_id ON resources(course_id);
        CREATE INDEX IF NOT EXISTS idx_courses_updated_at ON courses(updated_at DESC);
        ",
    )?;

    // Migrations for existing databases
    let _ = conn.execute_batch(
        "ALTER TABLE lessons ADD COLUMN last_position REAL NOT NULL DEFAULT 0;",
    );

    // Source type (local folder vs Google Drive) for existing databases
    let _ = conn.execute_batch(
        "ALTER TABLE courses ADD COLUMN source_type TEXT NOT NULL DEFAULT 'local';",
    );

    // Saved servers (SFTP / WebDAV / S3) for existing databases. Secrets live in
    // the OS keychain keyed by `id`, never in this table.
    let _ = conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS servers (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            kind TEXT NOT NULL,
            host TEXT NOT NULL DEFAULT '',
            port INTEGER NOT NULL DEFAULT 22,
            username TEXT NOT NULL DEFAULT '',
            base_path TEXT NOT NULL DEFAULT '/',
            bucket TEXT NOT NULL DEFAULT '',
            region TEXT NOT NULL DEFAULT '',
            path_style INTEGER NOT NULL DEFAULT 1,
            host_fingerprint TEXT,
            created_at TEXT NOT NULL
        );",
    );

    // Bookmarks table migration for existing databases
    let _ = conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS bookmarks (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            course_id INTEGER NOT NULL UNIQUE REFERENCES courses(id) ON DELETE CASCADE,
            created_at TEXT NOT NULL
        );",
    );

    // Activity log table migration for existing databases
    let _ = conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS activity_log (date TEXT PRIMARY KEY);",
    );

    // Seed activity_log from existing last_watched dates
    let _ = conn.execute_batch(
        "INSERT OR IGNORE INTO activity_log (date)
         SELECT SUBSTR(last_watched, 1, 10) FROM courses WHERE last_watched IS NOT NULL;",
    );

    // Favorites table migration for existing databases
    let _ = conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS favorites (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            lesson_id INTEGER NOT NULL UNIQUE REFERENCES lessons(id) ON DELETE CASCADE,
            created_at TEXT NOT NULL
        );",
    );

    // Custom categories table migration for existing databases
    let _ = conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS custom_categories (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL UNIQUE
        );",
    );

    // `resources` has no foreign key, so older versions left a deleted
    // course's resources behind. Clear any that remain.
    let _ = conn.execute_batch(
        "DELETE FROM resources WHERE course_id IS NULL OR course_id NOT IN (SELECT id FROM courses);",
    );

    // v1.4: series grouping + stable identity + independent media registry.
    migrate_decouple(&conn, app_data_dir)?;

    Ok(conn)
}

/// Idempotent one-time migration: additive columns/tables + backfill.
/// Takes a consistent `VACUUM INTO` backup before mutating anything.
fn migrate_decouple(conn: &Connection, app_data_dir: &Path) -> SqlResult<()> {
    let done: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = 'decouple_v1_done'",
            [],
            |r| r.get(0),
        )
        .ok();
    if done.as_deref() == Some("1") {
        return Ok(());
    }

    // Consistent safety backup (SQLite backup snapshot).
    let backup_dir = app_data_dir.join("备份");
    let _ = std::fs::create_dir_all(&backup_dir);
    let stamp = chrono_now().replace([':', 'T'], "-");
    let backup_path = backup_dir.join(format!("解耦迁移前-{}.db", stamp));
    let _ = conn.execute("VACUUM INTO ?1", params![backup_path.to_string_lossy()]);

    // Additive columns (ignore "duplicate column" on re-run / partial states).
    for stmt in [
        "ALTER TABLE courses ADD COLUMN course_key TEXT",
        "ALTER TABLE courses ADD COLUMN series_id INTEGER",
        "ALTER TABLE lessons ADD COLUMN lesson_key TEXT",
        "ALTER TABLE lessons ADD COLUMN resource_key TEXT",
        "ALTER TABLE lessons ADD COLUMN media_id INTEGER",
    ] {
        let _ = conn.execute(stmt, []);
    }

    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS series (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL UNIQUE,
            description TEXT,
            accent_color TEXT NOT NULL DEFAULT '#61DAFB',
            sort_order INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS media_assets (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            resource_key TEXT NOT NULL UNIQUE,
            kind TEXT NOT NULL DEFAULT 'video',
            title TEXT,
            source TEXT NOT NULL DEFAULT 'local',
            uri TEXT NOT NULL,
            duration INTEGER NOT NULL DEFAULT 0,
            size INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_courses_series ON courses(series_id);
        CREATE INDEX IF NOT EXISTS idx_lessons_media ON lessons(media_id);
        CREATE INDEX IF NOT EXISTS idx_lessons_resource_key ON lessons(resource_key);
        ",
    )?;

    let now = chrono_now();

    // Backfill series from the existing brand `category` values (Tia/方方土/华尔街学堂).
    let mut cats = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT DISTINCT category FROM courses
             WHERE category IS NOT NULL AND TRIM(category) <> '' AND category <> 'other'",
        )?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        for r in rows {
            if let Ok(name) = r {
                cats.push(name);
            }
        }
    }
    for (i, name) in cats.iter().enumerate() {
        conn.execute(
            "INSERT OR IGNORE INTO series (name, sort_order, created_at) VALUES (?1, ?2, ?3)",
            params![name, i as i64, now],
        )?;
    }
    conn.execute(
        "UPDATE courses SET series_id = (SELECT id FROM series WHERE series.name = courses.category)
         WHERE series_id IS NULL
           AND category IN (SELECT name FROM series)",
        [],
    )?;

    // Backfill stable course keys (dedupe defensively).
    {
        let mut stmt = conn.prepare("SELECT id, title, folder_path FROM courses")?;
        let rows: Vec<(i64, String, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .filter_map(|r| r.ok())
            .collect();
        let mut seen = std::collections::HashSet::new();
        for (id, title, folder) in rows {
            let mut key = course_key_for(&folder, &title);
            if !seen.insert(key.clone()) {
                key = format!("{}#c{}", key, id);
            }
            conn.execute("UPDATE courses SET course_key = ?1 WHERE id = ?2", params![key, id])?;
        }
    }

    // Backfill media asset registry + lesson keys/resource bindings.
    {
        let mut stmt = conn.prepare(
            "SELECT l.id, l.title, l.video_path, l.sort_order, l.duration, c.course_key
             FROM lessons l
             JOIN sections s ON s.id = l.section_id
             JOIN courses c ON c.id = s.course_id",
        )?;
        let rows: Vec<(i64, String, String, i64, i64, String)> = stmt
            .query_map([], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))
            })?
            .filter_map(|r| r.ok())
            .collect();
        for (lid, title, video_path, sort_order, duration, course_key) in rows {
            let rkey = resource_key_for(&video_path);
            let source = media_source_for(&video_path);
            conn.execute(
                "INSERT INTO media_assets (resource_key, kind, title, source, uri, duration, created_at, updated_at)
                 VALUES (?1,'video',?2,?3,?4,?5,?6,?6)
                 ON CONFLICT(resource_key) DO UPDATE SET
                    uri = excluded.uri, title = excluded.title,
                    duration = excluded.duration, source = excluded.source,
                    updated_at = excluded.updated_at",
                params![rkey, title, source, video_path, duration, now],
            )?;
            let media_id: i64 =
                conn.query_row("SELECT id FROM media_assets WHERE resource_key = ?1", params![rkey], |r| r.get(0))?;
            let lkey = lesson_key_for(&course_key, sort_order, &title);
            conn.execute(
                "UPDATE lessons SET lesson_key = ?1, resource_key = ?2, media_id = ?3 WHERE id = ?4",
                params![lkey, rkey, media_id, lid],
            )?;
        }
    }

    // Best-effort unique indexes (data is already de-duplicated by construction).
    let _ = conn.execute(
        "CREATE UNIQUE INDEX IF NOT EXISTS ux_courses_course_key ON courses(course_key)",
        [],
    );
    let _ = conn.execute(
        "CREATE UNIQUE INDEX IF NOT EXISTS ux_lessons_lesson_key ON lessons(lesson_key)",
        [],
    );

    set_setting(conn, "decouple_v1_done", "1")?;
    Ok(())
}

// --- Course operations ---

pub fn save_parsed_course(
    conn: &Connection,
    parsed: &ParsedCourse,
    input: &SaveCourseInput,
) -> SqlResult<i64> {
    let now = chrono_now();
    // Wrap the entire import in a transaction so a partial failure rolls back cleanly
    conn.execute_batch("BEGIN")?;
    match save_parsed_course_inner(conn, parsed, input, &now) {
        Ok(id) => {
            conn.execute_batch("COMMIT")?;
            Ok(id)
        }
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK");
            Err(e)
        }
    }
}

fn upsert_media_asset(
    conn: &Connection,
    resource_key: &str,
    title: &str,
    uri: &str,
    duration: i64,
    now: &str,
) -> SqlResult<i64> {
    let source = media_source_for(uri);
    conn.execute(
        "INSERT INTO media_assets (resource_key, kind, title, source, uri, duration, created_at, updated_at)
         VALUES (?1,'video',?2,?3,?4,?5,?6,?6)
         ON CONFLICT(resource_key) DO UPDATE SET
            uri = excluded.uri, title = excluded.title,
            duration = excluded.duration, source = excluded.source,
            updated_at = excluded.updated_at",
        params![resource_key, title, source, uri, duration, now],
    )?;
    conn.query_row(
        "SELECT id FROM media_assets WHERE resource_key = ?1",
        params![resource_key],
        |r| r.get(0),
    )
}

fn save_parsed_course_inner(
    conn: &Connection,
    parsed: &ParsedCourse,
    input: &SaveCourseInput,
    now: &str,
) -> SqlResult<i64> {
    // The folder_path's prefix identifies the source: `gdrive:<rootId>` for
    // Drive, `srv:<serverId>:<path>` for a saved server, a filesystem path otherwise.
    let source_type = if parsed.folder_path.starts_with("gdrive:") {
        "drive"
    } else if parsed.folder_path.starts_with(crate::remote::URI_PREFIX) {
        "remote"
    } else {
        "local"
    };

    // Stable course identity + optional series resolution (category is the brand).
    let course_key = course_key_for(&parsed.folder_path, &input.title);
    let series_id: Option<i64> = conn
        .query_row(
            "SELECT id FROM series WHERE name = ?1",
            params![input.category],
            |r| r.get(0),
        )
        .ok();

    // Upsert course by stable key so re-imports reuse the same record and keep
    // every learning metric attached to it.
    let course_id: i64 = match conn.query_row(
        "SELECT id FROM courses WHERE course_key = ?1",
        params![course_key],
        |r| r.get(0),
    ) {
        Ok(id) => {
            conn.execute(
                "UPDATE courses SET title=?1, author=?2, accent_color=?3, category=?4,
                        description=?5, thumbnail_path=?6, folder_path=?7, source_type=?8,
                        series_id=COALESCE(?9, series_id), updated_at=?10
                 WHERE id=?11",
                params![
                    input.title,
                    input.author,
                    input.accent_color,
                    input.category,
                    parsed.description,
                    parsed.thumbnail_path,
                    parsed.folder_path,
                    source_type,
                    series_id,
                    now,
                    id,
                ],
            )?;
            id
        }
        Err(rusqlite::Error::QueryReturnedNoRows) => {
            conn.execute(
                "INSERT INTO courses (title, author, accent_color, category, description, thumbnail_path, folder_path, source_type, course_key, series_id, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    input.title,
                    input.author,
                    input.accent_color,
                    input.category,
                    parsed.description,
                    parsed.thumbnail_path,
                    parsed.folder_path,
                    source_type,
                    course_key,
                    series_id,
                    now,
                    now,
                ],
            )?;
            conn.last_insert_rowid()
        }
        Err(e) => return Err(e),
    };

    // Course-level resources (idempotent across re-imports).
    for r in &parsed.resources {
        let rt = format!("{:?}", r.resource_type).to_lowercase();
        conn.execute(
            "INSERT INTO resources (course_id, lesson_id, title, path, resource_type)
             SELECT ?1, NULL, ?2, ?3, ?4 WHERE NOT EXISTS (
               SELECT 1 FROM resources WHERE course_id=?1 AND lesson_id IS NULL AND path=?3)",
            params![course_id, r.title, r.path, rt],
        )?;
    }

    // Upsert sections by title within the course.
    for section in &parsed.sections {
        let section_id: i64 = match conn.query_row(
            "SELECT id FROM sections WHERE course_id = ?1 AND title = ?2 ORDER BY id LIMIT 1",
            params![course_id, section.title],
            |r| r.get(0),
        ) {
            Ok(id) => {
                conn.execute(
                    "UPDATE sections SET sort_order=?1 WHERE id=?2",
                    params![section.order as i64, id],
                )?;
                id
            }
            Err(rusqlite::Error::QueryReturnedNoRows) => {
                conn.execute(
                    "INSERT INTO sections (course_id, title, sort_order) VALUES (?1, ?2, ?3)",
                    params![course_id, section.title, section.order as i64],
                )?;
                conn.last_insert_rowid()
            }
            Err(e) => return Err(e),
        };

        for lesson in &section.lessons {
            let duration_min = (lesson.duration_secs / 60) as i64;
            let rkey = resource_key_for(&lesson.video_path);
            let lkey = lesson_key_for(&course_key, lesson.order as i64, &lesson.title);
            let media_id =
                upsert_media_asset(conn, &rkey, &lesson.title, &lesson.video_path, duration_min, now)?;

            // Match an existing lesson by stable key, then by resource key.
            let existing: Option<i64> = conn
                .query_row(
                    "SELECT l.id FROM lessons l
                     JOIN sections s ON s.id = l.section_id
                     WHERE s.course_id = ?1 AND l.lesson_key = ?2
                     LIMIT 1",
                    params![course_id, lkey],
                    |r| r.get(0),
                )
                .ok()
                .or_else(|| {
                    conn.query_row(
                        "SELECT l.id FROM lessons l
                         JOIN sections s ON s.id = l.section_id
                         WHERE s.course_id = ?1 AND l.resource_key = ?2
                         LIMIT 1",
                        params![course_id, rkey],
                        |r| r.get(0),
                    )
                    .ok()
                });

            let lesson_id = match existing {
                Some(id) => {
                    // Re-bind resource/metadata but KEEP completed/last_position/favorites.
                    conn.execute(
                        "UPDATE lessons SET section_id=?1, title=?2, video_path=?3, sort_order=?4,
                                duration=?5, lesson_key=?6, resource_key=?7, media_id=?8
                         WHERE id=?9",
                        params![
                            section_id,
                            lesson.title,
                            lesson.video_path,
                            lesson.order as i64,
                            duration_min,
                            lkey,
                            rkey,
                            media_id,
                            id,
                        ],
                    )?;
                    id
                }
                None => {
                    conn.execute(
                        "INSERT INTO lessons (section_id, title, video_path, sort_order, completed, is_last_watched, duration, lesson_key, resource_key, media_id)
                         VALUES (?1, ?2, ?3, ?4, 0, 0, ?5, ?6, ?7, ?8)",
                        params![
                            section_id,
                            lesson.title,
                            lesson.video_path,
                            lesson.order as i64,
                            duration_min,
                            lkey,
                            rkey,
                            media_id,
                        ],
                    )?;
                    conn.last_insert_rowid()
                }
            };

            // Subtitles are derived from disk; refresh the bindings for this lesson.
            conn.execute("DELETE FROM subtitles WHERE lesson_id = ?1", params![lesson_id])?;
            for sub in &lesson.subtitles {
                conn.execute(
                    "INSERT INTO subtitles (lesson_id, path, language, is_positional_match) VALUES (?1, ?2, ?3, ?4)",
                    params![lesson_id, sub.path, sub.language, sub.is_positional_match as i32],
                )?;
            }

            // Lesson-level attachments (idempotent across re-imports).
            for r in &lesson.resources {
                let rt = format!("{:?}", r.resource_type).to_lowercase();
                conn.execute(
                    "INSERT INTO resources (course_id, lesson_id, title, path, resource_type)
                     SELECT ?1, ?2, ?3, ?4, ?5 WHERE NOT EXISTS (
                       SELECT 1 FROM resources WHERE course_id=?1 AND lesson_id=?2 AND path=?4)",
                    params![course_id, lesson_id, r.title, r.path, rt],
                )?;
            }
        }
    }

    Ok(course_id)
}

pub fn get_all_courses(conn: &Connection) -> SqlResult<Vec<Course>> {
    let mut stmt = conn.prepare(
        "SELECT c.id, c.title, c.author, c.accent_color, c.category, c.folder_path,
                c.description, c.thumbnail_path, c.last_watched,
                (SELECT COUNT(*) FROM lessons l JOIN sections s ON l.section_id = s.id WHERE s.course_id = c.id) as total,
                (SELECT COUNT(*) FROM lessons l JOIN sections s ON l.section_id = s.id WHERE s.course_id = c.id AND l.completed = 1) as completed,
                (SELECT COUNT(*) > 0 FROM bookmarks b WHERE b.course_id = c.id) as bookmarked,
                c.series_id, s.name, c.course_key
         FROM courses c
         LEFT JOIN series s ON s.id = c.series_id
         ORDER BY c.updated_at DESC",
    )?;

    let courses = stmt
        .query_map([], |row| {
            let total: i64 = row.get(9)?;
            let completed: i64 = row.get(10)?;
            let status = if completed == 0 {
                "not-started"
            } else if completed >= total {
                "completed"
            } else {
                "in-progress"
            };

            Ok(Course {
                id: row.get(0)?,
                title: row.get(1)?,
                author: row.get(2)?,
                accent_color: row.get(3)?,
                category: row.get(4)?,
                folder_path: row.get(5)?,
                description: row.get(6)?,
                thumbnail_path: row.get(7)?,
                last_watched: row.get(8)?,
                total_lessons: total,
                completed_lessons: completed,
                status: status.to_string(),
                bookmarked: row.get::<_, i32>(11)? != 0,
                series_id: row.get(12)?,
                series_name: row.get(13)?,
                course_key: row.get(14)?,
            })
        })?
        .collect::<SqlResult<Vec<_>>>()?;

    Ok(courses)
}

pub fn get_course_detail(conn: &Connection, course_id: i64) -> SqlResult<Option<CourseDetail>> {
    // Check course exists
    let exists: bool = conn.query_row(
        "SELECT COUNT(*) > 0 FROM courses WHERE id = ?1",
        params![course_id],
        |row| row.get(0),
    )?;

    if !exists {
        return Ok(None);
    }

    // Get sections
    let mut section_stmt = conn.prepare(
        "SELECT id, title FROM sections WHERE course_id = ?1 ORDER BY sort_order",
    )?;

    let mut lesson_stmt = conn.prepare(
        "SELECT l.id, l.title, l.video_path, l.duration, l.completed, l.is_last_watched, l.last_position,
                (SELECT COUNT(*) > 0 FROM favorites f WHERE f.lesson_id = l.id) as favorited
         FROM lessons l WHERE l.section_id = ?1 ORDER BY l.sort_order",
    )?;

    let sections: Vec<Section> = section_stmt
        .query_map(params![course_id], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<SqlResult<Vec<_>>>()?
        .into_iter()
        .map(|(sid, stitle)| {
            let lessons: Vec<Lesson> = match lesson_stmt.query_map(params![sid], |row| {
                Ok(Lesson {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    video_path: row.get(2)?,
                    duration: row.get(3)?,
                    completed: row.get::<_, i32>(4)? != 0,
                    is_last_watched: row.get::<_, i32>(5)? != 0,
                    last_position: row.get(6)?,
                    favorited: row.get::<_, i32>(7)? != 0,
                })
            }) {
                Ok(rows) => rows.filter_map(|r| r.ok()).collect(),
                Err(_) => Vec::new(),
            };

            Section {
                id: sid,
                title: stitle,
                lessons,
            }
        })
        .collect();

    // Get resources — course-level first, then lesson-level. The frontend splits
    // them by `lesson_id` so the Resources tab can show the active lesson's files.
    let mut res_stmt = conn.prepare(
        "SELECT id, lesson_id, title, resource_type, path FROM resources
         WHERE course_id = ?1
         ORDER BY lesson_id IS NOT NULL, lesson_id, id",
    )?;

    let resources: Vec<Resource> = res_stmt
        .query_map(params![course_id], |row| {
            Ok(Resource {
                id: row.get(0)?,
                lesson_id: row.get(1)?,
                title: row.get(2)?,
                resource_type: row.get(3)?,
                path: row.get(4)?,
            })
        })?
        .collect::<SqlResult<Vec<_>>>()?;

    let total_duration: i64 = sections
        .iter()
        .flat_map(|s| &s.lessons)
        .map(|l| l.duration)
        .sum();

    Ok(Some(CourseDetail {
        course_id,
        total_duration,
        resources,
        sections,
    }))
}

/// Attach files to a course or one of its lessons without reimporting the course.
pub fn add_resources(
    conn: &mut Connection,
    course_id: i64,
    lesson_id: Option<i64>,
    resources: &[ParsedResource],
) -> SqlResult<usize> {
    let tx = conn.transaction()?;
    let valid_scope: bool = tx.query_row(
        "SELECT EXISTS (
            SELECT 1 FROM courses WHERE id = ?1 AND (
                ?2 IS NULL OR EXISTS (
                    SELECT 1 FROM lessons l JOIN sections s ON s.id = l.section_id
                    WHERE l.id = ?2 AND s.course_id = courses.id
                )
            )
        )",
        params![course_id, lesson_id],
        |row| row.get(0),
    )?;
    if !valid_scope {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    }

    let mut added = 0;
    for resource in resources {
        let resource_type = format!("{:?}", resource.resource_type).to_lowercase();
        added += tx.execute(
            "INSERT INTO resources (course_id, lesson_id, title, path, resource_type)
             SELECT ?1, ?2, ?3, ?4, ?5 WHERE NOT EXISTS (
                 SELECT 1 FROM resources
                 WHERE course_id = ?1 AND lesson_id IS ?2 AND path = ?4
             )",
            params![course_id, lesson_id, resource.title, resource.path, resource_type],
        )?;
    }
    tx.commit()?;
    Ok(added)
}

/// Stored path (local path, `srv:` or `gdrive:` URI) of a resource.
pub fn get_resource_path(conn: &Connection, resource_id: i64) -> SqlResult<Option<String>> {
    let mut stmt = conn.prepare("SELECT path FROM resources WHERE id = ?1")?;
    let mut rows = stmt.query(params![resource_id])?;
    match rows.next()? {
        Some(row) => Ok(Some(row.get(0)?)),
        None => Ok(None),
    }
}

pub fn get_course_by_id(conn: &Connection, course_id: i64) -> SqlResult<Option<Course>> {
    let mut stmt = conn.prepare(
        "SELECT c.id, c.title, c.author, c.accent_color, c.category, c.folder_path,
                c.description, c.thumbnail_path, c.last_watched,
                (SELECT COUNT(*) FROM lessons l JOIN sections s ON l.section_id = s.id WHERE s.course_id = c.id) as total,
                (SELECT COUNT(*) FROM lessons l JOIN sections s ON l.section_id = s.id WHERE s.course_id = c.id AND l.completed = 1) as completed,
                (SELECT COUNT(*) > 0 FROM bookmarks b WHERE b.course_id = c.id) as bookmarked,
                c.series_id, s.name, c.course_key
         FROM courses c
         LEFT JOIN series s ON s.id = c.series_id
         WHERE c.id = ?1",
    )?;

    match stmt.query_row(params![course_id], |row| {
        let total: i64 = row.get(9)?;
        let completed: i64 = row.get(10)?;
        let status = if completed == 0 {
            "not-started"
        } else if completed >= total {
            "completed"
        } else {
            "in-progress"
        };
        Ok(Course {
            id: row.get(0)?,
            title: row.get(1)?,
            author: row.get(2)?,
            accent_color: row.get(3)?,
            category: row.get(4)?,
            folder_path: row.get(5)?,
            description: row.get(6)?,
            thumbnail_path: row.get(7)?,
            last_watched: row.get(8)?,
            total_lessons: total,
            completed_lessons: completed,
            status: status.to_string(),
            bookmarked: row.get::<_, i32>(11)? != 0,
            series_id: row.get(12)?,
            series_name: row.get(13)?,
            course_key: row.get(14)?,
        })
    }) {
        Ok(c) => Ok(Some(c)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn toggle_lesson_completed(conn: &Connection, lesson_id: i64) -> SqlResult<bool> {
    let current: i32 = conn.query_row(
        "SELECT completed FROM lessons WHERE id = ?1",
        params![lesson_id],
        |row| row.get(0),
    )?;

    let new_val = if current == 0 { 1 } else { 0 };
    conn.execute(
        "UPDATE lessons SET completed = ?1 WHERE id = ?2",
        params![new_val, lesson_id],
    )?;

    // Update course updated_at
    conn.execute(
        "UPDATE courses SET updated_at = ?1 WHERE id = (
            SELECT s.course_id FROM sections s JOIN lessons l ON l.section_id = s.id WHERE l.id = ?2
        )",
        params![chrono_now(), lesson_id],
    )?;

    record_activity(conn);

    Ok(new_val != 0)
}

pub fn set_last_watched(conn: &Connection, course_id: i64, lesson_id: i64) -> SqlResult<()> {
    // Clear all is_last_watched for this course
    conn.execute(
        "UPDATE lessons SET is_last_watched = 0 WHERE section_id IN (SELECT id FROM sections WHERE course_id = ?1)",
        params![course_id],
    )?;

    // Set the new one
    conn.execute(
        "UPDATE lessons SET is_last_watched = 1 WHERE id = ?1",
        params![lesson_id],
    )?;

    let now = chrono_now();
    conn.execute(
        "UPDATE courses SET last_watched = ?1, updated_at = ?1 WHERE id = ?2",
        params![now, course_id],
    )?;

    record_activity(conn);

    Ok(())
}

pub fn update_course(
    conn: &Connection,
    course_id: i64,
    title: &str,
    author: &str,
    accent_color: &str,
    category: &str,
) -> SqlResult<()> {
    let now = chrono_now();
    conn.execute(
        "UPDATE courses SET title = ?1, author = ?2, accent_color = ?3, category = ?4, updated_at = ?5 WHERE id = ?6",
        params![title, author, accent_color, category, now, course_id],
    )?;
    Ok(())
}

pub fn reset_course_progress(conn: &Connection, course_id: i64) -> SqlResult<()> {
    conn.execute(
        "UPDATE lessons SET completed = 0, is_last_watched = 0
         WHERE section_id IN (SELECT id FROM sections WHERE course_id = ?1)",
        params![course_id],
    )?;
    conn.execute(
        "UPDATE courses SET last_watched = NULL, updated_at = ?1 WHERE id = ?2",
        params![chrono_now(), course_id],
    )?;
    Ok(())
}

pub fn delete_course(conn: &Connection, course_id: i64) -> SqlResult<()> {
    // `resources` has no foreign key to cascade from, so clear it explicitly.
    conn.execute("DELETE FROM resources WHERE course_id = ?1", params![course_id])?;
    conn.execute("DELETE FROM courses WHERE id = ?1", params![course_id])?;
    Ok(())
}

// --- Notes ---

pub fn get_all_notes(conn: &Connection) -> SqlResult<Vec<NoteWithCourse>> {
    let mut stmt = conn.prepare(
        "SELECT n.id, n.course_id, n.lesson_id, n.lesson_title, n.content,
                n.created_at, n.updated_at, c.title, c.accent_color,
                COALESCE(l.video_path, '')
         FROM notes n
         JOIN courses c ON c.id = n.course_id
         LEFT JOIN lessons l ON l.id = n.lesson_id
         ORDER BY n.updated_at DESC",
    )?;

    let notes = stmt
        .query_map([], |row| {
            Ok(NoteWithCourse {
                id: row.get(0)?,
                course_id: row.get(1)?,
                lesson_id: row.get(2)?,
                lesson_title: row.get(3)?,
                content: row.get(4)?,
                created_at: row.get(5)?,
                updated_at: row.get(6)?,
                course_title: row.get(7)?,
                accent_color: row.get(8)?,
                video_path: row.get(9)?,
            })
        })?
        .collect::<SqlResult<Vec<_>>>()?;

    Ok(notes)
}

pub fn get_course_notes(conn: &Connection, course_id: i64) -> SqlResult<Vec<Note>> {
    let mut stmt = conn.prepare(
        "SELECT id, course_id, lesson_id, lesson_title, content, created_at, updated_at
         FROM notes WHERE course_id = ?1 ORDER BY created_at DESC",
    )?;

    let notes = stmt
        .query_map(params![course_id], |row| {
            Ok(Note {
                id: row.get(0)?,
                course_id: row.get(1)?,
                lesson_id: row.get(2)?,
                lesson_title: row.get(3)?,
                content: row.get(4)?,
                created_at: row.get(5)?,
                updated_at: row.get(6)?,
            })
        })?
        .collect::<SqlResult<Vec<_>>>()?;

    Ok(notes)
}

pub fn add_note(
    conn: &Connection,
    course_id: i64,
    lesson_id: i64,
    lesson_title: &str,
    content: &str,
) -> SqlResult<Note> {
    let now = chrono_now();
    conn.execute(
        "INSERT INTO notes (course_id, lesson_id, lesson_title, content, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![course_id, lesson_id, lesson_title, content, now, now],
    )?;

    let id = conn.last_insert_rowid();
    Ok(Note {
        id,
        course_id,
        lesson_id,
        lesson_title: lesson_title.to_string(),
        content: content.to_string(),
        created_at: now.clone(),
        updated_at: now,
    })
}

pub fn update_note(conn: &Connection, note_id: i64, content: &str) -> SqlResult<()> {
    let now = chrono_now();
    conn.execute(
        "UPDATE notes SET content = ?1, updated_at = ?2 WHERE id = ?3",
        params![content, now, note_id],
    )?;
    Ok(())
}

pub fn delete_note(conn: &Connection, note_id: i64) -> SqlResult<()> {
    conn.execute("DELETE FROM notes WHERE id = ?1", params![note_id])?;
    Ok(())
}

pub fn save_lesson_position(conn: &Connection, lesson_id: i64, position: f64) -> SqlResult<()> {
    conn.execute(
        "UPDATE lessons SET last_position = ?1 WHERE id = ?2",
        params![position, lesson_id],
    )?;
    Ok(())
}

pub fn update_lesson_duration(conn: &Connection, lesson_id: i64, duration: i64) -> SqlResult<()> {
    conn.execute(
        "UPDATE lessons SET duration = ?1 WHERE id = ?2 AND duration != ?1",
        params![duration, lesson_id],
    )?;
    Ok(())
}

// --- Bookmarks ---

pub fn toggle_bookmark(conn: &Connection, course_id: i64) -> SqlResult<bool> {
    let exists: bool = conn.query_row(
        "SELECT COUNT(*) > 0 FROM bookmarks WHERE course_id = ?1",
        params![course_id],
        |row| row.get(0),
    )?;

    if exists {
        conn.execute(
            "DELETE FROM bookmarks WHERE course_id = ?1",
            params![course_id],
        )?;
        Ok(false)
    } else {
        conn.execute(
            "INSERT INTO bookmarks (course_id, created_at) VALUES (?1, ?2)",
            params![course_id, chrono_now()],
        )?;
        Ok(true)
    }
}

// --- Favorites ---

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct FavoriteLesson {
    pub id: i64,
    pub lesson_id: i64,
    pub lesson_title: String,
    pub duration: i64,
    pub completed: bool,
    pub last_position: f64,
    pub course_id: i64,
    pub course_title: String,
    pub accent_color: String,
    pub created_at: String,
}

pub fn get_all_favorites(conn: &Connection) -> SqlResult<Vec<FavoriteLesson>> {
    let mut stmt = conn.prepare(
        "SELECT f.id, l.id, l.title, l.duration, l.completed, l.last_position,
                c.id, c.title, c.accent_color, f.created_at
         FROM favorites f
         JOIN lessons l ON l.id = f.lesson_id
         JOIN sections s ON s.id = l.section_id
         JOIN courses c ON c.id = s.course_id
         ORDER BY f.created_at DESC",
    )?;

    let favorites = stmt
        .query_map([], |row| {
            Ok(FavoriteLesson {
                id: row.get(0)?,
                lesson_id: row.get(1)?,
                lesson_title: row.get(2)?,
                duration: row.get(3)?,
                completed: row.get::<_, i32>(4)? != 0,
                last_position: row.get(5)?,
                course_id: row.get(6)?,
                course_title: row.get(7)?,
                accent_color: row.get(8)?,
                created_at: row.get(9)?,
            })
        })?
        .collect::<SqlResult<Vec<_>>>()?;

    Ok(favorites)
}

pub fn get_bookmarked_courses(conn: &Connection) -> SqlResult<Vec<Course>> {
    let mut stmt = conn.prepare(
        "SELECT c.id, c.title, c.author, c.accent_color, c.category, c.folder_path,
                c.description, c.thumbnail_path, c.last_watched,
                (SELECT COUNT(*) FROM lessons l JOIN sections s ON l.section_id = s.id WHERE s.course_id = c.id) as total,
                (SELECT COUNT(*) FROM lessons l JOIN sections s ON l.section_id = s.id WHERE s.course_id = c.id AND l.completed = 1) as completed,
                c.series_id, s.name, c.course_key
         FROM courses c
         LEFT JOIN series s ON s.id = c.series_id
         JOIN bookmarks b ON b.course_id = c.id
         ORDER BY b.created_at DESC",
    )?;

    let courses = stmt
        .query_map([], |row| {
            let total: i64 = row.get(9)?;
            let completed: i64 = row.get(10)?;
            let status = if completed == 0 {
                "not-started"
            } else if completed >= total {
                "completed"
            } else {
                "in-progress"
            };

            Ok(Course {
                id: row.get(0)?,
                title: row.get(1)?,
                author: row.get(2)?,
                accent_color: row.get(3)?,
                category: row.get(4)?,
                folder_path: row.get(5)?,
                description: row.get(6)?,
                thumbnail_path: row.get(7)?,
                last_watched: row.get(8)?,
                total_lessons: total,
                completed_lessons: completed,
                status: status.to_string(),
                bookmarked: true,
                series_id: row.get(11)?,
                series_name: row.get(12)?,
                course_key: row.get(13)?,
            })
        })?
        .collect::<SqlResult<Vec<_>>>()?;

    Ok(courses)
}

pub fn toggle_favorite(conn: &Connection, lesson_id: i64) -> SqlResult<bool> {
    let exists: bool = conn.query_row(
        "SELECT COUNT(*) > 0 FROM favorites WHERE lesson_id = ?1",
        params![lesson_id],
        |row| row.get(0),
    )?;

    if exists {
        conn.execute(
            "DELETE FROM favorites WHERE lesson_id = ?1",
            params![lesson_id],
        )?;
        Ok(false)
    } else {
        conn.execute(
            "INSERT INTO favorites (lesson_id, created_at) VALUES (?1, ?2)",
            params![lesson_id, chrono_now()],
        )?;
        Ok(true)
    }
}

// --- Subtitles ---

pub fn get_lesson_subtitles(conn: &Connection, lesson_id: i64) -> SqlResult<Vec<Subtitle>> {
    let mut stmt = conn.prepare(
        "SELECT id, lesson_id, path, language FROM subtitles WHERE lesson_id = ?1",
    )?;

    let subs = stmt
        .query_map(params![lesson_id], |row| {
            Ok(Subtitle {
                id: row.get(0)?,
                lesson_id: row.get(1)?,
                path: row.get(2)?,
                language: row.get(3)?,
            })
        })?
        .collect::<SqlResult<Vec<_>>>()?;

    Ok(subs)
}

// --- Activity & Stats ---

fn record_activity(conn: &Connection) {
    let today = &chrono_now()[..10]; // "YYYY-MM-DD"
    let _ = conn.execute(
        "INSERT OR IGNORE INTO activity_log (date) VALUES (?1)",
        params![today],
    );
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DashboardStats {
    pub total_courses: i64,
    pub completed_courses: i64,
    pub in_progress_courses: i64,
    pub total_lessons: i64,
    pub completed_lessons: i64,
    pub total_watch_time_mins: i64,
    pub total_notes: i64,
    pub current_streak: i64,
    pub week_activity: Vec<bool>, // last 7 days, index 0 = 6 days ago, index 6 = today
    pub user_level: i64,          // 1-8 based on completed lessons
    pub lessons_to_next_level: i64, // 0 if max level
}

// Completed lessons needed to reach each level (index 0 = level 1).
// Keep in sync with LEVELS in src/lib/levels.ts and levelNames in progressCopy.ts.
const LEVEL_THRESHOLDS: [i64; 8] = [0, 10, 25, 50, 75, 100, 150, 500];

fn calculate_level(completed: i64) -> (i64, i64) {
    // Returns (level, lessons_to_next_level)
    let reached = LEVEL_THRESHOLDS.iter().filter(|&&t| completed >= t).count();
    let level = reached.max(1);
    let to_next = LEVEL_THRESHOLDS
        .get(level)
        .map_or(0, |&next| next - completed);
    (level as i64, to_next)
}

pub fn get_dashboard_stats(conn: &Connection) -> SqlResult<DashboardStats> {
    // Aggregate lesson stats in a single query
    let (total_lessons, completed_lessons, total_watch_time_mins): (i64, i64, i64) =
        conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(completed), 0), COALESCE(SUM(CASE WHEN completed = 1 THEN duration ELSE 0 END), 0) FROM lessons",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;

    let total_notes: i64 = conn.query_row("SELECT COUNT(*) FROM notes", [], |row| row.get(0))?;

    let total_courses: i64 =
        conn.query_row("SELECT COUNT(*) FROM courses", [], |row| row.get(0))?;

    let completed_courses: i64 = conn.query_row(
        "SELECT COUNT(*) FROM courses c WHERE
         (SELECT COUNT(*) FROM lessons l JOIN sections s ON l.section_id = s.id WHERE s.course_id = c.id) > 0
         AND (SELECT COUNT(*) FROM lessons l JOIN sections s ON l.section_id = s.id WHERE s.course_id = c.id AND l.completed = 0) = 0",
        [],
        |row| row.get(0),
    )?;

    let in_progress_courses: i64 = conn.query_row(
        "SELECT COUNT(*) FROM courses c WHERE
         (SELECT COUNT(*) FROM lessons l JOIN sections s ON l.section_id = s.id WHERE s.course_id = c.id AND l.completed = 1) > 0
         AND (SELECT COUNT(*) FROM lessons l JOIN sections s ON l.section_id = s.id WHERE s.course_id = c.id AND l.completed = 0) > 0",
        [],
        |row| row.get(0),
    )?;

    // Current streak: count consecutive days from today backwards in activity_log
    let today = &chrono_now()[..10];
    let mut streak: i64 = 0;

    // Get all activity dates in descending order
    let mut stmt = conn.prepare(
        "SELECT date FROM activity_log ORDER BY date DESC",
    )?;
    let dates: Vec<String> = stmt
        .query_map([], |row| row.get(0))?
        .filter_map(|r| r.ok())
        .collect();

    if !dates.is_empty() {
        // Parse today's date
        let today_days = date_to_days(today);
        let mut expected_days = today_days;

        for date_str in &dates {
            let d = date_to_days(date_str);
            if d == expected_days {
                streak += 1;
                expected_days -= 1;
            } else if d < expected_days {
                break;
            }
        }
    }

    // Week activity: fetch all active dates in the last 7 days in one query
    let today_days = date_to_days(today);
    let week_start = days_to_date(today_days - 6);
    let mut week_stmt = conn.prepare(
        "SELECT date FROM activity_log WHERE date >= ?1 AND date <= ?2",
    )?;
    let active_dates: std::collections::HashSet<String> = week_stmt
        .query_map(params![week_start, today], |row| row.get(0))?
        .filter_map(|r| r.ok())
        .collect();
    let mut week_activity = vec![false; 7];
    for i in 0..7usize {
        let target_date = days_to_date(today_days - (6 - i as i64));
        week_activity[i] = active_dates.contains(&target_date);
    }

    let (user_level, lessons_to_next_level) = calculate_level(completed_lessons);

    Ok(DashboardStats {
        total_courses,
        completed_courses,
        in_progress_courses,
        total_lessons,
        completed_lessons,
        total_watch_time_mins,
        total_notes,
        current_streak: streak,
        week_activity,
        user_level,
        lessons_to_next_level,
    })
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CourseProgress {
    pub id: i64,
    pub title: String,
    pub accent_color: String,
    pub category: String,
    pub total_lessons: i64,
    pub completed_lessons: i64,
    pub total_duration_mins: i64,
    pub completed_duration_mins: i64,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ActivityDay {
    pub date: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CategoryBreakdown {
    pub category: String,
    pub count: i64,
    pub completed: i64,
    pub total_lessons: i64,
    pub completed_lessons: i64,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ProgressData {
    pub stats: DashboardStats,
    pub courses: Vec<CourseProgress>,
    pub activity_days: Vec<ActivityDay>,
    pub categories: Vec<CategoryBreakdown>,
    pub longest_streak: i64,
}

pub fn get_progress_data(conn: &Connection) -> SqlResult<ProgressData> {
    let stats = get_dashboard_stats(conn)?;

    // Per-course progress
    let mut stmt = conn.prepare(
        "SELECT c.id, c.title, c.accent_color, c.category,
                (SELECT COUNT(*) FROM lessons l JOIN sections s ON l.section_id = s.id WHERE s.course_id = c.id) as total,
                (SELECT COUNT(*) FROM lessons l JOIN sections s ON l.section_id = s.id WHERE s.course_id = c.id AND l.completed = 1) as completed,
                (SELECT COALESCE(SUM(l.duration), 0) FROM lessons l JOIN sections s ON l.section_id = s.id WHERE s.course_id = c.id) as total_dur,
                (SELECT COALESCE(SUM(l.duration), 0) FROM lessons l JOIN sections s ON l.section_id = s.id WHERE s.course_id = c.id AND l.completed = 1) as comp_dur
         FROM courses c ORDER BY c.title",
    )?;
    let courses: Vec<CourseProgress> = stmt
        .query_map([], |row| {
            Ok(CourseProgress {
                id: row.get(0)?,
                title: row.get(1)?,
                accent_color: row.get(2)?,
                category: row.get(3)?,
                total_lessons: row.get(4)?,
                completed_lessons: row.get(5)?,
                total_duration_mins: row.get(6)?,
                completed_duration_mins: row.get(7)?,
            })
        })?
        .collect::<SqlResult<Vec<_>>>()?;

    // Activity history (all dates)
    let mut stmt = conn.prepare("SELECT date FROM activity_log ORDER BY date")?;
    let activity_days: Vec<ActivityDay> = stmt
        .query_map([], |row| {
            Ok(ActivityDay { date: row.get(0)? })
        })?
        .collect::<SqlResult<Vec<_>>>()?;

    // Category breakdown — single query using GROUP BY
    let mut cat_stmt = conn.prepare(
        "SELECT c.category,
                COUNT(DISTINCT c.id) as course_count,
                COALESCE(SUM(CASE WHEN l.id IS NOT NULL THEN 1 ELSE 0 END), 0) as total_lessons,
                COALESCE(SUM(CASE WHEN l.completed = 1 THEN 1 ELSE 0 END), 0) as completed_lessons
         FROM courses c
         LEFT JOIN sections s ON s.course_id = c.id
         LEFT JOIN lessons l ON l.section_id = s.id
         GROUP BY c.category
         ORDER BY COUNT(DISTINCT c.id) DESC",
    )?;
    let cat_rows: Vec<(String, i64, i64, i64)> = cat_stmt
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))?
        .collect::<SqlResult<Vec<_>>>()?;

    // Count completed courses per category in one additional query
    let mut comp_stmt = conn.prepare(
        "SELECT c.category, COUNT(*) FROM courses c
         WHERE (SELECT COUNT(*) FROM lessons l JOIN sections s ON l.section_id = s.id WHERE s.course_id = c.id) > 0
           AND (SELECT COUNT(*) FROM lessons l JOIN sections s ON l.section_id = s.id WHERE s.course_id = c.id AND l.completed = 0) = 0
         GROUP BY c.category",
    )?;
    let completed_per_cat: std::collections::HashMap<String, i64> = comp_stmt
        .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)))?
        .filter_map(|r| r.ok())
        .collect();

    let categories: Vec<CategoryBreakdown> = cat_rows
        .into_iter()
        .map(|(cat, count, total_lessons, completed_lessons)| {
            let completed = completed_per_cat.get(&cat).copied().unwrap_or(0);
            CategoryBreakdown {
                category: cat,
                count,
                completed,
                total_lessons,
                completed_lessons,
            }
        })
        .collect();

    // Longest streak
    let mut longest_streak: i64 = 0;
    let mut current_run: i64 = 0;
    let mut prev_days: Option<i64> = None;
    let mut streak_stmt = conn.prepare("SELECT date FROM activity_log ORDER BY date")?;
    let dates: Vec<String> = streak_stmt
        .query_map([], |row| row.get(0))?
        .filter_map(|r| r.ok())
        .collect();
    for d in &dates {
        let day = date_to_days(d);
        match prev_days {
            Some(p) if day == p + 1 => current_run += 1,
            _ => current_run = 1,
        }
        if current_run > longest_streak {
            longest_streak = current_run;
        }
        prev_days = Some(day);
    }

    Ok(ProgressData {
        stats,
        courses,
        activity_days,
        categories,
        longest_streak,
    })
}

// --- Custom Categories ---

pub fn get_custom_categories(conn: &Connection) -> SqlResult<Vec<String>> {
    let mut stmt = conn.prepare("SELECT name FROM custom_categories ORDER BY name")?;
    let names = stmt
        .query_map([], |row| row.get(0))?
        .collect::<SqlResult<Vec<String>>>()?;
    Ok(names)
}

pub fn add_custom_category(conn: &Connection, name: &str) -> SqlResult<()> {
    conn.execute(
        "INSERT OR IGNORE INTO custom_categories (name) VALUES (?1)",
        params![name],
    )?;
    Ok(())
}

pub fn delete_custom_category(conn: &Connection, name: &str) -> SqlResult<()> {
    conn.execute(
        "DELETE FROM custom_categories WHERE name = ?1",
        params![name],
    )?;
    Ok(())
}

// --- Series (grouping of courses, e.g. Tia / 方方土 / 华尔街学堂) ---

pub fn get_series(conn: &Connection) -> SqlResult<Vec<Series>> {
    let mut stmt = conn.prepare(
        "SELECT s.id, s.name, s.description, s.accent_color, s.sort_order,
                COUNT(c.id) AS course_count
         FROM series s
         LEFT JOIN courses c ON c.series_id = s.id
         GROUP BY s.id
         ORDER BY s.sort_order ASC, s.name ASC",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Series {
                id: r.get(0)?,
                name: r.get(1)?,
                description: r.get(2)?,
                accent_color: r.get(3)?,
                sort_order: r.get(4)?,
                course_count: r.get(5)?,
                completed_count: 0,
            })
        })?
        .collect::<SqlResult<Vec<_>>>()?;
    // The correlated completed count in the GROUP BY join is not reliable; compute per series.
    let mut out = Vec::new();
    for mut s in rows {
        s.completed_count = conn.query_row(
            "SELECT COUNT(*) FROM lessons l
             JOIN sections sec ON l.section_id = sec.id
             JOIN courses c ON c.id = sec.course_id
             WHERE c.series_id = ?1 AND l.completed = 1",
            params![s.id],
            |r| r.get(0),
        )?;
        out.push(s);
    }
    Ok(out)
}

pub fn create_series(
    conn: &Connection,
    name: &str,
    description: Option<String>,
    accent_color: &str,
) -> SqlResult<i64> {
    let now = chrono_now();
    let order: i64 = conn.query_row(
        "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM series",
        [],
        |r| r.get(0),
    )?;
    conn.execute(
        "INSERT INTO series (name, description, accent_color, sort_order, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(name) DO UPDATE SET name = excluded.name",
        params![name.trim(), description, accent_color, order, now],
    )?;
    conn.query_row("SELECT id FROM series WHERE name = ?1", params![name.trim()], |r| r.get(0))
}

pub fn update_series(
    conn: &Connection,
    id: i64,
    name: &str,
    description: Option<String>,
    accent_color: &str,
) -> SqlResult<()> {
    conn.execute(
        "UPDATE series SET name=?1, description=?2, accent_color=?3 WHERE id=?4",
        params![name.trim(), description, accent_color, id],
    )?;
    Ok(())
}

pub fn delete_series(conn: &Connection, id: i64) -> SqlResult<()> {
    conn.execute("UPDATE courses SET series_id = NULL WHERE series_id = ?1", params![id])?;
    conn.execute("DELETE FROM series WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn assign_course_series(
    conn: &Connection,
    course_id: i64,
    series_id: Option<i64>,
) -> SqlResult<()> {
    conn.execute(
        "UPDATE courses SET series_id = ?1, updated_at = ?2 WHERE id = ?3",
        params![series_id, chrono_now(), course_id],
    )?;
    Ok(())
}

// --- Helpers ---

fn chrono_now() -> String {
    // Simple ISO 8601 timestamp without external crate
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or(std::time::Duration::ZERO)
        .as_secs();

    // Format as ISO 8601 manually
    let secs_per_day = 86400u64;
    let days = now / secs_per_day;
    let time_of_day = now % secs_per_day;

    let hours = time_of_day / 3600;
    let minutes = (time_of_day % 3600) / 60;
    let seconds = time_of_day % 60;

    // Days since epoch to date (simplified)
    let mut y = 1970i64;
    let mut remaining_days = days as i64;

    loop {
        let days_in_year = if is_leap(y) { 366 } else { 365 };
        if remaining_days < days_in_year {
            break;
        }
        remaining_days -= days_in_year;
        y += 1;
    }

    let month_days = if is_leap(y) {
        [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    } else {
        [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    };

    let mut m = 0usize;
    for (i, &d) in month_days.iter().enumerate() {
        if remaining_days < d {
            m = i;
            break;
        }
        remaining_days -= d;
    }

    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        y,
        m + 1,
        remaining_days + 1,
        hours,
        minutes,
        seconds
    )
}

fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

/// Convert "YYYY-MM-DD" to days since epoch (for streak calculation)
fn date_to_days(date: &str) -> i64 {
    let parts: Vec<&str> = date.split('-').collect();
    if parts.len() != 3 {
        return 0;
    }
    let y: i64 = parts[0].parse().unwrap_or(1970);
    let m: usize = parts[1].parse().unwrap_or(1);
    let d: i64 = parts[2].parse().unwrap_or(1);

    let mut days: i64 = 0;
    for year in 1970..y {
        days += if is_leap(year) { 366 } else { 365 };
    }
    let month_days = if is_leap(y) {
        [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    } else {
        [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    };
    for i in 0..(m.saturating_sub(1)) {
        days += month_days[i] as i64;
    }
    days += d - 1;
    days
}

/// Convert days since epoch back to "YYYY-MM-DD"
fn days_to_date(mut days: i64) -> String {
    let mut y = 1970i64;
    loop {
        let dy = if is_leap(y) { 366 } else { 365 };
        if days < dy {
            break;
        }
        days -= dy;
        y += 1;
    }
    let month_days = if is_leap(y) {
        [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    } else {
        [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    };
    let mut m = 0usize;
    for (i, &md) in month_days.iter().enumerate() {
        if days < md as i64 {
            m = i;
            break;
        }
        days -= md as i64;
    }
    format!("{:04}-{:02}-{:02}", y, m + 1, days + 1)
}

// --- Data management ---

pub fn delete_all_data(conn: &Connection) -> SqlResult<()> {
    conn.execute_batch(
        "
        DELETE FROM notes;
        DELETE FROM subtitles;
        DELETE FROM resources;
        DELETE FROM favorites;
        DELETE FROM bookmarks;
        DELETE FROM lessons;
        DELETE FROM sections;
        DELETE FROM courses;
        DELETE FROM activity_log;
        DELETE FROM settings;
        ",
    )?;
    Ok(())
}

// --- Settings ---

pub fn get_all_settings(conn: &Connection) -> SqlResult<Vec<(String, String)>> {
    let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
    let rows = stmt.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    rows.collect()
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> SqlResult<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

pub fn get_setting(conn: &Connection, key: &str) -> SqlResult<Option<String>> {
    let mut stmt = conn.prepare("SELECT value FROM settings WHERE key = ?1")?;
    let mut rows = stmt.query(params![key])?;
    Ok(rows.next()?.map(|r| r.get(0)).transpose()?)
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct LibraryStats {
    pub total_courses: i64,
    pub total_sections: i64,
    pub total_lessons: i64,
    pub total_notes: i64,
    pub total_bookmarks: i64,
    pub total_favorites: i64,
    pub db_path: String,
}

pub fn get_library_stats(conn: &Connection, db_path: &str) -> SqlResult<LibraryStats> {
    let (total_courses, total_sections, total_lessons, total_notes, total_bookmarks, total_favorites): (i64, i64, i64, i64, i64, i64) =
        conn.query_row(
            "SELECT
                (SELECT COUNT(*) FROM courses),
                (SELECT COUNT(*) FROM sections),
                (SELECT COUNT(*) FROM lessons),
                (SELECT COUNT(*) FROM notes),
                (SELECT COUNT(*) FROM bookmarks),
                (SELECT COUNT(*) FROM favorites)",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )?;
    Ok(LibraryStats {
        total_courses,
        total_sections,
        total_lessons,
        total_notes,
        total_bookmarks,
        total_favorites,
        db_path: db_path.to_string(),
    })
}

pub fn search_content(conn: &Connection, query: &str) -> SqlResult<Vec<SearchResult>> {
    let pattern = format!("%{}%", query.to_lowercase());
    let mut results: Vec<SearchResult> = Vec::new();

    // Search courses
    let mut stmt = conn.prepare(
        "SELECT id, title, accent_color FROM courses
         WHERE LOWER(title) LIKE ?1
         ORDER BY updated_at DESC
         LIMIT 5",
    )?;
    let course_rows = stmt.query_map(params![pattern], |row| {
        Ok(SearchResult {
            kind: "course".to_string(),
            course_id: row.get(0)?,
            course_title: row.get(1)?,
            accent_color: row.get(2)?,
            lesson_id: None,
            lesson_title: None,
        })
    })?;
    for r in course_rows {
        results.push(r?);
    }

    // Search lessons
    let mut stmt = conn.prepare(
        "SELECT l.id, l.title, s.course_id, c.title, c.accent_color
         FROM lessons l
         JOIN sections s ON l.section_id = s.id
         JOIN courses c ON s.course_id = c.id
         WHERE LOWER(l.title) LIKE ?1
         ORDER BY c.updated_at DESC
         LIMIT 10",
    )?;
    let lesson_rows = stmt.query_map(params![pattern], |row| {
        Ok(SearchResult {
            kind: "lesson".to_string(),
            lesson_id: Some(row.get(0)?),
            lesson_title: Some(row.get(1)?),
            course_id: row.get(2)?,
            course_title: row.get(3)?,
            accent_color: row.get(4)?,
        })
    })?;
    for r in lesson_rows {
        results.push(r?);
    }

    Ok(results)
}

// =====================================================================
// Saved servers (SFTP / WebDAV / S3)
//
// Only non-secret configuration lives here. Passwords, private keys and S3
// secret keys are stored in the OS keychain by `crate::remote`, keyed by `id`.
// =====================================================================

fn server_from_row(row: &rusqlite::Row<'_>) -> SqlResult<crate::remote::ServerConfig> {
    let kind: String = row.get(2)?;
    Ok(crate::remote::ServerConfig {
        id: row.get(0)?,
        name: row.get(1)?,
        // A row with an unrecognised kind would be from a newer version of the
        // app; fall back rather than failing the whole listing.
        kind: crate::remote::ServerKind::parse(&kind)
            .unwrap_or(crate::remote::ServerKind::Sftp),
        host: row.get(3)?,
        port: row.get::<_, i64>(4)? as u16,
        username: row.get(5)?,
        base_path: row.get(6)?,
        bucket: row.get(7)?,
        region: row.get(8)?,
        path_style: row.get::<_, i64>(9)? != 0,
        host_fingerprint: row.get(10)?,
    })
}

const SERVER_COLUMNS: &str =
    "id, name, kind, host, port, username, base_path, bucket, region, path_style, host_fingerprint";

pub fn get_servers(conn: &Connection) -> SqlResult<Vec<crate::remote::ServerConfig>> {
    let sql = format!("SELECT {SERVER_COLUMNS} FROM servers ORDER BY name COLLATE NOCASE");
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([], server_from_row)?;
    rows.collect()
}

pub fn upsert_server(conn: &Connection, config: &crate::remote::ServerConfig) -> SqlResult<()> {
    conn.execute(
        "INSERT INTO servers (id, name, kind, host, port, username, base_path, bucket, region, path_style, host_fingerprint, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
         ON CONFLICT(id) DO UPDATE SET
            name = excluded.name,
            kind = excluded.kind,
            host = excluded.host,
            port = excluded.port,
            username = excluded.username,
            base_path = excluded.base_path,
            bucket = excluded.bucket,
            region = excluded.region,
            path_style = excluded.path_style",
        params![
            config.id,
            config.name,
            config.kind.as_str(),
            config.host,
            config.port as i64,
            config.username,
            config.base_path,
            config.bucket,
            config.region,
            config.path_style as i64,
            config.host_fingerprint,
            chrono_now(),
        ],
    )?;
    Ok(())
}

pub fn delete_server(conn: &Connection, id: &str) -> SqlResult<()> {
    conn.execute("DELETE FROM servers WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn set_server_fingerprint(conn: &Connection, id: &str, fingerprint: &str) -> SqlResult<()> {
    conn.execute(
        "UPDATE servers SET host_fingerprint = ?2 WHERE id = ?1",
        params![id, fingerprint],
    )?;
    Ok(())
}

/// How many courses were imported from a given server — shown before removing
/// it, since those courses stop playing once the connection is gone.
pub fn count_courses_for_server(conn: &Connection, id: &str) -> SqlResult<i64> {
    let pattern = format!("{}{}:%", crate::remote::URI_PREFIX, id);
    conn.query_row(
        "SELECT COUNT(*) FROM courses WHERE folder_path LIKE ?1",
        params![pattern],
        |row| row.get(0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::{
        Confidence, ParsedCourse, ParsedLesson, ParsedResource, ParsedSection, ResourceType,
    };

    fn temp_db() -> (Connection, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("ckourse-test-{}", uuid::Uuid::new_v4()));
        let conn = init_db(&dir).expect("init db");
        (conn, dir)
    }

    fn pdf(title: &str, path: &str) -> ParsedResource {
        ParsedResource {
            title: title.to_string(),
            path: path.to_string(),
            resource_type: ResourceType::Pdf,
        }
    }

    #[test]
    fn course_detail_includes_lesson_resources_with_their_lesson() {
        let (mut conn, dir) = temp_db();
        let parsed = ParsedCourse {
            title: "Course".into(),
            description: None,
            thumbnail_path: None,
            sections: vec![ParsedSection {
                title: "Section".into(),
                order: 0,
                lessons: vec![ParsedLesson {
                    title: "Lesson".into(),
                    order: 0,
                    video_path: "/c/01.mp4".into(),
                    duration_secs: 60,
                    subtitles: vec![],
                    resources: vec![pdf("Slides", "/c/01.pdf")],
                }],
            }],
            resources: vec![pdf("Handbook", "/c/handbook.pdf")],
            confidence: Confidence::High,
            confidence_reasons: vec![],
            total_video_count: 1,
            folder_path: "/c".into(),
        };
        let input = SaveCourseInput {
            title: "Course".into(),
            author: String::new(),
            accent_color: "#000000".into(),
            category: "other".into(),
        };
        let course_id = save_parsed_course(&conn, &parsed, &input).unwrap();
        let detail = get_course_detail(&conn, course_id).unwrap().unwrap();
        let lesson_id = detail.sections[0].lessons[0].id;

        assert_eq!(detail.resources.len(), 2);
        // Course-level resources come first.
        assert_eq!(detail.resources[0].title, "Handbook");
        assert_eq!(detail.resources[0].lesson_id, None);
        assert_eq!(detail.resources[1].title, "Slides");
        assert_eq!(detail.resources[1].lesson_id, Some(lesson_id));

        let slides_id = detail.resources[1].id;
        assert_eq!(
            get_resource_path(&conn, slides_id).unwrap().as_deref(),
            Some("/c/01.pdf")
        );
        assert_eq!(get_resource_path(&conn, 9_999).unwrap(), None);

        let deck = ParsedResource {
            title: "课件.pptx".into(),
            path: "/c/课件.pptx".into(),
            resource_type: ResourceType::Document,
        };
        let attachments = std::slice::from_ref(&deck);
        assert!(add_resources(&mut conn, course_id, Some(9_999), attachments).is_err());
        assert_eq!(add_resources(&mut conn, course_id, Some(lesson_id), attachments).unwrap(), 1);
        assert_eq!(add_resources(&mut conn, course_id, Some(lesson_id), attachments).unwrap(), 0);
        assert_eq!(add_resources(&mut conn, course_id, None, attachments).unwrap(), 1);

        let detail = get_course_detail(&conn, course_id).unwrap().unwrap();
        let attached: Vec<_> = detail.resources.iter().filter(|r| r.path == deck.path).collect();
        assert_eq!(attached.len(), 2);
        assert_eq!(attached[0].lesson_id, None);
        assert_eq!(attached[1].lesson_id, Some(lesson_id));
        assert_eq!(attached[1].resource_type, "document");

        delete_course(&conn, course_id).unwrap();
        let left: i64 = conn
            .query_row("SELECT COUNT(*) FROM resources", [], |row| row.get(0))
            .unwrap();
        assert_eq!(left, 0, "deleting a course removes its resources");

        drop(conn);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn level_boundaries() {
        // thresholds: 0, 10, 25, 50, 75, 100, 150, 500
        assert_eq!(calculate_level(0), (1, 10));
        assert_eq!(calculate_level(9), (1, 1));
        assert_eq!(calculate_level(10), (2, 15));
        assert_eq!(calculate_level(24), (2, 1));
        assert_eq!(calculate_level(25), (3, 25));
        assert_eq!(calculate_level(49), (3, 1));
        assert_eq!(calculate_level(50), (4, 25));
        assert_eq!(calculate_level(74), (4, 1));
        assert_eq!(calculate_level(75), (5, 25));
        assert_eq!(calculate_level(99), (5, 1));
        assert_eq!(calculate_level(100), (6, 50));
        assert_eq!(calculate_level(149), (6, 1));
        assert_eq!(calculate_level(150), (7, 350));
        assert_eq!(calculate_level(499), (7, 1));
        assert_eq!(calculate_level(500), (8, 0));
        assert_eq!(calculate_level(3000), (8, 0));
    }

    #[test]
    fn migration_backfills_series_keys_and_media() {
        let (conn, dir) = temp_db();
        let now = chrono_now();
        conn.execute(
            "INSERT INTO courses (title, author, accent_color, category, folder_path, source_type, created_at, updated_at)
             VALUES ('突破专题','方方土','#fff','方方土','/x/方方土视频课/突破专题','local',?1,?1)",
            params![now],
        ).unwrap();
        let cid = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO sections (course_id, title, sort_order) VALUES (?1,'S',0)",
            params![cid],
        ).unwrap();
        let sid = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO lessons (section_id, title, video_path, sort_order, duration)
             VALUES (?1,'假突破','/x/方方土视频课/突破专题/01 [152osf_ULas].mp4',0,60)",
            params![sid],
        ).unwrap();

        conn.execute("DELETE FROM settings WHERE key='decouple_v1_done'", []).unwrap();
        migrate_decouple(&conn, &dir).unwrap();

        let series_count: i64 = conn.query_row("SELECT COUNT(*) FROM series WHERE name='方方土'", [], |r| r.get(0)).unwrap();
        assert_eq!(series_count, 1);
        let ckey: String = conn.query_row("SELECT course_key FROM courses WHERE id=?1", params![cid], |r| r.get(0)).unwrap();
        assert!(ckey.contains("突破专题"));
        let rkey: String = conn.query_row("SELECT resource_key FROM lessons WHERE section_id=?1", params![sid], |r| r.get(0)).unwrap();
        assert_eq!(rkey, "yt:152osf_ULas");
        let media: i64 = conn.query_row("SELECT COUNT(*) FROM media_assets", [], |r| r.get(0)).unwrap();
        assert_eq!(media, 1);
        drop(conn);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn reimport_keeps_progress_and_rebinds_media() {
        let (conn, dir) = temp_db();
        let mk = |root: &str| ParsedCourse {
            title: "突破专题".into(),
            description: None,
            thumbnail_path: None,
            folder_path: format!("{root}/方方土视频课/突破专题"),
            resources: vec![],
            confidence: Confidence::High,
            confidence_reasons: vec![],
            total_video_count: 1,
            sections: vec![ParsedSection {
                title: "S".into(),
                order: 0,
                lessons: vec![ParsedLesson {
                    title: "假突破".into(),
                    order: 0,
                    video_path: format!("{root}/方方土视频课/突破专题/01 [152osf_ULas].mp4"),
                    duration_secs: 120,
                    subtitles: vec![],
                    resources: vec![],
                }],
            }],
        };
        let cfg = SaveCourseInput {
            title: "突破专题".into(),
            author: "方方土".into(),
            accent_color: "#123456".into(),
            category: "方方土".into(),
        };

        let id1 = save_parsed_course(&conn, &mk("/a"), &cfg).unwrap();
        let detail1 = get_course_detail(&conn, id1).unwrap().unwrap();
        let lid = detail1.sections[0].lessons[0].id;
        toggle_lesson_completed(&conn, lid).unwrap();
        save_lesson_position(&conn, lid, 733.0).unwrap();

        let id2 = save_parsed_course(&conn, &mk("/b"), &cfg).unwrap();
        assert_eq!(id1, id2, "same stable course key reuses the course row");
        let detail2 = get_course_detail(&conn, id2).unwrap().unwrap();
        let lesson = &detail2.sections[0].lessons[0];
        assert_eq!(lesson.id, lid, "lesson row reused");
        assert!(lesson.completed, "completion preserved");
        assert!((lesson.last_position - 733.0).abs() < 0.1, "position preserved");
        assert!(lesson.video_path.starts_with("/b/"), "media rebound to new path");
        drop(conn);
        let _ = std::fs::remove_dir_all(dir);
    }
}
