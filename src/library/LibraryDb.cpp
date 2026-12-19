#include "library/LibraryDb.h"

#include <QDir>
#include <QSqlError>
#include <QSqlQuery>
#include <QStandardPaths>
#include <QVariant>

namespace Waves {

Track trackFromQuery(const QSqlQuery &q)
{
    Track t;
    t.id = q.value(QStringLiteral("id")).toLongLong();
    t.path = q.value(QStringLiteral("path")).toString();
    t.mtime = q.value(QStringLiteral("mtime")).toLongLong();
    t.title = q.value(QStringLiteral("title")).toString();
    t.artist = q.value(QStringLiteral("artist")).toString();
    t.album = q.value(QStringLiteral("album")).toString();
    t.albumArtist = q.value(QStringLiteral("album_artist")).toString();
    t.trackNumber = q.value(QStringLiteral("track_no")).toInt();
    t.discNumber = q.value(QStringLiteral("disc_no")).toInt();
    t.year = q.value(QStringLiteral("year")).toInt();
    t.durationMs = q.value(QStringLiteral("duration_ms")).toLongLong();
    t.coverPath = q.value(QStringLiteral("cover")).toString();
    return t;
}

LibraryDb::LibraryDb(const QString &filePath, const QString &connectionName)
    : m_filePath(filePath)
    , m_connectionName(connectionName)
{
}

LibraryDb::~LibraryDb()
{
    {
        QSqlDatabase db = QSqlDatabase::database(m_connectionName, false);
        if (db.isValid())
            db.close();
    }
    QSqlDatabase::removeDatabase(m_connectionName);
}

QString LibraryDb::defaultPath()
{
    const QString dir = QStandardPaths::writableLocation(QStandardPaths::AppDataLocation);
    QDir().mkpath(dir);
    return QDir(dir).filePath(QStringLiteral("library.sqlite"));
}

bool LibraryDb::open()
{
    QSqlDatabase db = QSqlDatabase::contains(m_connectionName)
        ? QSqlDatabase::database(m_connectionName, false)
        : QSqlDatabase::addDatabase(QStringLiteral("QSQLITE"), m_connectionName);
    db.setDatabaseName(m_filePath);
    if (!db.open()) {
        m_lastError = db.lastError().text();
        return false;
    }
    QSqlQuery q(db);
    q.exec(QStringLiteral("PRAGMA journal_mode=WAL"));
    q.exec(QStringLiteral("PRAGMA synchronous=NORMAL"));
    q.exec(QStringLiteral("PRAGMA busy_timeout=5000"));
    q.exec(QStringLiteral("PRAGMA foreign_keys=ON"));
    return migrate();
}

QSqlDatabase LibraryDb::database() const
{
    return QSqlDatabase::database(m_connectionName, false);
}

bool LibraryDb::migrate()
{
    QSqlQuery q(database());
    q.exec(QStringLiteral("PRAGMA user_version"));
    int version = q.next() ? q.value(0).toInt() : 0;

    // Each step brings the schema from version i to i + 1.
    const QList<QStringList> steps{
        {
            QStringLiteral(R"(CREATE TABLE IF NOT EXISTS tracks (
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
            ))"),
            QStringLiteral("CREATE INDEX IF NOT EXISTS idx_tracks_album ON tracks(album COLLATE NOCASE)"),
            QStringLiteral("CREATE INDEX IF NOT EXISTS idx_tracks_artist ON tracks(artist COLLATE NOCASE)"),
            QStringLiteral("CREATE INDEX IF NOT EXISTS idx_tracks_album_artist ON tracks(album_artist COLLATE NOCASE)"),
        },
        {
            // Playlists keep file paths, so entries survive a rescan that renumbers tracks.
            QStringLiteral(R"(CREATE TABLE IF NOT EXISTS playlists (
                id INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                created_at INTEGER NOT NULL DEFAULT (strftime('%s','now')),
                updated_at INTEGER NOT NULL DEFAULT (strftime('%s','now'))
            ))"),
            QStringLiteral(R"(CREATE TABLE IF NOT EXISTS playlist_items (
                playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
                position INTEGER NOT NULL,
                path TEXT NOT NULL,
                PRIMARY KEY (playlist_id, position)
            ))"),
            QStringLiteral(R"(CREATE TABLE IF NOT EXISTS videos (
                id INTEGER PRIMARY KEY,
                path TEXT NOT NULL UNIQUE,
                mtime INTEGER NOT NULL DEFAULT 0,
                title TEXT NOT NULL DEFAULT '',
                folder TEXT NOT NULL DEFAULT '',
                size_bytes INTEGER NOT NULL DEFAULT 0,
                duration_ms INTEGER NOT NULL DEFAULT 0,
                added_at INTEGER NOT NULL DEFAULT (strftime('%s','now'))
            ))"),
        },
    };

    for (; version < steps.size(); ++version) {
        if (!database().transaction()) {
            m_lastError = database().lastError().text();
            return false;
        }
        for (const QString &sql : steps.at(version)) {
            if (!q.exec(sql)) {
                m_lastError = q.lastError().text();
                database().rollback();
                return false;
            }
        }
        q.exec(QStringLiteral("PRAGMA user_version = %1").arg(version + 1));
        database().commit();
    }
    return true;
}

