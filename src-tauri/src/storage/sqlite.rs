use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::error::AppError;
use crate::project::model::{
    Annotation, AnnotationKind, AnnotationPriority, AnnotationStatus, Category, MediaAsset,
    Project, Rational, PROJECT_SCHEMA_VERSION,
};

pub const DB_SCHEMA_VERSION: i64 = 1;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS project (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    schema_version INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS media_asset (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES project(id) ON DELETE CASCADE,
    source_path TEXT NOT NULL,
    filename TEXT NOT NULL,
    duration_seconds REAL,
    width INTEGER,
    height INTEGER,
    video_codec TEXT,
    pixel_format TEXT,
    nominal_frame_rate_num INTEGER,
    nominal_frame_rate_den INTEGER,
    average_frame_rate_num INTEGER,
    average_frame_rate_den INTEGER,
    time_base_num INTEGER,
    time_base_den INTEGER,
    stream_start_time REAL,
    declared_frame_count INTEGER,
    indexed_frame_count INTEGER,
    is_variable_frame_rate INTEGER,
    media_fingerprint TEXT,
    indexing_status TEXT NOT NULL,
    rotation_degrees INTEGER NOT NULL,
    has_audio INTEGER NOT NULL,
    audio_codec TEXT,
    warnings TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS category (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES project(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    color TEXT NOT NULL,
    sort_order INTEGER NOT NULL,
    is_default INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS annotation (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES project(id) ON DELETE CASCADE,
    media_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    start_frame_index INTEGER NOT NULL,
    end_frame_index INTEGER NOT NULL,
    start_pts TEXT NOT NULL,
    end_pts TEXT NOT NULL,
    category_id TEXT NOT NULL,
    comment TEXT NOT NULL,
    status TEXT NOT NULL,
    priority TEXT,
    screenshot_path TEXT,
    screenshot_frame_index INTEGER,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS annotation_by_project_start
    ON annotation (project_id, start_frame_index);

CREATE INDEX IF NOT EXISTS annotation_by_media
    ON annotation (media_id);

CREATE INDEX IF NOT EXISTS category_by_project_order
    ON category (project_id, sort_order);
";

pub fn open(path: &Path) -> Result<Connection, AppError> {
    let connection = Connection::open(path).map_err(database_error)?;

    connection
        .execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")
        .map_err(database_error)?;
    connection
        .busy_timeout(std::time::Duration::from_secs(5))
        .map_err(database_error)?;
    migrate(&connection)?;

    Ok(connection)
}

pub fn load(path: &Path) -> Result<Project, AppError> {
    if !path.exists() {
        return Err(AppError::ProjectNotFound(
            path.to_string_lossy().to_string(),
        ));
    }

    let connection = open(path)?;
    let project = read_project(&connection)?
        .ok_or_else(|| AppError::ProjectNotFound(path.to_string_lossy().to_string()))?;

    Ok(project)
}

pub fn save(path: &Path, project: &Project) -> Result<(), AppError> {
    if let Some(parent) = path.parent() {
        crate::storage::ensure_dir(parent)?;
    }

    replace_unusable_file(path)?;

    let mut connection = open(path)?;
    let transaction = connection.transaction().map_err(database_error)?;

    transaction
        .execute(
            "INSERT INTO project (id, name, created_at, updated_at, schema_version)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET
                 name = excluded.name,
                 created_at = excluded.created_at,
                 updated_at = excluded.updated_at,
                 schema_version = excluded.schema_version",
            params![
                project.id,
                project.name,
                project.created_at,
                project.updated_at,
                project.schema_version
            ],
        )
        .map_err(database_error)?;

    transaction
        .execute(
            "DELETE FROM media_asset WHERE project_id = ?1",
            params![project.id],
        )
        .map_err(database_error)?;
    transaction
        .execute(
            "DELETE FROM category WHERE project_id = ?1",
            params![project.id],
        )
        .map_err(database_error)?;
    transaction
        .execute(
            "DELETE FROM annotation WHERE project_id = ?1",
            params![project.id],
        )
        .map_err(database_error)?;

    if let Some(media) = project.media.as_ref() {
        write_media(&transaction, media)?;
    }

    for category in &project.categories {
        transaction
            .execute(
                "INSERT INTO category (id, project_id, name, color, sort_order, is_default)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    category.id,
                    project.id,
                    category.name,
                    category.color,
                    category.sort_order,
                    category.is_default
                ],
            )
            .map_err(database_error)?;
    }

    for annotation in &project.annotations {
        transaction
            .execute(
                "INSERT INTO annotation (
                    id, project_id, media_id, kind, start_frame_index, end_frame_index,
                    start_pts, end_pts, category_id, comment, status, priority,
                    screenshot_path, screenshot_frame_index, created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
                params![
                    annotation.id,
                    annotation.project_id,
                    annotation.media_id,
                    enum_text(&annotation.kind)?,
                    annotation.start_frame_index,
                    annotation.end_frame_index,
                    annotation.start_pts,
                    annotation.end_pts,
                    annotation.category_id,
                    annotation.comment,
                    enum_text(&annotation.status)?,
                    annotation
                        .priority
                        .as_ref()
                        .map(enum_text)
                        .transpose()?,
                    annotation.screenshot_path,
                    annotation.screenshot_frame_index,
                    annotation.created_at,
                    annotation.updated_at
                ],
            )
            .map_err(database_error)?;
    }

    transaction.commit().map_err(database_error)?;

    Ok(())
}

fn replace_unusable_file(path: &Path) -> Result<(), AppError> {
    if !path.exists() {
        return Ok(());
    }

    let usable = Connection::open(path)
        .and_then(|connection| {
            connection.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))
        })
        .is_ok();

    if usable {
        return Ok(());
    }

    std::fs::remove_file(path)?;

    for suffix in ["-wal", "-shm"] {
        let mut name = path.as_os_str().to_os_string();
        name.push(suffix);
        let sidecar = std::path::PathBuf::from(name);

        if sidecar.exists() {
            std::fs::remove_file(sidecar)?;
        }
    }

    Ok(())
}

pub fn looks_like_json(path: &Path) -> bool {
    match std::fs::read(path) {
        Ok(bytes) => bytes
            .iter()
            .find(|byte| !byte.is_ascii_whitespace())
            .map(|byte| *byte == b'{')
            .unwrap_or(false),
        Err(_) => false,
    }
}

fn migrate(connection: &Connection) -> Result<(), AppError> {
    let version: i64 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(database_error)?;

    if version > DB_SCHEMA_VERSION {
        return Err(AppError::UnsupportedSchemaVersion {
            found: version as u32,
            supported: DB_SCHEMA_VERSION as u32,
        });
    }

    if version < 1 {
        connection.execute_batch(SCHEMA).map_err(database_error)?;
        connection
            .pragma_update(None, "user_version", DB_SCHEMA_VERSION)
            .map_err(database_error)?;
    }

    Ok(())
}

fn read_project(connection: &Connection) -> Result<Option<Project>, AppError> {
    let header = connection
        .query_row(
            "SELECT id, name, created_at, updated_at, schema_version FROM project LIMIT 1",
            [],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, u32>(4)?,
                ))
            },
        )
        .optional()
        .map_err(database_error)?;

    let Some((id, name, created_at, updated_at, schema_version)) = header else {
        return Ok(None);
    };

    if schema_version > PROJECT_SCHEMA_VERSION {
        return Err(AppError::UnsupportedSchemaVersion {
            found: schema_version,
            supported: PROJECT_SCHEMA_VERSION,
        });
    }

    let media = read_media(connection, &id)?;
    let mut categories = read_categories(connection, &id)?;
    let mut annotations = read_annotations(connection, &id)?;

    categories.sort_by_key(|category| category.sort_order);
    annotations.sort_by_key(|annotation| (annotation.start_frame_index, annotation.end_frame_index));

    Ok(Some(Project {
        id,
        name,
        created_at,
        updated_at,
        schema_version,
        media,
        categories,
        annotations,
    }))
}

