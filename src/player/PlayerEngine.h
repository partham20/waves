#pragma once

#include <QObject>
#include <QTimer>
#include <QUrl>

#include <random>

#include "library/Track.h"
#include "player/QueueModel.h"
#include "player/VideoFrameSource.h"

struct libvlc_instance_t;
struct libvlc_media_player_t;
struct libvlc_event_t;

namespace Waves {

class TrackModel;

// Plays the queue through libVLC. Exposed to QML as the "Player" singleton.
// libVLC calls back on its own threads; every callback is forwarded to the
// Qt thread before touching state.
class PlayerEngine : public QObject
{
    Q_OBJECT
    Q_PROPERTY(State state READ state NOTIFY stateChanged)
    Q_PROPERTY(bool playing READ playing NOTIFY stateChanged)
    Q_PROPERTY(bool hasTrack READ hasTrack NOTIFY currentTrackChanged)
    Q_PROPERTY(QString title READ title NOTIFY currentTrackChanged)
    Q_PROPERTY(QString artist READ artist NOTIFY currentTrackChanged)
    Q_PROPERTY(QString album READ album NOTIFY currentTrackChanged)
    Q_PROPERTY(QString albumArtist READ albumArtist NOTIFY currentTrackChanged)
    Q_PROPERTY(QString path READ path NOTIFY currentTrackChanged)
    Q_PROPERTY(QUrl coverUrl READ coverUrl NOTIFY currentTrackChanged)
    Q_PROPERTY(qint64 position READ position NOTIFY positionChanged)
    Q_PROPERTY(qint64 duration READ duration NOTIFY durationChanged)
    Q_PROPERTY(int volume READ volume WRITE setVolume NOTIFY volumeChanged)
    Q_PROPERTY(bool muted READ muted WRITE setMuted NOTIFY volumeChanged)
    Q_PROPERTY(bool shuffle READ shuffle WRITE setShuffle NOTIFY shuffleChanged)
    Q_PROPERTY(RepeatMode repeat READ repeat WRITE setRepeat NOTIFY repeatChanged)
    Q_PROPERTY(QueueModel *queue READ queue CONSTANT)
    Q_PROPERTY(QString errorString READ errorString NOTIFY errorChanged)
    Q_PROPERTY(QString libvlcVersion READ libvlcVersion CONSTANT)
    Q_PROPERTY(QObject *video READ video CONSTANT)
    Q_PROPERTY(bool hasVideo READ hasVideo NOTIFY hasVideoChanged)
    Q_PROPERTY(qreal rate READ rate WRITE setRate NOTIFY rateChanged)
    Q_PROPERTY(QVariantList audioTracks READ audioTracks NOTIFY tracksChanged)
    Q_PROPERTY(QVariantList subtitleTracks READ subtitleTracks NOTIFY tracksChanged)
    Q_PROPERTY(int audioTrack READ audioTrack WRITE setAudioTrack NOTIFY tracksChanged)
    Q_PROPERTY(int subtitleTrack READ subtitleTrack WRITE setSubtitleTrack NOTIFY tracksChanged)

    // Audio settings
    Q_PROPERTY(bool equalizerEnabled READ equalizerEnabled WRITE setEqualizerEnabled NOTIFY equalizerChanged)
    Q_PROPERTY(QStringList equalizerPresets READ equalizerPresets CONSTANT)
    Q_PROPERTY(QStringList equalizerBandLabels READ equalizerBandLabels CONSTANT)
    Q_PROPERTY(QVariantList equalizerGains READ equalizerGains NOTIFY equalizerChanged)
    Q_PROPERTY(qreal equalizerPreamp READ equalizerPreamp WRITE setEqualizerPreamp NOTIFY equalizerChanged)
    Q_PROPERTY(int equalizerPreset READ equalizerPreset NOTIFY equalizerChanged)
    Q_PROPERTY(QVariantList audioDevices READ audioDevices NOTIFY audioDevicesChanged)
    Q_PROPERTY(QString audioDevice READ audioDevice WRITE setAudioDevice NOTIFY audioDeviceChanged)

public:
    enum State { Stopped, Opening, Playing, Paused, Error };
    Q_ENUM(State)
    enum RepeatMode { RepeatOff, RepeatAll, RepeatOne };
    Q_ENUM(RepeatMode)

    explicit PlayerEngine(QObject *parent = nullptr);
    ~PlayerEngine() override;

    bool isReady() const { return m_player != nullptr; }