QHash<QString, qint64> LibraryDb::pathModifiedTimes()
{
    QHash<QString, qint64> result;
    QSqlQuery q(database());
    q.setForwardOnly(true);
    if (q.exec(QStringLiteral("SELECT path, mtime FROM tracks"))) {
        while (q.next())
            result.insert(q.value(0).toString(), q.value(1).toLongLong());
    }
    return result;
}

bool LibraryDb::upsert(const Track &t)
{
    QSqlQuery q(database());
    q.prepare(QStringLiteral(R"(INSERT INTO tracks
        (path, mtime, title, artist, album, album_artist, track_no, disc_no, year, duration_ms, cover)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT(path) DO UPDATE SET
            mtime=excluded.mtime, title=excluded.title, artist=excluded.artist,
            album=excluded.album, album_artist=excluded.album_artist,
            track_no=excluded.track_no, disc_no=excluded.disc_no, year=excluded.year,
            duration_ms=excluded.duration_ms, cover=excluded.cover)"));
    q.addBindValue(t.path);
    q.addBindValue(t.mtime);
    q.addBindValue(t.title);
    q.addBindValue(t.artist);
    q.addBindValue(t.album);
    q.addBindValue(t.albumArtist);
    q.addBindValue(t.trackNumber);
    q.addBindValue(t.discNumber);
    q.addBindValue(t.year);
    q.addBindValue(t.durationMs);
    q.addBindValue(t.coverPath);
    if (!q.exec()) {
        m_lastError = q.lastError().text();
        return false;
    }
    return true;
}

bool LibraryDb::removePaths(const QList<QString> &paths)
{
    QSqlQuery q(database());
    q.prepare(QStringLiteral("DELETE FROM tracks WHERE path = ?"));
    for (const QString &p : paths) {
        q.addBindValue(p);
        if (!q.exec()) {
            m_lastError = q.lastError().text();
            return false;
        }
    }
    return true;
}

bool LibraryDb::begin()
{
    return database().transaction();
}

bool LibraryDb::commit()
{
    return database().commit();
}

QHash<QString, qint64> LibraryDb::videoModifiedTimes()
{
    QHash<QString, qint64> result;
    QSqlQuery q(database());
    q.setForwardOnly(true);
    if (q.exec(QStringLiteral("SELECT path, mtime FROM videos"))) {
        while (q.next())
            result.insert(q.value(0).toString(), q.value(1).toLongLong());
    }
    return result;
}

bool LibraryDb::upsertVideo(const QString &path, qint64 mtime, const QString &title, const QString &folder,
                            qint64 sizeBytes, qint64 durationMs)
{
    QSqlQuery q(database());
    q.prepare(QStringLiteral(R"(INSERT INTO videos (path, mtime, title, folder, size_bytes, duration_ms)
        VALUES (?, ?, ?, ?, ?, ?)
        ON CONFLICT(path) DO UPDATE SET mtime=excluded.mtime, title=excluded.title, folder=excluded.folder,
            size_bytes=excluded.size_bytes, duration_ms=excluded.duration_ms)"));
    q.addBindValue(path);
    q.addBindValue(mtime);
    q.addBindValue(title);
    q.addBindValue(folder);
    q.addBindValue(sizeBytes);
    q.addBindValue(durationMs);
    if (!q.exec()) {
        m_lastError = q.lastError().text();
        return false;
    }
    return true;
}

bool LibraryDb::removeVideoPaths(const QList<QString> &paths)
{
    QSqlQuery q(database());
    q.prepare(QStringLiteral("DELETE FROM videos WHERE path = ?"));
    for (const QString &p : paths) {
        q.addBindValue(p);
        if (!q.exec())
            return false;
    }
    return true;
}

Track LibraryDb::trackByPath(const QString &path)
{
    QSqlQuery q(database());
    q.prepare(QStringLiteral("SELECT * FROM tracks WHERE path = ?"));
    q.addBindValue(path);
    if (q.exec() && q.next())
        return trackFromQuery(q);
    return {};
}

int LibraryDb::trackCount()
{
    QSqlQuery q(database());
    if (q.exec(QStringLiteral("SELECT COUNT(*) FROM tracks")) && q.next())
        return q.value(0).toInt();
    return 0;
}

} // namespace Waves
