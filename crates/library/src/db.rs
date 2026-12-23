use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rusqlite::{params, params_from_iter, Connection, OptionalExtension, Row};

use crate::model::{Album, Artist, Playlist, Track};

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
    /// List video files instead of songs.
    pub videos: bool,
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
    // v2: playlists. Items are kept by path, so they survive a rescan and
    // can hold files (or links) that aren't in the library.
    "CREATE TABLE IF NOT EXISTS playlists (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL,
        created_at INTEGER NOT NULL DEFAULT (strftime('%s','now'))
    );
    CREATE TABLE IF NOT EXISTS playlist_items (
        playlist_id INTEGER NOT NULL,
        position INTEGER NOT NULL,
        path TEXT NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_playlist_items ON playlist_items(playlist_id, position);",
    // v3: video files live in the same table, marked kind = 1.
    "ALTER TABLE tracks ADD COLUMN kind INTEGER NOT NULL DEFAULT 0;",
    // v4: Liked Songs, and what was played lately (albums, artists, playlists).
    "CREATE TABLE IF NOT EXISTS liked (
        path TEXT PRIMARY KEY,
        liked_at INTEGER NOT NULL DEFAULT (strftime('%s','now'))
    );
    CREATE TABLE IF NOT EXISTS recents (
        kind TEXT NOT NULL,
        key TEXT NOT NULL,
        played_at INTEGER NOT NULL,
        PRIMARY KEY (kind, key)
    );",
    // v5: lyrics timing nudged by the listener, per song, in ms
    // (positive shows lines sooner).
    "CREATE TABLE IF NOT EXISTS lyrics_offsets (
        path TEXT PRIMARY KEY,
        offset_ms INTEGER NOT NULL
    );",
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
        is_video: r.get::<_, i64>("kind").unwrap_or(0) == 1,
    })
}

