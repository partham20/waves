#include "lyrics/LrcParser.h"

#include <QRegularExpression>
#include <QStringDecoder>

#include <algorithm>

namespace Waves {

namespace {

// [mm:ss], [mm:ss.xx], [mm:ss:xx] (some files use a colon before the fraction)
const QRegularExpression &timeTagRe()
{
    static const QRegularExpression re(QStringLiteral(R"(^\[(\d{1,3}):(\d{1,2})(?:[.:](\d{1,3}))?\])"));
    return re;
}

// [h:mm:ss.xx] for very long tracks; needs the dot so it can't be read as [mm:ss:xx]
const QRegularExpression &longTimeTagRe()
{
    static const QRegularExpression re(QStringLiteral(R"(^\[(\d+):(\d{2}):(\d{2})\.(\d{1,3})\])"));
    return re;
}

// [key:value] metadata, e.g. [ar:Artist] or [offset:+250]
const QRegularExpression &metaTagRe()
{
    static const QRegularExpression re(QStringLiteral(R"(^\[([A-Za-z]+)\s*:([^\]]*)\]\s*$)"));
    return re;
}

// <mm:ss.xx> word stamps from enhanced LRC
QRegularExpressionMatch matchStart(const QRegularExpression &re, QStringView view)
{
#if QT_VERSION >= QT_VERSION_CHECK(6, 5, 0)
    return re.matchView(view);
#else
    return re.match(view);
#endif
}

const QRegularExpression &wordStampRe()
{
    static const QRegularExpression re(QStringLiteral(R"(<\d{1,3}:\d{1,2}(?:[.:]\d{1,3})?>)"));
    return re;
}

qint64 fractionToMs(const QString &frac)
{
    if (frac.isEmpty())
        return 0;
    // "5" -> 500 ms, "05" -> 50 ms, "005" -> 5 ms
    const int value = frac.toInt();
    switch (frac.size()) {
    case 1: return value * 100;
    case 2: return value * 10;
    default: return value;
    }
}

} // namespace

LrcParser::Result LrcParser::parse(const QString &text)
{
    Result result;

    struct Pending
    {
        qint64 time;
        qsizetype order;
        QString text;
    };
    QList<Pending> pending;

    const auto rawLines = QStringView(text).split(QRegularExpression(QStringLiteral("\r\n|\r|\n")));
    qsizetype order = 0;

    for (QStringView raw : rawLines) {
        QString line = raw.trimmed().toString();
        if (line.isEmpty())
            continue;

        if (const auto meta = metaTagRe().match(line); meta.hasMatch() && !timeTagRe().match(line).hasMatch()) {
            const QString key = meta.captured(1).toLower();
            const QString value = meta.captured(2).trimmed();
            if (key == QLatin1String("offset"))
                result.offsetMs = value.toLongLong();
            else if (key == QLatin1String("ti"))
                result.title = value;
            else if (key == QLatin1String("ar"))
                result.artist = value;
            continue;
        }

        QList<qint64> times;
        QStringView rest(line);
        while (true) {
            qint64 hours = 0;
            auto m = matchStart(longTimeTagRe(), rest);
            int first = 1;
            if (m.hasMatch()) {
                hours = m.captured(1).toLongLong();
                first = 2;
            } else {
                m = matchStart(timeTagRe(), rest);
                if (!m.hasMatch())
                    break;
            }
            const qint64 minutes = m.captured(first).toLongLong();
            const qint64 seconds = m.captured(first + 1).toLongLong();
            times.append(((hours * 60 + minutes) * 60 + seconds) * 1000 + fractionToMs(m.captured(first + 2)));
            rest = rest.sliced(m.capturedLength()).trimmed();
        }
        if (times.isEmpty())
            continue; // not a lyric line

        QString lyric = rest.toString();
        lyric.remove(wordStampRe());
        lyric = lyric.simplified();

        for (qint64 t : std::as_const(times))
            pending.append({t, order++, lyric});
    }

    std::stable_sort(pending.begin(), pending.end(), [](const Pending &a, const Pending &b) {
        return a.time < b.time || (a.time == b.time && a.order < b.order);
    });

    result.lines.reserve(pending.size());
    for (const Pending &p : std::as_const(pending)) {
        // A positive offset makes lyrics appear sooner.
        result.lines.append({std::max<qint64>(0, p.time - result.offsetMs), p.text});
    }
    return result;
}

QString LrcParser::decode(const QByteArray &bytes)
{
    if (bytes.startsWith("\xFF\xFE") || bytes.startsWith("\xFE\xFF")) {
        QStringDecoder utf16(QStringDecoder::Utf16); // endianness from the BOM, which is dropped
        return utf16(bytes);
    }

    QStringDecoder utf8(QStringDecoder::Utf8);
    QString text = utf8(bytes);
    if (!utf8.hasError())
        return text;

    QStringDecoder local(QStringDecoder::System);
    return local(bytes);
}

int LrcParser::lineIndexAt(const QList<LyricLine> &lines, qint64 timeMs)
{
    // First line whose time is greater than timeMs; the one before it is current.
    const auto it = std::upper_bound(lines.cbegin(), lines.cend(), timeMs,
                                     [](qint64 t, const LyricLine &line) { return t < line.timeMs; });
    return int(std::distance(lines.cbegin(), it)) - 1;
}

} // namespace Waves
