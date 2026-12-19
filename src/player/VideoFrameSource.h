#pragma once

#include <QImage>
#include <QMutex>
#include <QObject>
#include <QSize>

namespace Waves {

// Receives decoded video frames from libVLC (its "vmem" callbacks) so Waves
// can draw them inside the QML window. Frames arrive on a libVLC thread;
// readers take a copy of the latest one under the mutex.
class VideoFrameSource : public QObject
{
    Q_OBJECT
    Q_PROPERTY(bool hasVideo READ hasVideo NOTIFY hasVideoChanged)
    Q_PROPERTY(QSize frameSize READ frameSize NOTIFY hasVideoChanged)

public:
    explicit VideoFrameSource(QObject *parent = nullptr);

    bool hasVideo() const;
    QSize frameSize() const;
    QImage latestFrame() const;

    // libVLC callbacks; opaque is the VideoFrameSource.
    static unsigned format(void **opaque, char *chroma, unsigned *width, unsigned *height,
                           unsigned *pitches, unsigned *lines);
    static void cleanup(void *opaque);
    static void *lock(void *opaque, void **planes);
    static void unlock(void *opaque, void *picture, void *const *planes);
    static void display(void *opaque, void *picture);

signals:
    void frameReady();
    void hasVideoChanged();

private:
    mutable QMutex m_mutex;
    QImage m_back;   // libVLC decodes into this one
    QImage m_front;  // the last complete frame, for drawing
    bool m_hasVideo = false;
};

} // namespace Waves
