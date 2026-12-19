#pragma once

#include <QHash>
#include <QList>
#include <QSqlDatabase>
#include <QString>

#include "library/Track.h"

class QSqlQuery;

namespace Waves {

// Thin wrapper over the SQLite library database. Each thread uses its own
// connection name, as QtSql requires.
class LibraryDb
{
public:
    LibraryDb(const QString &filePath, const QString &connectionName);
    ~LibraryDb();

    LibraryDb(const LibraryDb &) = delete;
    LibraryDb &operator=(const LibraryDb &) = delete;

    bool open();
    QSqlDatabase database() const;
    QString lastError() const { return m_lastError; }

    // Scanner side
    QHash<QString, qint64> pathModifiedTimes();
    bool upsert(const Track &track);
    bool removePaths(const QList<QString> &paths);
    QHash<QString, qint64> videoModifiedTimes();
    bool upsertVideo(const QString &path, qint64 mtime, const QString &title, const QString &folder,
                     qint64 sizeBytes, qint64 durationMs);
    bool removeVideoPaths(const QList<QString> &paths);
    bool begin();
    bool commit();

    // Reader side
    Track trackByPath(const QString &path);
    int trackCount();

    static QString defaultPath();

private:
    bool migrate();

    QString m_filePath;
    QString m_connectionName;
    QString m_lastError;
};

// Builds a Track from a row of "SELECT * FROM tracks".
Track trackFromQuery(const QSqlQuery &query);

} // namespace Waves
