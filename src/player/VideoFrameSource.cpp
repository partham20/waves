#include "player/VideoFrameSource.h"

#include <QMutexLocker>

#include <cstring>

namespace Waves {

namespace {
constexpr unsigned kMaxWidth = 3840;
constexpr unsigned kMaxHeight = 2160;
}

VideoFrameSource::VideoFrameSource(QObject *parent)
    : QObject(parent)
{
}

bool VideoFrameSource::hasVideo() const
{
    QMutexLocker locker(&m_mutex);
    return m_hasVideo;
}

QSize VideoFrameSource::frameSize() const
{
    QMutexLocker locker(&m_mutex);
    return m_hasVideo ? m_back.size() : QSize();
}

QImage VideoFrameSource::latestFrame() const
{
    QMutexLocker locker(&m_mutex);
    return m_front; // implicitly shared, cheap
}

unsigned VideoFrameSource::format(void **opaque, char *chroma, unsigned *width, unsigned *height,
                                  unsigned *pitches, unsigned *lines)
{
    auto *self = static_cast<VideoFrameSource *>(*opaque);

    // Ask libVLC to scale anything bigger than 4K down, keeping the shape.
    unsigned w = *width;
    unsigned h = *height;
    if (w > kMaxWidth || h > kMaxHeight) {
        const double scale = std::min(double(kMaxWidth) / w, double(kMaxHeight) / h);
        w = unsigned(w * scale) & ~1u;
        h = unsigned(h * scale) & ~1u;
    }
    std::memcpy(chroma, "RV32", 4); // 32-bit BGRX in memory = QImage::Format_RGB32
    *width = w;
    *height = h;
    pitches[0] = w * 4;
    lines[0] = h;

    {
        QMutexLocker locker(&self->m_mutex);
        self->m_back = QImage(int(w), int(h), QImage::Format_RGB32);
        self->m_back.fill(Qt::black);
        self->m_front = QImage();
        self->m_hasVideo = true;
    }
    QMetaObject::invokeMethod(self, &VideoFrameSource::hasVideoChanged, Qt::QueuedConnection);
    return 1;
}

void VideoFrameSource::cleanup(void *opaque)
{
    auto *self = static_cast<VideoFrameSource *>(opaque);
    {
        QMutexLocker locker(&self->m_mutex);
        self->m_back = QImage();
        self->m_front = QImage();
        self->m_hasVideo = false;
    }
    QMetaObject::invokeMethod(self, &VideoFrameSource::hasVideoChanged, Qt::QueuedConnection);
    QMetaObject::invokeMethod(self, &VideoFrameSource::frameReady, Qt::QueuedConnection);
}

void *VideoFrameSource::lock(void *opaque, void **planes)
{
    auto *self = static_cast<VideoFrameSource *>(opaque);
    self->m_mutex.lock();
    planes[0] = self->m_back.bits(); // detaches if the UI still holds this buffer
    return nullptr;
}

void VideoFrameSource::unlock(void *opaque, void *, void *const *)
{
    static_cast<VideoFrameSource *>(opaque)->m_mutex.unlock();
}

void VideoFrameSource::display(void *opaque, void *)
{
    auto *self = static_cast<VideoFrameSource *>(opaque);
    {
        QMutexLocker locker(&self->m_mutex);
        std::swap(self->m_front, self->m_back);
        if (self->m_back.size() != self->m_front.size())
            self->m_back = QImage(self->m_front.size(), QImage::Format_RGB32);
    }
    QMetaObject::invokeMethod(self, &VideoFrameSource::frameReady, Qt::QueuedConnection);
}

} // namespace Waves
