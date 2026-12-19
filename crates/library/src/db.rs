use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rusqlite::{params, params_from_iter, Connection, OptionalExtension, Row};

use crate::model::{Album, Artist, Track};

#[derive(Debug, thiserror::Error)]
pub enum LibraryError {
    #[error("library database: {0}")]
    Sql(#[from] rusqlite::Error),
}

type Result<T> = std::result::Result<T, LibraryError>;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Sort {
    #[default]
    Artist,
    Title,
    Album,
    RecentlyAdded,
}

/// Which tracks to list. Empty fields don't filter.
#[derive(Debug, Clone, Default)]
pub struct TrackFilter {
    pub artist: Option<String>,
    /// (album, album artist)
    pub album: Option<(String, String)>,
    pub search: Option<String>,
    pub sort: Sort,
}

/// One connection to the library database. Open one per thread.
pub struct Library {
    conn: Connection,
}

const SCHEMA: &[&str] = &[
    // v1
    "CREATE TABLE IF NOT EXISTS tracks (
        id INTEGER PRIMARY KEY,
        path TEXT NOT NULL UNIQUE,
        mtime INTEGER NOT NULL DEFAULT 0,
        title TEXT NOT NULL DEFAULT '',
        artist TEXT NOT NULL DEFAULT '',
        album TEXT NOT NULL DEFAULT '',
        album_artist TEXT NOT NULL DEFAULT '',
        track_no INTEGER NOT NULL DEFAULT 0,
        disc_no INTEGER NOT NULL DEFAULT 0,
        year INTEGER NOT NULL DEFAULT 0,
        duration_ms INTEGER NOT NULL DEFAULT 0,
        cover TEXT NOT NULL DEFAULT '',
        added_at INTEGER NOT NULL DEFAULT (strftime('%s','now'))
    );
    CREATE INDEX IF NOT EXISTS idx_tracks_album ON tracks(album COLLATE NOCASE);
    CREATE INDEX IF NOT EXISTS idx_tracks_artist ON tracks(artist COLLATE NOCASE);
    CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
];