    State state() const { return m_state; }
    bool playing() const { return m_state == Playing || m_state == Opening; }
    bool hasTrack() const { return current() != nullptr; }
    QString title() const;
    QString artist() const;
    QString album() const;
    QString albumArtist() const;
    QString path() const;
    QUrl coverUrl() const;
    qint64 position() const { return m_position; }
    qint64 duration() const { return m_duration; }
    int volume() const { return m_volume; }
    void setVolume(int v);
    bool muted() const { return m_muted; }
    void setMuted(bool m);
    bool shuffle() const { return m_shuffle; }
    void setShuffle(bool s);
    RepeatMode repeat() const { return m_repeat; }
    void setRepeat(RepeatMode r);
    QueueModel *queue() { return &m_queue; }
    QString errorString() const { return m_error; }
    QString libvlcVersion() const;

    QObject *video() { return &m_video; }
    bool hasVideo() const { return m_video.hasVideo(); }
    qreal rate() const { return m_rate; }
    void setRate(qreal rate);

    // Each entry: { id, name }. Subtitles include { id: -1, name: "Off" }.
    QVariantList audioTracks() const;
    QVariantList subtitleTracks() const;
    int audioTrack() const;
    void setAudioTrack(int id);
    int subtitleTrack() const;
    void setSubtitleTrack(int id);
    Q_INVOKABLE void addSubtitleFile(const QUrl &url);

    bool equalizerEnabled() const { return m_eqEnabled; }
    void setEqualizerEnabled(bool on);
    QStringList equalizerPresets() const;
    QStringList equalizerBandLabels() const;
    QVariantList equalizerGains() const;
    qreal equalizerPreamp() const { return m_eqPreamp; }
    void setEqualizerPreamp(qreal db);
    int equalizerPreset() const { return m_eqPreset; } // -1 = custom
    Q_INVOKABLE void applyEqualizerPreset(int index);
    Q_INVOKABLE void setEqualizerBand(int band, qreal db);

    // Each entry: { id, name }; the first is { id: "", name: "System default" }.
    QVariantList audioDevices() const { return m_audioDevices; }
    QString audioDevice() const { return m_audioDevice; }
    void setAudioDevice(const QString &id);
    Q_INVOKABLE void refreshAudioDevices();

    void playTracks(const QList<Track> &tracks, int startIndex);

    Q_INVOKABLE void playFromModel(QObject *trackModel, int row);
    Q_INVOKABLE void shuffleModel(QObject *trackModel);
    Q_INVOKABLE void queueNextFromModel(QObject *trackModel, int row);
    Q_INVOKABLE void appendFromModel(QObject *trackModel, int row);
    Q_INVOKABLE void playQueueIndex(int index);
    Q_INVOKABLE void removeFromQueue(int index);
    Q_INVOKABLE void moveInQueue(int from, int to);
    Q_INVOKABLE void openFiles(const QList<QUrl> &urls);

public slots:
    void togglePlayPause();
    void play();
    void pause();
    void stop();
    void next();
    void previous();
    void seek(qint64 ms);
    void cycleRepeat();

signals:
    void stateChanged();
    void currentTrackChanged();
    void positionChanged();
    void durationChanged();
    void volumeChanged();
    void shuffleChanged();
    void repeatChanged();
    void errorChanged();
    void hasVideoChanged();
    void rateChanged();
    void tracksChanged();
    void equalizerChanged();
    void audioDevicesChanged();
    void audioDeviceChanged();

private:
    static void handleEvent(const libvlc_event_t *event, void *opaque);
    const Track *current() const { return m_queue.at(m_queue.currentIndex()); }
    void startIndex(int index);
    void setState(State s);
    void onEndReached();
    void pollPosition();
    int pickNextIndex(bool userAction);
    void applyVolume();
    void applyEqualizer();
    void applyAudioDevice();
    void saveEqualizer();

    libvlc_instance_t *m_vlc = nullptr;
    libvlc_media_player_t *m_player = nullptr;
    QueueModel m_queue;
    VideoFrameSource m_video;
    qreal m_rate = 1.0;
    bool m_eqEnabled = false;
    int m_eqPreset = -1;
    qreal m_eqPreamp = 0;
    QList<qreal> m_eqGains;
    QVariantList m_audioDevices;
    QString m_audioDevice;
    QList<int> m_history; // indexes played, for Previous in shuffle mode
    QTimer m_positionTimer;
    State m_state = Stopped;
    qint64 m_position = 0;
    qint64 m_duration = 0;
    int m_volume = 80;
    bool m_muted = false;
    bool m_shuffle = false;
    RepeatMode m_repeat = RepeatOff;
    QString m_error;
    int m_consecutiveErrors = 0;
    std::mt19937 m_rng{std::random_device{}()};
};

} // namespace Waves