fn write_media(connection: &Connection, media: &MediaAsset) -> Result<(), AppError> {
    connection
        .execute(
            "INSERT INTO media_asset (
                id, project_id, source_path, filename, duration_seconds, width, height,
                video_codec, pixel_format, nominal_frame_rate_num, nominal_frame_rate_den,
                average_frame_rate_num, average_frame_rate_den, time_base_num, time_base_den,
                stream_start_time, declared_frame_count, indexed_frame_count,
                is_variable_frame_rate, media_fingerprint, indexing_status, rotation_degrees,
                has_audio, audio_codec, warnings
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25)",
            params![
                media.id,
                media.project_id,
                media.source_path,
                media.filename,
                media.duration_seconds,
                media.width,
                media.height,
                media.video_codec,
                media.pixel_format,
                media.nominal_frame_rate.map(|rate| rate.num),
                media.nominal_frame_rate.map(|rate| rate.den),
                media.average_frame_rate.map(|rate| rate.num),
                media.average_frame_rate.map(|rate| rate.den),
                media.time_base.map(|rate| rate.num),
                media.time_base.map(|rate| rate.den),
                media.stream_start_time,
                media.declared_frame_count.map(|value| value as i64),
                media.indexed_frame_count.map(|value| value as i64),
                media.is_variable_frame_rate,
                media.media_fingerprint,
                enum_text(&media.indexing_status)?,
                media.rotation_degrees,
                media.has_audio,
                media.audio_codec,
                serde_json::to_string(&media.warnings)?,
            ],
        )
        .map_err(database_error)?;

    Ok(())
}

