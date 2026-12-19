#include "library/Scanner.h"

#include <QCryptographicHash>
#include <QDir>
#include <QDirIterator>
#include <QFile>
#include <QFileInfo>
#include <QSet>
#include <QThread>

#include "library/LibraryDb.h"
#include "library/TagReader.h"

namespace Waves {

namespace {

bool isUnder(const QString &path, const QStringList &folders)
{
    for (const QString &folder : folders) {
        QString prefix = QDir::cleanPath(folder);
        if (!prefix.endsWith(QLatin1Char('/')))
            prefix += QLatin1Char('/');
        if (path.startsWith(prefix, Qt::CaseInsensitive))
            return true;
    }
    return false;
}

QString imageExtension(const QByteArray &data)
{
    if (data.startsWith("\x89PNG"))
        return QStringLiteral("png");
    if (data.startsWith("RIFF") && data.mid(8, 4) == "WEBP")
        return QStringLiteral("webp");
    return QStringLiteral("jpg");
}

} // namespace

Scanner::Scanner(QString dbPath, QString coverDir, QObject *parent)
    : QObject(parent)
    , m_dbPath(std::move(dbPath))
    , m_coverDir(std::move(coverDir))
{
}

QString Scanner::cacheCover(const QString &trackPath, const QString &album, const QString &albumArtist)
{
    // One cover per album; tracks without an album get their own.
    const QString key = album.isEmpty() ? trackPath : (albumArtist.toLower() + QChar(0x1F) + album.toLower());
    if (auto it = m_coverByKey.constFind(key); it != m_coverByKey.cend())
        return it.value();

    const QByteArray data = TagReader::readCover(trackPath);
    QString file;
    if (!data.isEmpty()) {
        const QByteArray hash = QCryptographicHash::hash(key.toUtf8(), QCryptographicHash::Sha1).toHex();
        file = QDir(m_coverDir).filePath(QString::fromLatin1(hash) + QLatin1Char('.') + imageExtension(data));
        QFile out(file);
        if (!out.open(QIODevice::WriteOnly) || out.write(data) != data.size())
            file.clear();
    }
    // Remember misses too, but only for albums: a later track may carry art.
    if (!file.isEmpty() || album.isEmpty())
        m_coverByKey.insert(key, file);
    return file;
}

void Scanner::scan(const QStringList &folders)
{
    m_cancel = false;
    m_coverByKey.clear();
    emit started();

    QDir().mkpath(m_coverDir);
    LibraryDb db(m_dbPath, QStringLiteral("waves-scanner-%1").arg(quintptr(QThread::currentThreadId())));
    if (!db.open()) {
        emit failed(db.lastError());
        return;
    }

    const QHash<QString, qint64> known = db.pathModifiedTimes();
    const QHash<QString, qint64> knownVideos = db.videoModifiedTimes();
    QSet<QString> seen;
    QSet<QString> seenVideos;
    int filesSeen = 0;
    int added = 0;
    int updated = 0;

    db.begin();
    for (const QString &folder : folders) {
        QDirIterator it(folder, QDir::Files | QDir::Readable | QDir::NoDotAndDotDot,
                        QDirIterator::Subdirectories | QDirIterator::FollowSymlinks);
        while (it.hasNext() && !m_cancel) {
            const QString path = QFileInfo(it.next()).absoluteFilePath();
            if (TagReader::isVideoFile(path)) {
                seenVideos.insert(path);
                const QFileInfo info = it.fileInfo();
                const qint64 mtime = info.lastModified().toSecsSinceEpoch();
                if (knownVideos.value(path, -1) != mtime) {
                    db.upsertVideo(path, mtime, info.completeBaseName(), info.dir().dirName(), info.size(),
                                   TagReader::readDurationMs(path));
                    ++added;
                }
                continue;
            }
            if (!TagReader::isAudioFile(path))
                continue;
            ++filesSeen;
            seen.insert(path);

            const qint64 mtime = it.fileInfo().lastModified().toSecsSinceEpoch();
            const auto knownIt = known.constFind(path);
            if (knownIt != known.cend() && knownIt.value() == mtime)
                continue;

            Track track = TagReader::readTrack(path);
            track.coverPath = cacheCover(path, track.album, track.albumArtist.isEmpty() ? track.artist : track.albumArtist);
            if (db.upsert(track))
                (knownIt == known.cend() ? added : updated)++;

            if ((added + updated) % 200 == 0) {
                db.commit();
                db.begin();
            }
            if (filesSeen % 50 == 0)
                emit progress(filesSeen, added + updated);
        }
    }

    // Drop tracks whose files are gone, or whose folder was removed.
    // Folders that are missing right now (an unplugged drive) keep their tracks.
    QStringList unavailable;
    for (const QString &folder : folders) {
        if (!QFileInfo(folder).isDir())
            unavailable.append(folder);
    }
    QList<QString> gone;
    if (!m_cancel) {
        for (auto it = known.cbegin(); it != known.cend(); ++it) {
            if (!seen.contains(it.key()) && !isUnder(it.key(), unavailable))
                gone.append(it.key());
        }
        db.removePaths(gone);

        QList<QString> goneVideos;
        for (auto it = knownVideos.cbegin(); it != knownVideos.cend(); ++it) {
            if (!seenVideos.contains(it.key()) && !isUnder(it.key(), unavailable))
                goneVideos.append(it.key());
        }
        db.removeVideoPaths(goneVideos);
        gone.append(goneVideos);
    }
    db.commit();

    emit progress(filesSeen, added + updated);
    emit finished(db.trackCount(), added, updated, int(gone.size()));
}

} // namespace Waves
