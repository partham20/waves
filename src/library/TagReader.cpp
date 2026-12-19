#include "library/TagReader.h"

#include <QDir>
#include <QFile>
#include <QFileInfo>

#include <taglib/attachedpictureframe.h>
#include <taglib/fileref.h>
#include <taglib/flacfile.h>
#include <taglib/flacpicture.h>
#include <taglib/id3v2tag.h>
#include <taglib/mp4file.h>
#include <taglib/mp4tag.h>
#include <taglib/mpegfile.h>
#include <taglib/opusfile.h>
#include <taglib/tag.h>
#include <taglib/tpropertymap.h>
#include <taglib/vorbisfile.h>
#include <taglib/xiphcomment.h>

namespace Waves {

namespace {

// TagLib takes wide strings on Windows and bytes elsewhere.
TagLib::FileName toFileName(const QString &path, QByteArray &storage)
{
#ifdef Q_OS_WIN
    Q_UNUSED(storage);
    return reinterpret_cast<const wchar_t *>(path.utf16());
#else
    storage = QFile::encodeName(path);
    return storage.constData();
#endif
}

QString fromTagLib(const TagLib::String &s)
{
    return QString::fromStdWString(s.toWString()).trimmed();
}

int leadingNumber(const QString &s)
{
    // "3/12" -> 3
    bool ok = false;
    const int n = s.section(QLatin1Char('/'), 0, 0).trimmed().toInt(&ok);
    return ok ? n : 0;
}

QByteArray toByteArray(const TagLib::ByteVector &v)
{
    return QByteArray(v.data(), int(v.size()));
}

QByteArray pictureFromList(const TagLib::List<TagLib::FLAC::Picture *> &pictures)
{
    QByteArray fallback;
    for (const auto *picture : pictures) {
        if (picture->type() == TagLib::FLAC::Picture::FrontCover)
            return toByteArray(picture->data());
        if (fallback.isEmpty())
            fallback = toByteArray(picture->data());
    }
    return fallback;
}

QByteArray coverFromId3(TagLib::ID3v2::Tag *tag)
{
    if (!tag)
        return {};
    const auto frames = tag->frameListMap()["APIC"];
    QByteArray fallback;
    for (auto *frame : frames) {
        auto *pic = dynamic_cast<TagLib::ID3v2::AttachedPictureFrame *>(frame);
        if (!pic)
            continue;
        if (pic->type() == TagLib::ID3v2::AttachedPictureFrame::FrontCover)
            return toByteArray(pic->picture());
        if (fallback.isEmpty())
            fallback = toByteArray(pic->picture());
    }
    return fallback;
}

QByteArray coverFromFolder(const QString &path)
{
    const QDir dir = QFileInfo(path).dir();
    static const QStringList names{
        QStringLiteral("cover"), QStringLiteral("folder"), QStringLiteral("front"), QStringLiteral("album")};
    const QStringList entries = dir.entryList({QStringLiteral("*.jpg"), QStringLiteral("*.jpeg"), QStringLiteral("*.png")},
                                              QDir::Files);
    for (const QString &entry : entries) {
        if (names.contains(QFileInfo(entry).completeBaseName(), Qt::CaseInsensitive)) {
            QFile f(dir.filePath(entry));
            if (f.open(QIODevice::ReadOnly))
                return f.readAll();
        }
    }
    return {};
}

} // namespace

QStringList TagReader::audioExtensions()
{
    return {QStringLiteral("mp3"), QStringLiteral("m4a"), QStringLiteral("aac"),
            QStringLiteral("flac"), QStringLiteral("ogg"), QStringLiteral("oga"), QStringLiteral("opus"),
            QStringLiteral("wav"), QStringLiteral("wma"), QStringLiteral("aiff"), QStringLiteral("aif"),
            QStringLiteral("ape"), QStringLiteral("wv"), QStringLiteral("mpc")};
}

bool TagReader::isAudioFile(const QString &path)
{
    static const QStringList exts = audioExtensions();
    return exts.contains(QFileInfo(path).suffix(), Qt::CaseInsensitive);
}

QStringList TagReader::videoExtensions()
{
    return {QStringLiteral("mp4"), QStringLiteral("mkv"), QStringLiteral("avi"), QStringLiteral("mov"),
            QStringLiteral("webm"), QStringLiteral("wmv"), QStringLiteral("m4v"), QStringLiteral("mpg"),
            QStringLiteral("mpeg"), QStringLiteral("ts"), QStringLiteral("m2ts"), QStringLiteral("flv"),
            QStringLiteral("3gp"), QStringLiteral("ogv")};
}

bool TagReader::isVideoFile(const QString &path)
{
    static const QStringList exts = videoExtensions();
    return exts.contains(QFileInfo(path).suffix(), Qt::CaseInsensitive);
}

qint64 TagReader::readDurationMs(const QString &path)
{
    QByteArray storage;
    TagLib::FileRef ref(toFileName(path, storage), true, TagLib::AudioProperties::Fast);
    if (!ref.isNull() && ref.audioProperties())
        return ref.audioProperties()->lengthInMilliseconds();
    return 0;
}

Track TagReader::readTrack(const QString &path)
{
    Track t;
    const QFileInfo info(path);
    t.path = info.absoluteFilePath();
    t.mtime = info.lastModified().toSecsSinceEpoch();

    QByteArray storage;
    TagLib::FileRef ref(toFileName(t.path, storage), true, TagLib::AudioProperties::Fast);
    if (!ref.isNull()) {
        if (auto *tag = ref.tag()) {
            t.title = fromTagLib(tag->title());
            t.artist = fromTagLib(tag->artist());
            t.album = fromTagLib(tag->album());
            t.trackNumber = int(tag->track());
            t.year = int(tag->year());

            const TagLib::PropertyMap props = ref.file()->properties();
            if (props.contains("ALBUMARTIST"))
                t.albumArtist = fromTagLib(props["ALBUMARTIST"].toString(", "));
            if (props.contains("DISCNUMBER"))
                t.discNumber = leadingNumber(fromTagLib(props["DISCNUMBER"].front()));
        }
        if (auto *props = ref.audioProperties())
            t.durationMs = props->lengthInMilliseconds();
    }

    if (t.title.isEmpty())
        t.title = info.completeBaseName();
    return t;
}

QByteArray TagReader::readCover(const QString &path)
{
    const QString ext = QFileInfo(path).suffix().toLower();
    QByteArray storage;
    const TagLib::FileName fn = toFileName(path, storage);
    QByteArray cover;

    if (ext == QLatin1String("mp3")) {
        TagLib::MPEG::File f(fn, false);
        if (f.isValid())
            cover = coverFromId3(f.ID3v2Tag());
    } else if (ext == QLatin1String("m4a") || ext == QLatin1String("mp4") || ext == QLatin1String("aac")) {
        TagLib::MP4::File f(fn, false);
        if (f.isValid() && f.tag() && f.tag()->contains("covr")) {
            const auto covers = f.tag()->item("covr").toCoverArtList();
            if (!covers.isEmpty())
                cover = toByteArray(covers.front().data());
        }
    } else if (ext == QLatin1String("flac")) {
        TagLib::FLAC::File f(fn, false);
        if (f.isValid()) {
            cover = pictureFromList(f.pictureList());
            if (cover.isEmpty() && f.xiphComment())
                cover = pictureFromList(f.xiphComment()->pictureList());
            if (cover.isEmpty())
                cover = coverFromId3(f.ID3v2Tag());
        }
    } else if (ext == QLatin1String("opus")) {
        TagLib::Ogg::Opus::File f(fn, false);
        if (f.isValid() && f.tag())
            cover = pictureFromList(f.tag()->pictureList());
    } else if (ext == QLatin1String("ogg") || ext == QLatin1String("oga")) {
        TagLib::Ogg::Vorbis::File f(fn, false);
        if (f.isValid() && f.tag())
            cover = pictureFromList(f.tag()->pictureList());
    }

    if (cover.isEmpty())
        cover = coverFromFolder(path);
    return cover;
}

QString TagReader::readEmbeddedLyrics(const QString &path)
{
    QByteArray storage;
    TagLib::FileRef ref(toFileName(path, storage), false);
    if (ref.isNull() || !ref.file())
        return {};
    const TagLib::PropertyMap props = ref.file()->properties();
    for (const char *key : {"LYRICS", "UNSYNCEDLYRICS"}) {
        if (props.contains(key)) {
            const QString text = fromTagLib(props[key].toString("\n"));
            if (!text.isEmpty())
                return text;
        }
    }
    return {};
}

QString Track::displayTitle() const
{
    return title.isEmpty() ? QFileInfo(path).completeBaseName() : title;
}

QString Track::displayArtist() const
{
    if (!artist.isEmpty())
        return artist;
    if (!albumArtist.isEmpty())
        return albumArtist;
    return QStringLiteral("Unknown artist");
}

QUrl Track::coverUrl() const
{
    return coverPath.isEmpty() ? QUrl() : QUrl::fromLocalFile(coverPath);
}

QString formatDuration(qint64 ms)
{
    if (ms <= 0)
        return QStringLiteral("0:00");
    const qint64 total = ms / 1000;
    const qint64 h = total / 3600;
    const qint64 m = (total / 60) % 60;
    const qint64 s = total % 60;
    if (h > 0)
        return QStringLiteral("%1:%2:%3").arg(h).arg(m, 2, 10, QLatin1Char('0')).arg(s, 2, 10, QLatin1Char('0'));
    return QStringLiteral("%1:%2").arg(m).arg(s, 2, 10, QLatin1Char('0'));
}

} // namespace Waves
