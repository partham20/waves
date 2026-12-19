#include <QTest>

#include "lyrics/LrcParser.h"

using Waves::LrcParser;
using Waves::LyricLine;

class TestLrcParser : public QObject
{
    Q_OBJECT

private slots:
    void basicLines()
    {
        const auto r = LrcParser::parse(QStringLiteral(
            "[ti:Song]\n[ar:Someone]\n[00:01.50]First line\n[00:03.20] Second line \n"));
        QCOMPARE(r.title, QStringLiteral("Song"));
        QCOMPARE(r.artist, QStringLiteral("Someone"));
        QCOMPARE(r.lines.size(), 2);
        QCOMPARE(r.lines[0], (LyricLine{1500, QStringLiteral("First line")}));
        QCOMPARE(r.lines[1], (LyricLine{3200, QStringLiteral("Second line")}));
    }

    void fractionPrecision()
    {
        const auto r = LrcParser::parse(QStringLiteral("[00:01.5]a\n[00:02.05]b\n[00:03.123]c\n[00:04]d\n[00:05:20]e"));
        QCOMPARE(r.lines.size(), 5);
        QCOMPARE(r.lines[0].timeMs, 1500);
        QCOMPARE(r.lines[1].timeMs, 2050);
        QCOMPARE(r.lines[2].timeMs, 3123);
        QCOMPARE(r.lines[3].timeMs, 4000);
        QCOMPARE(r.lines[4].timeMs, 5200);
    }

    void multipleStampsAndSorting()
    {
        const auto r = LrcParser::parse(QStringLiteral("[00:10.00][00:30.00]Chorus\n[00:20.00]Verse\n"));
        QCOMPARE(r.lines.size(), 3);
        QCOMPARE(r.lines[0], (LyricLine{10000, QStringLiteral("Chorus")}));
        QCOMPARE(r.lines[1], (LyricLine{20000, QStringLiteral("Verse")}));
        QCOMPARE(r.lines[2], (LyricLine{30000, QStringLiteral("Chorus")}));
    }

    void offsetIsApplied()
    {
        const auto r = LrcParser::parse(QStringLiteral("[offset:+500]\n[00:02.00]x\n[00:00.20]y"));
        QCOMPARE(r.offsetMs, 500);
        QCOMPARE(r.lines[0].timeMs, 0);   // clamped
        QCOMPARE(r.lines[1].timeMs, 1500);

        const auto neg = LrcParser::parse(QStringLiteral("[offset:-250]\n[00:01.00]x"));
        QCOMPARE(neg.lines[0].timeMs, 1250);
    }

    void enhancedStampsAndBlankLines()
    {
        const auto r = LrcParser::parse(QStringLiteral("[00:01.00]<00:01.00>Hello <00:01.50>world\r\n[00:04.00]\r\n"));
        QCOMPARE(r.lines.size(), 2);
        QCOMPARE(r.lines[0].text, QStringLiteral("Hello world"));
        QCOMPARE(r.lines[1].text, QString());
    }

    void hoursAndLongMinutes()
    {
        const auto r = LrcParser::parse(QStringLiteral("[1:02:03.00]late\n[125:00.00]long"));
        QCOMPARE(r.lines[0].timeMs, qint64((62 * 60 + 3) * 1000));
        QCOMPARE(r.lines[1].timeMs, qint64(125 * 60 * 1000));
    }

    void notLyrics()
    {
        QVERIFY(!LrcParser::parse(QStringLiteral("just some text\nwithout stamps")).isSynced());
    }

    void lineIndexAt()
    {
        const QList<LyricLine> lines{{1000, "a"}, {2000, "b"}, {2000, "b2"}, {5000, "c"}};
        QCOMPARE(LrcParser::lineIndexAt(lines, 0), -1);
        QCOMPARE(LrcParser::lineIndexAt(lines, 999), -1);
        QCOMPARE(LrcParser::lineIndexAt(lines, 1000), 0);
        QCOMPARE(LrcParser::lineIndexAt(lines, 2500), 2);
        QCOMPARE(LrcParser::lineIndexAt(lines, 99999), 3);
        QCOMPARE(LrcParser::lineIndexAt({}, 100), -1);
    }

    void decoding()
    {
        const QString tamil = QString::fromUtf8("\xe0\xae\xaf\xe0\xae\xbe\xe0\xae\xb4\xe0\xaf\x8d");
        QCOMPARE(LrcParser::decode(tamil.toUtf8()), tamil);
        QCOMPARE(LrcParser::decode(QByteArray("\xEF\xBB\xBF") + tamil.toUtf8()), tamil);

        QByteArray utf16("\xFF\xFE");
        utf16.append(reinterpret_cast<const char *>(tamil.utf16()), tamil.size() * 2);
        QCOMPARE(LrcParser::decode(utf16), tamil);
    }
};

QTEST_GUILESS_MAIN(TestLrcParser)
#include "tst_lrcparser.moc"
