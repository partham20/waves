#include "library/Library.h"

#include <QCryptographicHash>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QSettings>
#include <QStandardPaths>

#include "library/LibraryDb.h"
#include "library/Scanner.h"
#include "library/TagReader.h"
#include "library/TrackModel.h"

#include <QSqlError>
#include <QSqlQuery>
#include <QTextStream>

namespace Waves {

Library *Library::s_instance = nullptr;

Library::Library(QObject *parent)
    : QObject(parent)
{
    Q_ASSERT(!s_instance);
    s_instance = this;

    m_dbPath = LibraryDb::defaultPath();
    m_coverDir = QDir(QStandardPaths::writableLocation(QStandardPaths::CacheLocation)).filePath(QStringLiteral("covers"));
    m_folders = QSettings().value(QStringLiteral("library/folders")).toStringList();

    m_scanner = new Scanner(m_dbPath, m_coverDir);
    m_scanner->moveToThread(&m_scanThread);
    connect(&m_scanThread, &QThread::finished, m_scanner, &QObject::deleteLater);
    connect(this, &Library::requestScan, m_scanner, &Scanner::scan);

    connect(m_scanner, &Scanner::started, this, [this] {
        m_scanning = true;
        m_scannedFiles = 0;
        emit scanningChanged();
        emit scanProgressChanged();
    });
    connect(m_scanner, &Scanner::progress, this, [this](int seen, int updated) {
        m_scannedFiles = seen;
        emit scanProgressChanged();
        // Show new music while a big first scan is still running.
        if (updated > 0 && updated % 500 == 0)
            refreshCount();
    });
    connect(m_scanner, &Scanner::finished, this, [this](int, int added, int updated, int removed) {
        m_scanning = false;
        emit scanningChanged();
        if (added || updated || removed)
            refreshCount();
        if (m_rescanQueued) {
            m_rescanQueued = false;
            rescan();
        }
    });
    connect(m_scanner, &Scanner::failed, this, [this](const QString &message) {
        m_scanning = false;
        emit scanningChanged();
        setError(message);
    });

    m_scanThread.setObjectName(QStringLiteral("WavesScanner"));
    m_scanThread.start(QThread::LowPriority);
}

Library::~Library()
{
    if (m_scanner)
        m_scanner->cancel();
    m_scanThread.quit();
    m_scanThread.wait();
    s_instance = nullptr;
}

Library *Library::instance()
{
    return s_instance;
}

bool Library::open()
{
    m_db = std::make_unique<LibraryDb>(m_dbPath, QStringLiteral("waves-main"));
    if (!m_db->open()) {
        setError(m_db->lastError());
        return false;
    }
    m_trackCount = m_db->trackCount();
    return true;
}

QSqlDatabase Library::database() const
{
    return m_db ? m_db->database() : QSqlDatabase();
}

Track Library::trackForPath(const QString &path)
{
    const QString absolute = QFileInfo(path).absoluteFilePath();
    if (m_db) {
        Track t = m_db->trackByPath(absolute);
        if (t.id >= 0)
            return t;
    }
    Track t = TagReader::readTrack(absolute);
    // Not in the library: still show its cover.
    const QByteArray cover = TagReader::readCover(absolute);
    if (!cover.isEmpty()) {
        QDir().mkpath(m_coverDir);
        const QString file = QDir(m_coverDir).filePath(
            QStringLiteral("file-") + QString::fromLatin1(QCryptographicHash::hash(absolute.toUtf8(), QCryptographicHash::Sha1).toHex()));
        QFile out(file);
        if (out.open(QIODevice::WriteOnly) && out.write(cover) == cover.size())
            t.coverPath = file;
    }
    return t;
}

void Library::addFolder(const QUrl &folderUrl)
{
    const QString folder = QDir::cleanPath(folderUrl.isLocalFile() ? folderUrl.toLocalFile() : folderUrl.toString());
    if (folder.isEmpty() || m_folders.contains(folder, Qt::CaseInsensitive))
        return;
    m_folders.append(folder);
    saveFolders();
    rescan();
}

void Library::removeFolder(const QString &folder)
{
    if (m_folders.removeAll(folder) == 0)
        return;
    saveFolders();
    rescan();
}

void Library::rescan()
{
    if (m_scanning) {
        m_rescanQueued = true;
        return;
    }
    setError({});
    m_scanning = true;
    emit scanningChanged();
    emit requestScan(m_folders);
}

void Library::saveFolders()
{
    QSettings().setValue(QStringLiteral("library/folders"), m_folders);
    emit foldersChanged();
}

void Library::refreshCount()
{
    if (m_db)
        m_trackCount = m_db->trackCount();
    emit contentChanged();
}

void Library::setError(const QString &error)
{
    if (m_lastError == error)
        return;
    m_lastError = error;
    emit lastErrorChanged();
}

int Library::createPlaylist(const QString &name)
{
    QSqlQuery q(database());
    q.prepare(QStringLiteral("INSERT INTO playlists (name) VALUES (?)"));
    q.addBindValue(name.trimmed().isEmpty() ? tr("New playlist") : name.trimmed());
    if (!q.exec()) {
        setError(q.lastError().text());
        return -1;
    }
    emit playlistsChanged();
    return q.lastInsertId().toInt();
}

bool Library::renamePlaylist(int playlistId, const QString &name)
{
    if (name.trimmed().isEmpty())
        return false;
    QSqlQuery q(database());
    q.prepare(QStringLiteral("UPDATE playlists SET name = ?, updated_at = strftime('%s','now') WHERE id = ?"));
    q.addBindValue(name.trimmed());
    q.addBindValue(playlistId);
    const bool ok = q.exec();
    if (ok)
        emit playlistsChanged();
    return ok;
}

bool Library::deletePlaylist(int playlistId)
{
    QSqlQuery q(database());
    q.prepare(QStringLiteral("DELETE FROM playlists WHERE id = ?"));
    q.addBindValue(playlistId);
    const bool ok = q.exec();
    if (ok)
        emit playlistsChanged();
    return ok;
}

QString Library::playlistName(int playlistId)
{
    QSqlQuery q(database());
    q.prepare(QStringLiteral("SELECT name FROM playlists WHERE id = ?"));
    q.addBindValue(playlistId);
    return q.exec() && q.next() ? q.value(0).toString() : QString();
}

QStringList Library::playlistPaths(int playlistId)
{
    QStringList paths;
    QSqlQuery q(database());
    q.prepare(QStringLiteral("SELECT path FROM playlist_items WHERE playlist_id = ? ORDER BY position"));
    q.addBindValue(playlistId);
    if (q.exec()) {
        while (q.next())
            paths.append(q.value(0).toString());
    }
    return paths;
}

bool Library::renumberPlaylist(int playlistId, const QStringList &paths)
{
    QSqlDatabase db = database();
    if (!db.transaction())
        return false;
    QSqlQuery q(db);
    q.prepare(QStringLiteral("DELETE FROM playlist_items WHERE playlist_id = ?"));
    q.addBindValue(playlistId);
    bool ok = q.exec();
    q.prepare(QStringLiteral("INSERT INTO playlist_items (playlist_id, position, path) VALUES (?, ?, ?)"));
    for (int i = 0; ok && i < paths.size(); ++i) {
        q.addBindValue(playlistId);
        q.addBindValue(i);
        q.addBindValue(paths.at(i));
        ok = q.exec();
    }
    if (ok) {
        QSqlQuery touch(db);
        touch.prepare(QStringLiteral("UPDATE playlists SET updated_at = strftime('%s','now') WHERE id = ?"));
        touch.addBindValue(playlistId);
        touch.exec();
    }
    if (!ok) {
        setError(q.lastError().text());
        db.rollback();
        return false;
    }
    db.commit();
    emit playlistContentChanged(playlistId);
    emit playlistsChanged(); // counts and covers
    return true;
}

bool Library::addToPlaylist(int playlistId, const QStringList &paths)
{
    if (paths.isEmpty())
        return false;
    return renumberPlaylist(playlistId, playlistPaths(playlistId) + paths);
}

bool Library::addModelRowToPlaylist(int playlistId, QObject *trackModel, int row)
{
    auto *m = qobject_cast<TrackModel *>(trackModel);
    if (!m || row < 0 || row >= m->tracks().size())
        return false;
    return addToPlaylist(playlistId, {m->tracks().at(row).path});
}

bool Library::addModelToPlaylist(int playlistId, QObject *trackModel)
{
    auto *m = qobject_cast<TrackModel *>(trackModel);
    if (!m)
        return false;
    QStringList paths;
    for (const Track &t : m->tracks())
        paths.append(t.path);
    return addToPlaylist(playlistId, paths);
}

bool Library::removeFromPlaylist(int playlistId, int position)
{
    QStringList paths = playlistPaths(playlistId);
    if (position < 0 || position >= paths.size())
        return false;
    paths.removeAt(position);
    return renumberPlaylist(playlistId, paths);
}

bool Library::movePlaylistItem(int playlistId, int from, int to)
{
    QStringList paths = playlistPaths(playlistId);
    if (from < 0 || to < 0 || from >= paths.size() || to >= paths.size() || from == to)
        return false;
    paths.move(from, to);
    return renumberPlaylist(playlistId, paths);
}

bool Library::exportPlaylist(int playlistId, const QUrl &fileUrl)
{
    QFile f(fileUrl.toLocalFile());
    if (!f.open(QIODevice::WriteOnly | QIODevice::Truncate | QIODevice::Text)) {
        setError(f.errorString());
        return false;
    }
    QTextStream out(&f);
    out.setEncoding(QStringConverter::Utf8);
    out << "#EXTM3U\n";
    for (const QString &path : playlistPaths(playlistId)) {
        const Track t = trackForPath(path);
        out << "#EXTINF:" << (t.durationMs / 1000) << ',' << t.displayArtist() << " - " << t.displayTitle() << '\n';
        out << QDir::toNativeSeparators(path) << '\n';
    }
    return true;
}

int Library::importPlaylist(const QUrl &fileUrl)
{
    const QString file = fileUrl.toLocalFile();
    QFile f(file);
    if (!f.open(QIODevice::ReadOnly | QIODevice::Text)) {
        setError(f.errorString());
        return -1;
    }
    const QDir base = QFileInfo(file).dir();
    QStringList paths;
    QTextStream in(&f);
    in.setEncoding(QStringConverter::Utf8);
    while (!in.atEnd()) {
        QString line = in.readLine().trimmed();
        if (line.isEmpty() || line.startsWith(QLatin1Char('#')))
            continue;
        if (line.startsWith(QLatin1String("file://")))
            line = QUrl(line).toLocalFile();
        line = QDir::fromNativeSeparators(line);
        const QString absolute = QDir::cleanPath(QDir::isAbsolutePath(line) ? line : base.absoluteFilePath(line));
        if (QFileInfo::exists(absolute))
            paths.append(absolute);
    }
    const int id = createPlaylist(QFileInfo(file).completeBaseName());
    if (id >= 0)
        addToPlaylist(id, paths);
    return id;
}

} // namespace Waves