fn read_media(connection: &Connection, project_id: &str) -> Result<Option<MediaAsset>, AppError> {
    let record = connection
        .query_row(
            "SELECT id, project_id, source_path, filename, duration_seconds, width, height,
                    video_codec, pixel_format, nominal_frame_rate_num, nominal_frame_rate_den,
                    average_frame_rate_num, average_frame_rate_den, time_base_num, time_base_den,
                    stream_start_time, declared_frame_count, indexed_frame_count,
                    is_variable_frame_rate, media_fingerprint, indexing_status, rotation_degrees,
                    has_audio, audio_codec, warnings
             FROM media_asset WHERE project_id = ?1 LIMIT 1",
            params![project_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Option<f64>>(4)?,
                    row.get::<_, Option<i64>>(5)?,
                    row.get::<_, Option<i64>>(6)?,
                    row.get::<_, Option<String>>(7)?,
                    row.get::<_, Option<String>>(8)?,
                    row.get::<_, Option<i64>>(9)?,
                    row.get::<_, Option<i64>>(10)?,
                    row.get::<_, Option<i64>>(11)?,
                    row.get::<_, Option<i64>>(12)?,
                    row.get::<_, Option<i64>>(13)?,
                    row.get::<_, Option<i64>>(14)?,
                    row.get::<_, Option<f64>>(15)?,
                    row.get::<_, Option<i64>>(16)?,
                    row.get::<_, Option<i64>>(17)?,
                    row.get::<_, Option<bool>>(18)?,
                    row.get::<_, Option<String>>(19)?,
                    row.get::<_, String>(20)?,
                    row.get::<_, i64>(21)?,
                    row.get::<_, bool>(22)?,
                    row.get::<_, Option<String>>(23)?,
                    row.get::<_, String>(24)?,
                ))
            },
        )
        .optional()
        .map_err(database_error)?;

    let Some(record) = record else {
        return Ok(None);
    };

    Ok(Some(MediaAsset {
        id: record.0,
        project_id: record.1,
        source_path: record.2,
        filename: record.3,
        duration_seconds: record.4,
        width: record.5.map(|value| value as u32),
        height: record.6.map(|value| value as u32),
        video_codec: record.7,
        pixel_format: record.8,
        nominal_frame_rate: rational(record.9, record.10),
        average_frame_rate: rational(record.11, record.12),
        time_base: rational(record.13, record.14),
        stream_start_time: record.15,
        declared_frame_count: record.16.map(|value| value as u64),
        indexed_frame_count: record.17.map(|value| value as u64),
        is_variable_frame_rate: record.18,
        media_fingerprint: record.19,
        indexing_status: enum_from(&record.20)?,
        rotation_degrees: record.21 as i32,
        has_audio: record.22,
        audio_codec: record.23,
        warnings: serde_json::from_str(&record.24)?,
    }))
}