fn path_text(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

fn track_from_row(r: &Row<'_>) -> rusqlite::Result<Track> {
    let cover: String = r.get("cover")?;
    Ok(Track {
        id: r.get("id")?,
        path: PathBuf::from(r.get::<_, String>("path")?),
        mtime: r.get("mtime")?,
        title: r.get("title")?,
        artist: r.get("artist")?,
        album: r.get("album")?,
        album_artist: r.get("album_artist")?,
        track_no: r.get("track_no")?,
        disc_no: r.get("disc_no")?,
        year: r.get("year")?,
        duration_ms: r.get::<_, i64>("duration_ms")?.max(0) as u64,
        cover: (!cover.is_empty()).then(|| PathBuf::from(cover)),
    })
}

impl Library {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA busy_timeout=5000;")?;
        let lib = Library { conn };
        lib.migrate()?;
        Ok(lib)
    }

    pub fn open_in_memory() -> Result<Self> {
        let lib = Library { conn: Connection::open_in_memory()? };
        lib.migrate()?;
        Ok(lib)
    }

    fn migrate(&self) -> Result<()> {
        let version: i64 = self.conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let version = version.max(0) as usize;
        for (i, sql) in SCHEMA.iter().enumerate().skip(version) {
            let tx = self.conn.unchecked_transaction()?;
            tx.execute_batch(sql)?;
            tx.execute_batch(&format!("PRAGMA user_version = {}", i + 1))?;
            tx.commit()?;
        }
        Ok(())
    }

    // --- settings ---------------------------------------------------------

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self.conn.query_row("SELECT value FROM settings WHERE key = ?", [key], |r| r.get(0)).optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// Music folders, one per line in the settings table.
    pub fn folders(&self) -> Result<Vec<PathBuf>> {
        Ok(self.setting("folders")?.map(|s| s.lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect()).unwrap_or_default())
    }

    pub fn set_folders(&self, folders: &[PathBuf]) -> Result<()> {
        let text = folders.iter().map(|p| path_text(p)).collect::<Vec<_>>().join("\n");
        self.set_setting("folders", &text)
    }

    // --- scanner side -----------------------------------------------------

    pub fn path_mtimes(&self) -> Result<HashMap<PathBuf, i64>> {
        let mut stmt = self.conn.prepare("SELECT path, mtime FROM tracks")?;
        let rows = stmt.query_map([], |r| Ok((PathBuf::from(r.get::<_, String>(0)?), r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn upsert(&self, t: &Track) -> Result<()> {
        self.conn
            .prepare_cached(
                "INSERT INTO tracks (path, mtime, title, artist, album, album_artist, track_no, disc_no, year, duration_ms, cover)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                 ON CONFLICT(path) DO UPDATE SET mtime=excluded.mtime, title=excluded.title, artist=excluded.artist,
                    album=excluded.album, album_artist=excluded.album_artist, track_no=excluded.track_no,
                    disc_no=excluded.disc_no, year=excluded.year, duration_ms=excluded.duration_ms, cover=excluded.cover",
            )?
            .execute(params![
                path_text(&t.path),
                t.mtime,
                t.title,
                t.artist,
                t.album,
                t.album_artist,
                t.track_no,
                t.disc_no,
                t.year,
                t.duration_ms as i64,
                t.cover.as_deref().map(path_text).unwrap_or_default(),
            ])?;
        Ok(())
    }

    pub fn remove_paths(&self, paths: &[PathBuf]) -> Result<()> {
        let mut stmt = self.conn.prepare_cached("DELETE FROM tracks WHERE path = ?")?;
        for p in paths {
            stmt.execute([path_text(p)])?;
        }
        Ok(())
    }

    pub fn transaction<T>(&self, f: impl FnOnce(&Self) -> Result<T>) -> Result<T> {
        let tx = self.conn.unchecked_transaction()?;
        let out = f(self)?;
        tx.commit()?;
        Ok(out)
    }

    // --- reader side ------------------------------------------------------

    pub fn track_count(&self) -> Result<u32> {
        Ok(self.conn.query_row("SELECT COUNT(*) FROM tracks", [], |r| r.get(0))?)
    }

    pub fn track_by_path(&self, path: &Path) -> Result<Option<Track>> {
        Ok(self.conn.query_row("SELECT * FROM tracks WHERE path = ?", [path_text(path)], track_from_row).optional()?)
    }

    pub fn tracks(&self, f: &TrackFilter) -> Result<Vec<Track>> {
        let mut sql = String::from("SELECT * FROM tracks WHERE 1=1");
        let mut binds: Vec<String> = Vec::new();
        if let Some(artist) = f.artist.as_deref().filter(|s| !s.is_empty()) {
            sql += " AND (album_artist = ? COLLATE NOCASE OR artist = ? COLLATE NOCASE OR artist LIKE ? ESCAPE '\\')";
            let escaped = artist.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
            binds.extend([artist.to_string(), artist.to_string(), format!("{escaped},%")]);
        }
        if let Some((album, owner)) = &f.album {
            sql += " AND album = ? COLLATE NOCASE";
            binds.push(album.clone());
            if !owner.is_empty() {
                sql += " AND (CASE WHEN album_artist <> '' THEN album_artist ELSE artist END) = ? COLLATE NOCASE";
                binds.push(owner.clone());
            }
        }
        if let Some(search) = f.search.as_deref() {
            for word in search.split_whitespace() {
                sql += " AND (title LIKE ? OR artist LIKE ? OR album LIKE ?)";
                let like = format!("%{word}%");
                binds.extend([like.clone(), like.clone(), like]);
            }
        }
        sql += if f.album.is_some() {
            " ORDER BY disc_no, track_no, title COLLATE NOCASE"
        } else {
            match f.sort {
                Sort::Artist => " ORDER BY artist COLLATE NOCASE, album COLLATE NOCASE, disc_no, track_no",
                Sort::Title => " ORDER BY title COLLATE NOCASE",
                Sort::Album => " ORDER BY album COLLATE NOCASE, disc_no, track_no",
                Sort::RecentlyAdded => " ORDER BY added_at DESC, id DESC",
            }
        };
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(binds.iter()), track_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn albums(&self, artist: Option<&str>) -> Result<Vec<Album>> {
        let mut sql = String::from(
            "SELECT album, (CASE WHEN album_artist <> '' THEN album_artist ELSE artist END) AS owner,
                    MAX(year), MAX(cover), COUNT(*)
             FROM tracks WHERE album <> ''",
        );
        let mut binds = Vec::new();
        if let Some(a) = artist {
            sql += " AND (album_artist = ? COLLATE NOCASE OR artist = ? COLLATE NOCASE)";
            binds.extend([a.to_string(), a.to_string()]);
        }
        sql += " GROUP BY album COLLATE NOCASE, owner COLLATE NOCASE ORDER BY album COLLATE NOCASE";
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(binds.iter()), |r| {
            let cover: String = r.get(3)?;
            Ok(Album {
                name: r.get(0)?,
                artist: r.get(1)?,
                year: r.get(2)?,
                cover: (!cover.is_empty()).then(|| PathBuf::from(cover)),
                track_count: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn artists(&self) -> Result<Vec<Artist>> {
        let mut stmt = self.conn.prepare(
            "SELECT (CASE WHEN album_artist <> '' THEN album_artist ELSE artist END) AS name,
                    COUNT(*), COUNT(DISTINCT album), MAX(cover)
             FROM tracks GROUP BY name COLLATE NOCASE HAVING name <> '' ORDER BY name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], |r| {
            let cover: String = r.get(3)?;
            Ok(Artist {
                name: r.get(0)?,
                track_count: r.get(1)?,
                album_count: r.get(2)?,
                cover: (!cover.is_empty()).then(|| PathBuf::from(cover)),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(path: &str, title: &str, artist: &str, album: &str, n: u32) -> Track {
        Track { path: path.into(), title: title.into(), artist: artist.into(), album: album.into(), track_no: n, ..Default::default() }
    }

    #[test]
    fn upsert_query_and_group() {
        let lib = Library::open_in_memory().unwrap();
        lib.transaction(|l| {
            l.upsert(&track("/m/a1.mp3", "Two", "Aurora", "Night", 2))?;
            l.upsert(&track("/m/a2.mp3", "One", "Aurora", "Night", 1))?;
            l.upsert(&track("/m/k.mp3", "Rain", "Kavi, Aurora", "Monsoon", 1))
        })
        .unwrap();
        assert_eq!(lib.track_count().unwrap(), 3);

        let album = lib.tracks(&TrackFilter { album: Some(("night".into(), "aurora".into())), ..Default::default() }).unwrap();
        assert_eq!(album.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["One", "Two"]);

        let kavi = lib.tracks(&TrackFilter { artist: Some("Kavi".into()), ..Default::default() }).unwrap();
        assert_eq!(kavi.len(), 1);

        let found = lib.tracks(&TrackFilter { search: Some("rain mon".into()), ..Default::default() }).unwrap();
        assert_eq!(found.len(), 1);

        assert_eq!(lib.albums(None).unwrap().len(), 2);
        assert_eq!(lib.artists().unwrap().len(), 2);

        lib.upsert(&track("/m/a1.mp3", "Two (edit)", "Aurora", "Night", 2)).unwrap();
        assert_eq!(lib.track_count().unwrap(), 3);
        lib.remove_paths(&["/m/k.mp3".into()]).unwrap();
        assert_eq!(lib.track_count().unwrap(), 2);
    }

    #[test]
    fn folders_round_trip() {
        let lib = Library::open_in_memory().unwrap();
        assert!(lib.folders().unwrap().is_empty());
        lib.set_folders(&["/music".into(), "D:\\Songs".into()]).unwrap();
        assert_eq!(lib.folders().unwrap(), vec![PathBuf::from("/music"), PathBuf::from("D:\\Songs")]);
    }
}
