#pragma once

#include <QMetaType>
#include <QString>
#include <QUrl>

namespace Waves {

struct Track
{
    qint64 id = -1;
    QString path;          // local file path, native separators not required
    qint64 mtime = 0;      // seconds since epoch, for incremental rescans
    QString title;
    QString artist;
    QString album;
    QString albumArtist;
    int trackNumber = 0;
    int discNumber = 0;
    int year = 0;
    qint64 durationMs = 0;
    QString coverPath;     // cached cover image on disk, may be empty

    QString displayTitle() const;
    QString displayArtist() const;
    QUrl coverUrl() const;
};

QString formatDuration(qint64 ms);

} // namespace Waves

Q_DECLARE_METATYPE(Waves::Track)