fn read_categories(connection: &Connection, project_id: &str) -> Result<Vec<Category>, AppError> {
    let mut statement = connection
        .prepare(
            "SELECT id, name, color, sort_order, is_default
             FROM category WHERE project_id = ?1 ORDER BY sort_order",
        )
        .map_err(database_error)?;

    let categories = statement
        .query_map(params![project_id], |row| {
            Ok(Category {
                id: row.get(0)?,
                name: row.get(1)?,
                color: row.get(2)?,
                sort_order: row.get(3)?,
                is_default: row.get(4)?,
            })
        })
        .map_err(database_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(database_error)?;

    Ok(categories)
}

fn read_annotations(connection: &Connection, project_id: &str) -> Result<Vec<Annotation>, AppError> {
    let mut statement = connection
        .prepare(
            "SELECT id, project_id, media_id, kind, start_frame_index, end_frame_index,
                    start_pts, end_pts, category_id, comment, status, priority,
                    screenshot_path, screenshot_frame_index, created_at, updated_at
             FROM annotation WHERE project_id = ?1 ORDER BY start_frame_index",
        )
        .map_err(database_error)?;

    let annotations = statement
        .query_map(params![project_id], |row| {
            let kind: String = row.get(3)?;
            let status: String = row.get(10)?;
            let priority: Option<String> = row.get(11)?;

            Ok((
                Annotation {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    media_id: row.get(2)?,
                    kind: AnnotationKind::Point,
                    start_frame_index: row.get(4)?,
                    end_frame_index: row.get(5)?,
                    start_pts: row.get(6)?,
                    end_pts: row.get(7)?,
                    category_id: row.get(8)?,
                    comment: row.get(9)?,
                    status: AnnotationStatus::Open,
                    priority: None,
                    screenshot_path: row.get(12)?,
                    screenshot_frame_index: row.get(13)?,
                    created_at: row.get(14)?,
                    updated_at: row.get(15)?,
                },
                kind,
                status,
                priority,
            ))
        })
        .map_err(database_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(database_error)?;

    annotations
        .into_iter()
        .map(|(mut annotation, kind, status, priority)| {
            annotation.kind = enum_from(&kind)?;
            annotation.status = enum_from(&status)?;
            annotation.priority = priority
                .as_deref()
                .map(|value| enum_from::<AnnotationPriority>(value))
                .transpose()?;

            Ok(annotation)
        })
        .collect()
}

fn rational(num: Option<i64>, den: Option<i64>) -> Option<Rational> {
    match (num, den) {
        (Some(num), Some(den)) => Some(Rational::new(num, den)),
        _ => None,
    }
}

fn enum_text<T: Serialize>(value: &T) -> Result<String, AppError> {
    let serialized = serde_json::to_value(value)?;

    serialized
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| AppError::Database("enum value is not a string".to_string()))
}

fn enum_from<T: DeserializeOwned>(value: &str) -> Result<T, AppError> {
    Ok(serde_json::from_value(serde_json::Value::String(
        value.to_string(),
    ))?)
}

fn database_error(error: rusqlite::Error) -> AppError {
    AppError::Database(error.to_string())
}

pub fn backup(path: &Path, target: &Path) -> Result<(), AppError> {
    if target.exists() {
        std::fs::remove_file(target)?;
    }

    let connection = open(path)?;

    connection
        .execute("VACUUM INTO ?1", params![target.to_string_lossy()])
        .map_err(database_error)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::model::{default_categories, now_rfc3339, IndexingStatus};
    use uuid::Uuid;

    fn temporary_path() -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("wichframe-sqlite-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&root).expect("temp dir should exist");
        root.join("project.wichframe")
    }

    fn sample_project() -> Project {
        let mut project = Project::new("Review".to_string());
        project.categories = default_categories();
        project.media = Some(MediaAsset {
            id: "media-1".to_string(),
            project_id: project.id.clone(),
            source_path: "C:/clips/demo.mp4".to_string(),
            filename: "demo.mp4".to_string(),
            duration_seconds: Some(2.95),
            width: Some(1080),
            height: Some(1920),
            video_codec: Some("h264".to_string()),
            pixel_format: Some("yuv420p".to_string()),
            nominal_frame_rate: Some(Rational::new(60, 1)),
            average_frame_rate: Some(Rational::new(60, 1)),
            time_base: Some(Rational::new(1, 15360)),
            stream_start_time: Some(0.0),
            declared_frame_count: Some(177),
            indexed_frame_count: Some(177),
            is_variable_frame_rate: Some(false),
            media_fingerprint: Some("1080-1920-177".to_string()),
            indexing_status: IndexingStatus::FullyIndexed,
            rotation_degrees: 0,
            has_audio: false,
            audio_codec: None,
            warnings: vec!["single frame gap".to_string()],
        });
        project.annotations = vec![
            Annotation {
                id: "a1".to_string(),
                project_id: project.id.clone(),
                media_id: "media-1".to_string(),
                kind: AnnotationKind::Range,
                start_frame_index: 40,
                end_frame_index: 47,
                start_pts: "10240".to_string(),
                end_pts: "12032".to_string(),
                category_id: "timing-pacing".to_string(),
                comment: "Pace drops here".to_string(),
                status: AnnotationStatus::InProgress,
                priority: Some(AnnotationPriority::High),
                screenshot_path: Some("shot.png".to_string()),
                screenshot_frame_index: Some(43),
                created_at: now_rfc3339(),
                updated_at: now_rfc3339(),
            },
            Annotation {
                id: "a2".to_string(),
                project_id: project.id.clone(),
                media_id: "media-1".to_string(),
                kind: AnnotationKind::Point,
                start_frame_index: 100,
                end_frame_index: 100,
                start_pts: "25600".to_string(),
                end_pts: "25600".to_string(),
                category_id: "text-typography".to_string(),
                comment: "Title collides".to_string(),
                status: AnnotationStatus::Open,
                priority: None,
                screenshot_path: None,
                screenshot_frame_index: None,
                created_at: now_rfc3339(),
                updated_at: now_rfc3339(),
            },
        ];

        project
    }

    #[test]
    fn projects_round_trip_through_sqlite() {
        let path = temporary_path();
        let project = sample_project();

        save(&path, &project).expect("project should save");
        let loaded = load(&path).expect("project should load");

        assert_eq!(loaded.id, project.id);
        assert_eq!(loaded.name, "Review");
        assert_eq!(loaded.schema_version, PROJECT_SCHEMA_VERSION);
        assert_eq!(loaded.categories.len(), 6);

        let media = loaded.media.expect("media should load");
        assert_eq!(media.time_base, Some(Rational::new(1, 15360)));
        assert_eq!(media.indexing_status, IndexingStatus::FullyIndexed);
        assert_eq!(media.warnings, vec!["single frame gap".to_string()]);

        assert_eq!(loaded.annotations.len(), 2);
        let range = &loaded.annotations[0];
        assert_eq!(range.kind, AnnotationKind::Range);
        assert_eq!(range.start_pts, "10240");
        assert_eq!(range.end_pts, "12032");
        assert_eq!(range.start_frame_index, 40);
        assert_eq!(range.screenshot_frame_index, Some(43));
        assert_eq!(range.priority, Some(AnnotationPriority::High));
        assert_eq!(loaded.annotations[1].priority, None);

        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn saving_replaces_removed_rows() {
        let path = temporary_path();
        let mut project = sample_project();

        save(&path, &project).expect("project should save");
        project.annotations.truncate(1);
        project.categories.truncate(3);
        save(&path, &project).expect("project should save again");

        let loaded = load(&path).expect("project should load");
        assert_eq!(loaded.annotations.len(), 1);
        assert_eq!(loaded.categories.len(), 3);

        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn rejects_a_database_schema_version_from_the_future() {
        let path = temporary_path();
        let project = sample_project();

        save(&path, &project).expect("project should save");
        let connection = open(&path).expect("database should open");
        connection
            .pragma_update(None, "user_version", DB_SCHEMA_VERSION + 1)
            .expect("version should update");

        assert!(matches!(
            load(&path),
            Err(AppError::UnsupportedSchemaVersion { .. })
        ));

        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn detects_legacy_json_project_files() {
        let path = temporary_path();
        let project = sample_project();

        std::fs::write(
            &path,
            serde_json::to_string_pretty(&project).expect("project should serialize"),
        )
        .expect("legacy file should be written");

        assert!(looks_like_json(&path));

        save(&path, &project).expect("project should save");
        assert!(!looks_like_json(&path));

        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }
}
