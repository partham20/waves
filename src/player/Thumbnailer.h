#pragma once

#include <QHash>
#include <QImage>
#include <QMutex>
#include <QObject>
#include <QQueue>
#include <QSet>
#include <QTimer>
#include <QUrl>

struct libvlc_instance_t;
struct libvlc_media_player_t;

namespace Waves {

// Makes small preview images for video files with libVLC, one at a time,
// and caches them as JPEGs. Ask with thumbnailUrl(); when one is ready,
// thumbnailReady(path) fires and thumbnailUrl() returns its file.
class Thumbnailer : public QObject
{
    Q_OBJECT
public:
    explicit Thumbnailer(QObject *parent = nullptr);
    ~Thumbnailer() override;

    static Thumbnailer *instance();

    // Cached thumbnail, or an empty URL (and the video is queued).
    QUrl thumbnailUrl(const QString &videoPath, qint64 durationMs = 0);

signals:
    void thumbnailReady(const QString &videoPath);

private:
    struct Job
    {
        QString path;
        qint64 durationMs = 0;
    };

    static unsigned format(void **opaque, char *chroma, unsigned *width, unsigned *height,
                           unsigned *pitches, unsigned *lines);
    static void *lock(void *opaque, void **planes);
    static void unlock(void *opaque, void *picture, void *const *planes);
    static void display(void *opaque, void *picture);

    QString cacheFile(const QString &videoPath) const;
    void startNext();
    void finish(bool ok);

    static Thumbnailer *s_instance;

    libvlc_instance_t *m_vlc = nullptr;
    libvlc_media_player_t *m_player = nullptr;
    QString m_cacheDir;
    QQueue<Job> m_queue;
    QSet<QString> m_queued;
    QSet<QString> m_failed;
    Job m_current;
    QTimer m_timeout;

    QMutex m_mutex; // guards the frame fields below, written on libVLC's thread
    QImage m_frame;
    int m_framesSeen = 0;
    bool m_captured = false;
};

} // namespace Waves
