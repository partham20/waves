#include "player/Thumbnailer.h"

#include <QCryptographicHash>
#include <QDir>
#include <QFileInfo>
#include <QMutexLocker>
#include <QStandardPaths>

#include <cstring>

#include "player/vlc.h"

namespace Waves {

namespace {
constexpr unsigned kThumbWidth = 320;
constexpr int kSkipFrames = 2;      // the very first frames after a seek can be grey
constexpr int kTimeoutMs = 8000;
}

Thumbnailer *Thumbnailer::s_instance = nullptr;

Thumbnailer::Thumbnailer(QObject *parent)
    : QObject(parent)
{
    s_instance = this;
    m_cacheDir = QDir(QStandardPaths::writableLocation(QStandardPaths::CacheLocation)).filePath(QStringLiteral("thumbnails"));
    QDir().mkpath(m_cacheDir);

    const char *args[] = {"--no-audio", "--no-video-title-show", "--no-stats", "--quiet", "--no-osd", "--no-spu"};
    m_vlc = libvlc_new(int(std::size(args)), args);

    m_timeout.setSingleShot(true);
    m_timeout.setInterval(kTimeoutMs);
    connect(&m_timeout, &QTimer::timeout, this, [this] { finish(false); });
}

Thumbnailer::~Thumbnailer()
{
    m_timeout.stop();
    if (m_player) {
        libvlc_media_player_stop(m_player);
        libvlc_media_player_release(m_player);
    }
    if (m_vlc)
        libvlc_release(m_vlc);
    s_instance = nullptr;
}

Thumbnailer *Thumbnailer::instance()
{
    return s_instance;
}

QString Thumbnailer::cacheFile(const QString &videoPath) const
{
    const QFileInfo info(videoPath);
    // Include size and time so a replaced file gets a new thumbnail.
    const QByteArray key = (info.absoluteFilePath() + QString::number(info.size())
                            + QString::number(info.lastModified().toSecsSinceEpoch())).toUtf8();
    return QDir(m_cacheDir).filePath(QString::fromLatin1(QCryptographicHash::hash(key, QCryptographicHash::Sha1).toHex()) + QStringLiteral(".jpg"));
}

QUrl Thumbnailer::thumbnailUrl(const QString &videoPath, qint64 durationMs)
{
    const QString file = cacheFile(videoPath);
    if (QFileInfo::exists(file))
        return QUrl::fromLocalFile(file);
    if (m_vlc && !m_queued.contains(videoPath) && !m_failed.contains(videoPath)) {
        m_queued.insert(videoPath);
        m_queue.enqueue({videoPath, durationMs});
        if (!m_player)
            QMetaObject::invokeMethod(this, &Thumbnailer::startNext, Qt::QueuedConnection);
    }
    return {};
}

void Thumbnailer::startNext()
{
    if (m_player || m_queue.isEmpty())
        return;
    m_current = m_queue.dequeue();

    const QByteArray native = QDir::toNativeSeparators(m_current.path).toUtf8();
#if WAVES_LIBVLC_4
    libvlc_media_t *media = libvlc_media_new_path(native.constData());
#else
    libvlc_media_t *media = libvlc_media_new_path(m_vlc, native.constData());
#endif
    if (!media) {
        finish(false);
        return;
    }
    // Jump a little into the video so the picture isn't a black title card.
    const qint64 startMs = m_current.durationMs > 0 ? std::min<qint64>(m_current.durationMs / 10, 60000) : 5000;
    const QByteArray start = ":start-time=" + QByteArray::number(double(startMs) / 1000.0, 'f', 1);
    libvlc_media_add_option(media, start.constData());
    libvlc_media_add_option(media, ":no-audio");

    {
        QMutexLocker locker(&m_mutex);
        m_frame = QImage();
        m_framesSeen = 0;
        m_captured = false;
    }

    m_player = libvlc_media_player_new_from_media(media);
    libvlc_media_release(media);
    libvlc_video_set_callbacks(m_player, &Thumbnailer::lock, &Thumbnailer::unlock, &Thumbnailer::display, this);
    libvlc_video_set_format_callbacks(m_player, &Thumbnailer::format, nullptr);
    libvlc_media_player_play(m_player);
    m_timeout.start();
}

void Thumbnailer::finish(bool ok)
{
    m_timeout.stop();
    if (m_player) {
        libvlc_media_player_stop(m_player);
        libvlc_media_player_release(m_player);
        m_player = nullptr;
    }

    QImage frame;
    {
        QMutexLocker locker(&m_mutex);
        frame = m_frame;
        m_frame = QImage();
    }

    const QString path = m_current.path;
    m_queued.remove(path);
    if (ok && !frame.isNull() && frame.save(cacheFile(path), "JPG", 85))
        emit thumbnailReady(path);
    else
        m_failed.insert(path); // don't retry this run

    QMetaObject::invokeMethod(this, &Thumbnailer::startNext, Qt::QueuedConnection);
}

unsigned Thumbnailer::format(void **opaque, char *chroma, unsigned *width, unsigned *height,
                             unsigned *pitches, unsigned *lines)
{
    auto *self = static_cast<Thumbnailer *>(*opaque);
    const unsigned w = kThumbWidth;
    const unsigned h = std::max(2u, unsigned(double(*height) * w / std::max(1u, *width)) & ~1u);
    std::memcpy(chroma, "RV32", 4);
    *width = w;
    *height = h;
    pitches[0] = w * 4;
    lines[0] = h;
    QMutexLocker locker(&self->m_mutex);
    self->m_frame = QImage(int(w), int(h), QImage::Format_RGB32);
    return 1;
}

void *Thumbnailer::lock(void *opaque, void **planes)
{
    auto *self = static_cast<Thumbnailer *>(opaque);
    self->m_mutex.lock();
    planes[0] = self->m_frame.bits();
    return nullptr;
}

void Thumbnailer::unlock(void *opaque, void *, void *const *)
{
    static_cast<Thumbnailer *>(opaque)->m_mutex.unlock();
}

void Thumbnailer::display(void *opaque, void *)
{
    auto *self = static_cast<Thumbnailer *>(opaque);
    bool done = false;
    {
        QMutexLocker locker(&self->m_mutex);
        if (self->m_captured)
            return;
        if (++self->m_framesSeen > kSkipFrames) {
            self->m_captured = true;
            self->m_frame = self->m_frame.copy(); // keep this frame; libVLC may write the buffer again
            done = true;
        }
    }
    if (done)
        QMetaObject::invokeMethod(self, [self] { self->finish(true); }, Qt::QueuedConnection);
}

} // namespace Waves
