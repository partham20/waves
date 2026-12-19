#pragma once

#include <QByteArray>
#include <QString>
#include <QStringList>

#include "library/Track.h"

namespace Waves {

// Reads tags, embedded cover art and embedded lyrics with TagLib.
class TagReader
{
public:
    static QStringList audioExtensions();
    static bool isAudioFile(const QString &path);
    static QStringList videoExtensions();
    static bool isVideoFile(const QString &path);
    // Length in ms where TagLib can tell (MP4 family); 0 otherwise.
    static qint64 readDurationMs(const QString &path);

    // Fills everything except id and coverPath. Falls back to the file name
    // for the title when the file has no tags.
    static Track readTrack(const QString &path);

    // Embedded front cover (APIC, covr, FLAC/Vorbis picture), else a
    // cover.jpg / folder.jpg next to the file. Empty if none.
    static QByteArray readCover(const QString &path);

    // Unsynchronised lyrics stored in the tags (USLT, ©lyr, LYRICS).
    static QString readEmbeddedLyrics(const QString &path);
};

} // namespace Waves