impl Library {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA busy_timeout=5000;",
        )?;
        let lib = Library { conn };
        lib.migrate()?;
        Ok(lib)
    }

    pub fn open_in_memory() -> Result<Self> {
        let lib = Library {
            conn: Connection::open_in_memory()?,
        };
        lib.migrate()?;
        Ok(lib)
    }

    fn migrate(&self) -> Result<()> {
        let version: i64 = self
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))?;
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
        Ok(self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?", [key], |r| {
                r.get(0)
            })
            .optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// How far the listener moved this song's lyrics, in ms (positive shows
    /// lines sooner). 0 when they never did.
    pub fn lyrics_offset(&self, song: &Path) -> Result<i64> {
        Ok(self
            .conn
            .query_row(
                "SELECT offset_ms FROM lyrics_offsets WHERE path = ?",
                [path_text(song)],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(0))
    }

    /// Remembers the lyrics timing for a song; 0 forgets it.
    pub fn set_lyrics_offset(&self, song: &Path, offset_ms: i64) -> Result<()> {
        if offset_ms == 0 {
            self.conn.execute(
                "DELETE FROM lyrics_offsets WHERE path = ?",
                [path_text(song)],
            )?;
        } else {
            self.conn.execute(
                "INSERT INTO lyrics_offsets (path, offset_ms) VALUES (?1, ?2) ON CONFLICT(path) DO UPDATE SET offset_ms = excluded.offset_ms",
                params![path_text(song), offset_ms],
            )?;
        }
        Ok(())
    }

    /// Music folders, one per line in the settings table.
    pub fn folders(&self) -> Result<Vec<PathBuf>> {
        Ok(self
            .setting("folders")?
            .map(|s| {
                s.lines()
                    .filter(|l| !l.is_empty())
                    .map(PathBuf::from)
                    .collect()
            })
            .unwrap_or_default())
    }

    pub fn set_folders(&self, folders: &[PathBuf]) -> Result<()> {
        let text = folders
            .iter()
            .map(|p| path_text(p))
            .collect::<Vec<_>>()
            .join("\n");
        self.set_setting("folders", &text)
    }

    // --- scanner side -----------------------------------------------------

    pub fn path_mtimes(&self) -> Result<HashMap<PathBuf, i64>> {
        let mut stmt = self.conn.prepare("SELECT path, mtime FROM tracks")?;
        let rows = stmt.query_map([], |r| {
            Ok((PathBuf::from(r.get::<_, String>(0)?), r.get(1)?))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn upsert(&self, t: &Track) -> Result<()> {
        self.conn
            .prepare_cached(
                "INSERT INTO tracks (path, mtime, title, artist, album, album_artist, track_no, disc_no, year, duration_ms, cover, kind)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                 ON CONFLICT(path) DO UPDATE SET mtime=excluded.mtime, title=excluded.title, artist=excluded.artist,
                    album=excluded.album, album_artist=excluded.album_artist, track_no=excluded.track_no,
                    disc_no=excluded.disc_no, year=excluded.year, duration_ms=excluded.duration_ms, cover=excluded.cover,
                    kind=excluded.kind",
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
                t.is_video as i64,
            ])?;
        Ok(())
    }

    pub fn remove_paths(&self, paths: &[PathBuf]) -> Result<()> {
        let mut stmt = self
            .conn
            .prepare_cached("DELETE FROM tracks WHERE path = ?")?;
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
        Ok(self
            .conn
            .query_row("SELECT COUNT(*) FROM tracks WHERE kind = 0", [], |r| {
                r.get(0)
            })?)
    }

    pub fn video_count(&self) -> Result<u32> {
        Ok(self
            .conn
            .query_row("SELECT COUNT(*) FROM tracks WHERE kind = 1", [], |r| {
                r.get(0)
            })?)
    }

    /// Videos that don't have a thumbnail yet.
    pub fn videos_without_thumbnail(&self) -> Result<Vec<PathBuf>> {
        let mut stmt = self.conn.prepare(
            "SELECT path FROM tracks WHERE kind = 1 AND cover = '' ORDER BY added_at DESC",
        )?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0).map(PathBuf::from))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Fills in a length that the tags didn't have.
    pub fn set_duration_if_unknown(&self, path: &Path, duration_ms: u64) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET duration_ms = ?2 WHERE path = ?1 AND duration_ms = 0",
            params![path_text(path), duration_ms as i64],
        )?;
        Ok(())
    }

    pub fn set_cover(&self, path: &Path, cover: &Path) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET cover = ?2 WHERE path = ?1",
            params![path_text(path), path_text(cover)],
        )?;
        Ok(())
    }

    pub fn track_by_path(&self, path: &Path) -> Result<Option<Track>> {
        Ok(self
            .conn
            .query_row(
                "SELECT * FROM tracks WHERE path = ?",
                [path_text(path)],
                track_from_row,
            )
            .optional()?)
    }

    pub fn tracks(&self, f: &TrackFilter) -> Result<Vec<Track>> {
        let mut sql = format!("SELECT * FROM tracks WHERE kind = {}", f.videos as i64);
        let mut binds: Vec<String> = Vec::new();
        if let Some(artist) = f.artist.as_deref().filter(|s| !s.is_empty()) {
            sql += " AND (album_artist = ? COLLATE NOCASE OR artist = ? COLLATE NOCASE OR artist LIKE ? ESCAPE '\\')";
            let escaped = artist
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            binds.extend([
                artist.to_string(),
                artist.to_string(),
                format!("{escaped},%"),
            ]);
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
                Sort::Artist => {
                    " ORDER BY artist COLLATE NOCASE, album COLLATE NOCASE, disc_no, track_no"
                }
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
             FROM tracks WHERE album <> '' AND kind = 0",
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
             FROM tracks WHERE kind = 0 GROUP BY name COLLATE NOCASE HAVING name <> '' ORDER BY name COLLATE NOCASE",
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

    // --- liked songs and recents -----------------------------------------

    pub fn liked_paths(&self) -> Result<std::collections::HashSet<PathBuf>> {
        let mut stmt = self.conn.prepare("SELECT path FROM liked")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0).map(PathBuf::from))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn set_liked(&self, path: &Path, liked: bool) -> Result<()> {
        if liked {
            self.conn.execute(
                "INSERT OR IGNORE INTO liked(path) VALUES (?1)",
                [path_text(path)],
            )?;
        } else {
            self.conn
                .execute("DELETE FROM liked WHERE path = ?1", [path_text(path)])?;
        }
        Ok(())
    }

    /// Liked songs, newest first. Songs outside the library get their name
    /// from the file.
    pub fn liked_tracks(&self) -> Result<Vec<Track>> {
        let mut stmt = self.conn.prepare(
            "SELECT l.path AS item_path, t.* FROM liked l LEFT JOIN tracks t ON t.path = l.path ORDER BY l.liked_at DESC, l.rowid DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            let path: String = r.get("item_path")?;
            if r.get::<_, Option<i64>>("id")?.is_some() {
                track_from_row(r)
            } else {
                let p = PathBuf::from(&path);
                let title = p
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or(path);
                Ok(Track {
                    path: p,
                    title,
                    ..Default::default()
                })
            }
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Notes that an album, artist or playlist was just played.
    pub fn touch_recent(&self, kind: &str, key: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO recents(kind, key, played_at) VALUES (?1, ?2, strftime('%s','now'))
             ON CONFLICT(kind, key) DO UPDATE SET played_at = excluded.played_at",
            params![kind, key],
        )?;
        Ok(())
    }

    /// What was played lately, newest first: (kind, key).
    pub fn recents(&self, limit: usize) -> Result<Vec<(String, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT kind, key FROM recents ORDER BY played_at DESC, rowid DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit as i64], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    // --- playlists -------------------------------------------------------

    pub fn playlists(&self) -> Result<Vec<Playlist>> {
        let mut stmt = self.conn.prepare(
            "SELECT p.id, p.name, COUNT(i.path), COALESCE(SUM(t.duration_ms), 0),
                    (SELECT t2.cover FROM playlist_items i2 JOIN tracks t2 ON t2.path = i2.path
                      WHERE i2.playlist_id = p.id AND t2.cover <> '' ORDER BY i2.position LIMIT 1)
             FROM playlists p
             LEFT JOIN playlist_items i ON i.playlist_id = p.id
             LEFT JOIN tracks t ON t.path = i.path
             GROUP BY p.id ORDER BY p.name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], |r| {
            let cover: Option<String> = r.get(4)?;
            Ok(Playlist {
                id: r.get(0)?,
                name: r.get(1)?,
                track_count: r.get(2)?,
                duration_ms: r.get::<_, i64>(3)?.max(0) as u64,
                cover: cover.filter(|c| !c.is_empty()).map(PathBuf::from),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn create_playlist(&self, name: &str) -> Result<i64> {
        self.conn
            .execute("INSERT INTO playlists(name) VALUES (?1)", [name])?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn rename_playlist(&self, id: i64, name: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE playlists SET name = ?2 WHERE id = ?1",
            params![id, name],
        )?;
        Ok(())
    }

    pub fn delete_playlist(&self, id: i64) -> Result<()> {
        self.transaction(|lib| {
            lib.conn
                .execute("DELETE FROM playlist_items WHERE playlist_id = ?1", [id])?;
            lib.conn
                .execute("DELETE FROM playlists WHERE id = ?1", [id])?;
            Ok(())
        })
    }

    /// The playlist's songs in order. Songs that aren't in the library get
    /// their name from the file.
    pub fn playlist_tracks(&self, id: i64) -> Result<Vec<Track>> {
        let mut stmt = self.conn.prepare(
            "SELECT i.path AS item_path, t.* FROM playlist_items i
             LEFT JOIN tracks t ON t.path = i.path
             WHERE i.playlist_id = ?1 ORDER BY i.position",
        )?;
        let rows = stmt.query_map([id], |r| {
            let path: String = r.get("item_path")?;
            if r.get::<_, Option<i64>>("id")?.is_some() {
                track_from_row(r)
            } else {
                let p = PathBuf::from(&path);
                let title = p
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or(path);
                Ok(Track {
                    path: p,
                    title,
                    ..Default::default()
                })
            }
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_to_playlist(&self, id: i64, paths: &[PathBuf]) -> Result<()> {
        self.transaction(|lib| {
            let start: i64 = lib.conn.query_row(
                "SELECT COALESCE(MAX(position) + 1, 0) FROM playlist_items WHERE playlist_id = ?1",
                [id],
                |r| r.get(0),
            )?;
            let mut stmt = lib.conn.prepare(
                "INSERT INTO playlist_items(playlist_id, position, path) VALUES (?1, ?2, ?3)",
            )?;
            for (n, p) in paths.iter().enumerate() {
                stmt.execute(params![id, start + n as i64, path_text(p)])?;
            }
            Ok(())
        })
    }

    /// Removes the song at `index` (0-based, in play order).
    pub fn remove_from_playlist(&self, id: i64, index: usize) -> Result<()> {
        self.transaction(|lib| {
            let pos: Option<i64> = lib
                .conn
                .query_row(
                    "SELECT position FROM playlist_items WHERE playlist_id = ?1 ORDER BY position LIMIT 1 OFFSET ?2",
                    params![id, index as i64],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(pos) = pos {
                lib.conn.execute("DELETE FROM playlist_items WHERE playlist_id = ?1 AND position = ?2", params![id, pos])?;
                lib.conn.execute(
                    "UPDATE playlist_items SET position = position - 1 WHERE playlist_id = ?1 AND position > ?2",
                    params![id, pos],
                )?;
            }
            Ok(())
        })
    }

    /// Moves the song at `from` to `to` (0-based).
    pub fn move_in_playlist(&self, id: i64, from: usize, to: usize) -> Result<()> {
        let paths: Vec<PathBuf> = self
            .playlist_tracks(id)?
            .into_iter()
            .map(|t| t.path)
            .collect();
        if from >= paths.len() || to >= paths.len() || from == to {
            return Ok(());
        }
        let mut paths = paths;
        let item = paths.remove(from);
        paths.insert(to, item);
        self.transaction(|lib| {
            lib.conn
                .execute("DELETE FROM playlist_items WHERE playlist_id = ?1", [id])?;
            lib.add_to_playlist_inner(id, &paths)
        })
    }

    fn add_to_playlist_inner(&self, id: i64, paths: &[PathBuf]) -> Result<()> {
        let mut stmt = self.conn.prepare(
            "INSERT INTO playlist_items(playlist_id, position, path) VALUES (?1, ?2, ?3)",
        )?;
        for (n, p) in paths.iter().enumerate() {
            stmt.execute(params![id, n as i64, path_text(p)])?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(path: &str, title: &str, artist: &str, album: &str, n: u32) -> Track {
        Track {
            path: path.into(),
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            track_no: n,
            ..Default::default()
        }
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

        let album = lib
            .tracks(&TrackFilter {
                album: Some(("night".into(), "aurora".into())),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(
            album.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(),
            ["One", "Two"]
        );

        let kavi = lib
            .tracks(&TrackFilter {
                artist: Some("Kavi".into()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(kavi.len(), 1);

        let found = lib
            .tracks(&TrackFilter {
                search: Some("rain mon".into()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(found.len(), 1);

        assert_eq!(lib.albums(None).unwrap().len(), 2);
        assert_eq!(lib.artists().unwrap().len(), 2);

        lib.upsert(&track("/m/a1.mp3", "Two (edit)", "Aurora", "Night", 2))
            .unwrap();
        assert_eq!(lib.track_count().unwrap(), 3);
        lib.remove_paths(&["/m/k.mp3".into()]).unwrap();
        assert_eq!(lib.track_count().unwrap(), 2);
    }

    #[test]
    fn folders_round_trip() {
        let lib = Library::open_in_memory().unwrap();
        assert!(lib.folders().unwrap().is_empty());
        lib.set_folders(&["/music".into(), "D:\\Songs".into()])
            .unwrap();
        assert_eq!(
            lib.folders().unwrap(),
            vec![PathBuf::from("/music"), PathBuf::from("D:\\Songs")]
        );
    }

    #[test]
    fn playlists_keep_order_and_outside_files() {
        let lib = Library::open_in_memory().unwrap();
        lib.upsert(&track("/m/a.mp3", "A", "X", "Al", 1)).unwrap();
        lib.upsert(&track("/m/b.mp3", "B", "X", "Al", 2)).unwrap();
        let id = lib.create_playlist("Drive").unwrap();
        lib.add_to_playlist(
            id,
            &[
                "/m/b.mp3".into(),
                "/elsewhere/c.mp3".into(),
                "/m/a.mp3".into(),
            ],
        )
        .unwrap();
        let titles = |lib: &Library| {
            lib.playlist_tracks(id)
                .unwrap()
                .into_iter()
                .map(|t| t.title)
                .collect::<Vec<_>>()
        };
        assert_eq!(titles(&lib), ["B", "c", "A"]);
        lib.move_in_playlist(id, 2, 0).unwrap();
        assert_eq!(titles(&lib), ["A", "B", "c"]);
        lib.remove_from_playlist(id, 1).unwrap();
        assert_eq!(titles(&lib), ["A", "c"]);
        let pl = lib.playlists().unwrap();
        assert_eq!((pl[0].name.as_str(), pl[0].track_count), ("Drive", 2));
        lib.rename_playlist(id, "Night").unwrap();
        lib.delete_playlist(id).unwrap();
        assert!(lib.playlists().unwrap().is_empty());
    }

    #[test]
    fn lyrics_offsets_round_trip() {
        let lib = Library::open_in_memory().unwrap();
        let song = Path::new("/music/a.mp3");
        assert_eq!(lib.lyrics_offset(song).unwrap(), 0);
        lib.set_lyrics_offset(song, 500).unwrap();
        lib.set_lyrics_offset(song, -1500).unwrap();
        assert_eq!(lib.lyrics_offset(song).unwrap(), -1500);
        assert_eq!(lib.lyrics_offset(Path::new("/music/b.mp3")).unwrap(), 0);
        lib.set_lyrics_offset(song, 0).unwrap();
        assert_eq!(lib.lyrics_offset(song).unwrap(), 0);
    }

    #[test]
    fn liked_and_recents() {
        let lib = Library::open_in_memory().unwrap();
        lib.upsert(&track("/m/a.mp3", "A", "X", "Al", 1)).unwrap();
        lib.set_liked(Path::new("/m/a.mp3"), true).unwrap();
        lib.set_liked(Path::new("/x/b.mp3"), true).unwrap();
        assert_eq!(lib.liked_tracks().unwrap().len(), 2);
        lib.set_liked(Path::new("/x/b.mp3"), false).unwrap();
        assert_eq!(lib.liked_tracks().unwrap()[0].title, "A");
        lib.touch_recent("album", "Al").unwrap();
        lib.touch_recent("playlist", "1").unwrap();
        lib.touch_recent("album", "Al").unwrap();
        let r = lib.recents(10).unwrap();
        assert_eq!(r.len(), 2);
    }
}
