#pragma once

#include <QByteArray>
#include <QList>
#include <QString>

namespace Waves {

struct LyricLine
{
    qint64 timeMs = 0;
    QString text;

    bool operator==(const LyricLine &other) const = default;
};

// Parses LRC lyrics ("[mm:ss.xx]text").
//
// Handles: several timestamps on one line, [mm:ss], [mm:ss.x/xx/xxx],
// [mm:ss:xx], hours ([h:mm:ss.xx]), the [offset:±ms] tag, word-level
// "enhanced LRC" stamps (<mm:ss.xx>, stripped), metadata tags (ignored)
// and blank lines (kept as empty breaks). Output is sorted by time.
class LrcParser
{
public:
    struct Result
    {
        QList<LyricLine> lines;
        qint64 offsetMs = 0; // already applied to lines
        QString title;
        QString artist;
        bool isSynced() const { return !lines.isEmpty(); }
    };

    static Result parse(const QString &text);

    // Decodes raw .lrc bytes: UTF-8 (with or without BOM), UTF-16 with BOM,
    // falling back to the system's local 8-bit encoding.
    static QString decode(const QByteArray &bytes);

    // Index of the line that should be highlighted at timeMs, or -1 before
    // the first line.
    static int lineIndexAt(const QList<LyricLine> &lines, qint64 timeMs);
};

} // namespace Waves
