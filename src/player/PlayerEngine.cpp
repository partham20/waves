#include "player/PlayerEngine.h"

#include <QDir>
#include <QSettings>

#include <algorithm>
#include <iterator>

#include "library/Library.h"
#include "library/TrackModel.h"
#include "player/vlc.h"

namespace Waves {

namespace {

const libvlc_event_type_t kEvents[] = {
    libvlc_MediaPlayerOpening,
    libvlc_MediaPlayerPlaying,
    libvlc_MediaPlayerPaused,
    libvlc_MediaPlayerStopped,
    libvlc_MediaPlayerEndReached,
    libvlc_MediaPlayerEncounteredError,
    libvlc_MediaPlayerLengthChanged,
    libvlc_MediaPlayerESAdded,
    libvlc_MediaPlayerESDeleted,
    libvlc_MediaPlayerESSelected,
};

libvlc_media_t *mediaForPath(libvlc_instance_t *vlc, const QString &path)
{
    const QByteArray native = QDir::toNativeSeparators(path).toUtf8();
#if WAVES_LIBVLC_4
    Q_UNUSED(vlc);
    return libvlc_media_new_path(native.constData());
#else
    return libvlc_media_new_path(vlc, native.constData());
#endif
}

} // namespace

PlayerEngine::PlayerEngine(QObject *parent)
    : QObject(parent)
{
    const char *args[] = {
        "--no-video-title-show",
        "--no-snapshot-preview",
        "--no-stats",
        "--quiet",
    };
    m_vlc = libvlc_new(int(std::size(args)), args);
    if (!m_vlc) {
        m_error = tr("libVLC could not start. Check that the plugins folder sits next to Waves.");
        m_state = Error;
        return;
    }
    libvlc_set_user_agent(m_vlc, "Waves " WAVES_VERSION, "Waves/" WAVES_VERSION);
    libvlc_set_app_id(m_vlc, "org.waves.Waves", WAVES_VERSION, "waves");

    m_player = libvlc_media_player_new(m_vlc);

    // Draw video inside our own window instead of letting libVLC open one.
    libvlc_video_set_callbacks(m_player, &VideoFrameSource::lock, &VideoFrameSource::unlock,
                               &VideoFrameSource::display, &m_video);
    libvlc_video_set_format_callbacks(m_player, &VideoFrameSource::format, &VideoFrameSource::cleanup);
    connect(&m_video, &VideoFrameSource::hasVideoChanged, this, &PlayerEngine::hasVideoChanged);
    libvlc_event_manager_t *em = libvlc_media_player_event_manager(m_player);
    for (libvlc_event_type_t type : kEvents)
        libvlc_event_attach(em, type, &PlayerEngine::handleEvent, this);

    QSettings settings;
    m_volume = std::clamp(settings.value(QStringLiteral("player/volume"), 80).toInt(), 0, 100);
    m_shuffle = settings.value(QStringLiteral("player/shuffle"), false).toBool();
    m_repeat = RepeatMode(std::clamp(settings.value(QStringLiteral("player/repeat"), 0).toInt(), 0, 2));

    // Equalizer: 10 bands in libVLC 3.
    m_eqGains = QList<qreal>(int(libvlc_audio_equalizer_get_band_count()), 0.0);
    m_eqEnabled = settings.value(QStringLiteral("audio/eqEnabled"), false).toBool();
    m_eqPreset = settings.value(QStringLiteral("audio/eqPreset"), -1).toInt();
    m_eqPreamp = settings.value(QStringLiteral("audio/eqPreamp"), 0.0).toDouble();
    const QVariantList savedGains = settings.value(QStringLiteral("audio/eqGains")).toList();
    for (int i = 0; i < m_eqGains.size() && i < savedGains.size(); ++i)
        m_eqGains[i] = savedGains.at(i).toDouble();
    m_audioDevice = settings.value(QStringLiteral("audio/device")).toString();
    applyEqualizer();
    refreshAudioDevices();

    // Smooth position updates for the seek bar and lyrics.
    m_positionTimer.setInterval(100);
    connect(&m_positionTimer, &QTimer::timeout, this, &PlayerEngine::pollPosition);
}

PlayerEngine::~PlayerEngine()
{
    if (m_player) {
        libvlc_event_manager_t *em = libvlc_media_player_event_manager(m_player);
        for (libvlc_event_type_t type : kEvents)
            libvlc_event_detach(em, type, &PlayerEngine::handleEvent, this);
#if WAVES_LIBVLC_4
        libvlc_media_player_stop_async(m_player);
#else
        libvlc_media_player_stop(m_player);
#endif
        libvlc_media_player_release(m_player);
    }
    if (m_vlc)
        libvlc_release(m_vlc);
}

QString PlayerEngine::libvlcVersion() const
{
    return QString::fromUtf8(libvlc_get_version());
}

// Runs on a libVLC thread: copy what we need and hop to the Qt thread.
// Never call back into libVLC from here; that deadlocks.
void PlayerEngine::handleEvent(const libvlc_event_t *event, void *opaque)
{
    auto *self = static_cast<PlayerEngine *>(opaque);
    const int type = event->type;
    const qint64 length = (type == libvlc_MediaPlayerLengthChanged) ? qint64(event->u.media_player_length_changed.new_length) : 0;

    QMetaObject::invokeMethod(self, [self, type, length] {
        switch (type) {
        case libvlc_MediaPlayerOpening: self->setState(Opening); break;
        case libvlc_MediaPlayerPlaying:
            self->m_consecutiveErrors = 0;
            self->applyVolume(); // the audio output only exists once playing
            if (self->m_audioDevices.size() <= 1)
                self->refreshAudioDevices();
            self->applyAudioDevice();
            self->setState(Playing);
            break;
        case libvlc_MediaPlayerPaused: self->setState(Paused); break;
        case libvlc_MediaPlayerStopped:
            if (self->m_state != Error)
                self->setState(Stopped);
            break;
        case libvlc_MediaPlayerEndReached: self->onEndReached(); break;
        case libvlc_MediaPlayerEncounteredError:
            self->m_error = tr("Couldn't play \"%1\".").arg(self->title());
            emit self->errorChanged();
            self->setState(Error);
            // Skip broken files rather than stalling the queue, but give up
            // once every file in the queue has failed.
            if (++self->m_consecutiveErrors < self->m_queue.count()) {
                const int n = self->pickNextIndex(true);
                if (n >= 0 && n != self->m_queue.currentIndex())
                    self->startIndex(n);
            }
            break;
        case libvlc_MediaPlayerESAdded:
        case libvlc_MediaPlayerESDeleted:
        case libvlc_MediaPlayerESSelected:
            emit self->tracksChanged();
            break;
        case libvlc_MediaPlayerLengthChanged:
            if (length > 0 && length != self->m_duration) {
                self->m_duration = length;
                emit self->durationChanged();
            }
            break;
        }
    }, Qt::QueuedConnection);
}

void PlayerEngine::setState(State s)
{
    if (m_state == s)
        return;
    m_state = s;
    if (s == Playing)
        m_positionTimer.start();
    else
        m_positionTimer.stop();
    pollPosition();
    emit stateChanged();
}

void PlayerEngine::pollPosition()
{
    if (!m_player)
        return;
    const qint64 t = libvlc_media_player_get_time(m_player);
    if (t >= 0 && t != m_position) {
        m_position = t;
        emit positionChanged();
    }
}

QString PlayerEngine::title() const { return current() ? current()->displayTitle() : QString(); }
QString PlayerEngine::artist() const { return current() ? current()->displayArtist() : QString(); }
QString PlayerEngine::album() const { return current() ? current()->album : QString(); }
QString PlayerEngine::albumArtist() const
{
    if (!current())
        return {};
    return current()->albumArtist.isEmpty() ? current()->artist : current()->albumArtist;
}
QString PlayerEngine::path() const { return current() ? current()->path : QString(); }
QUrl PlayerEngine::coverUrl() const { return current() ? current()->coverUrl() : QUrl(); }

void PlayerEngine::playTracks(const QList<Track> &tracks, int start)
{
    if (tracks.isEmpty())
        return;
    m_history.clear();
    m_queue.setTracks(tracks, -1);
    startIndex(std::clamp(start, 0, int(tracks.size()) - 1));
}

static TrackModel *asTrackModel(QObject *o)
{
    return qobject_cast<TrackModel *>(o);
}

void PlayerEngine::playFromModel(QObject *trackModel, int row)
{
    if (auto *m = asTrackModel(trackModel))
        playTracks(m->tracks(), row);
}

void PlayerEngine::shuffleModel(QObject *trackModel)
{
    auto *m = asTrackModel(trackModel);
    if (!m || m->tracks().isEmpty())
        return;
    setShuffle(true);
    playTracks(m->tracks(), std::uniform_int_distribution<int>(0, int(m->tracks().size()) - 1)(m_rng));
}

void PlayerEngine::queueNextFromModel(QObject *trackModel, int row)
{
    auto *m = asTrackModel(trackModel);
    if (!m || row < 0 || row >= m->tracks().size())
        return;
    if (!hasTrack()) {
        playTracks({m->tracks().at(row)}, 0);
        return;
    }
    m_queue.insertNext(m->tracks().at(row));
}

void PlayerEngine::appendFromModel(QObject *trackModel, int row)
{
    auto *m = asTrackModel(trackModel);
    if (!m || row < 0 || row >= m->tracks().size())
        return;
    if (!hasTrack()) {
        playTracks({m->tracks().at(row)}, 0);
        return;
    }
    m_queue.append({m->tracks().at(row)});
}

void PlayerEngine::openFiles(const QList<QUrl> &urls)
{
    QList<Track> tracks;
    Library *lib = Library::instance();
    for (const QUrl &url : urls) {
        if (!url.isLocalFile())
            continue;
        const QString p = url.toLocalFile();
        if (lib)
            tracks.append(lib->trackForPath(p));
        else {
            Track t;
            t.path = p;
            tracks.append(t);
        }
    }
    playTracks(tracks, 0);
}

void PlayerEngine::playQueueIndex(int index)
{
    if (m_queue.at(index))
        startIndex(index);
}

void PlayerEngine::removeFromQueue(int index)
{
    const bool wasCurrent = index == m_queue.currentIndex();
    m_queue.removeAt(index);
    m_history.clear();
    if (wasCurrent) {
        if (m_queue.at(index))
            startIndex(index);
        else
            stop();
    }
}

void PlayerEngine::moveInQueue(int from, int to)
{
    m_queue.move(from, to);
    m_history.clear();
}

void PlayerEngine::startIndex(int index)
{
    const Track *track = m_queue.at(index);
    if (!m_player || !track)
        return;

    if (m_queue.currentIndex() >= 0 && m_queue.currentIndex() != index)
        m_history.append(m_queue.currentIndex());
    m_queue.setCurrentIndex(index);

    libvlc_media_t *media = mediaForPath(m_vlc, track->path);
    if (!media) {
        m_error = tr("Couldn't open \"%1\".").arg(track->displayTitle());
        emit errorChanged();
        return;
    }
    libvlc_media_player_set_media(m_player, media);
    libvlc_media_release(media);

    if (!m_error.isEmpty()) {
        m_error.clear();
        emit errorChanged();
    }
    m_position = 0;
    m_duration = track->durationMs;
    emit positionChanged();
    emit durationChanged();
    emit currentTrackChanged();

    libvlc_media_player_play(m_player);
    applyVolume();
    if (!qFuzzyCompare(m_rate, 1.0))
        libvlc_media_player_set_rate(m_player, float(m_rate));
    emit tracksChanged();
}

void PlayerEngine::togglePlayPause()
{
    if (!m_player)
        return;
    if (m_state == Playing || m_state == Opening)
        pause();
    else
        play();
}

void PlayerEngine::play()
{
    if (!m_player)
        return;
    if (m_state == Paused) {
        libvlc_media_player_set_pause(m_player, 0);
    } else if (hasTrack()) {
        startIndex(m_queue.currentIndex());
    } else if (m_queue.count() > 0) {
        startIndex(0);
    }
}

void PlayerEngine::pause()
{
    if (m_player)
        libvlc_media_player_set_pause(m_player, 1);
}

void PlayerEngine::stop()
{
    if (!m_player)
        return;
#if WAVES_LIBVLC_4
    libvlc_media_player_stop_async(m_player);
#else
    libvlc_media_player_stop(m_player);
#endif
    m_position = 0;
    emit positionChanged();
}

int PlayerEngine::pickNextIndex(bool userAction)
{
    const int count = m_queue.count();
    const int cur = m_queue.currentIndex();
    if (count == 0)
        return -1;
    if (m_repeat == RepeatOne && !userAction)
        return cur;
    if (m_shuffle && count > 1) {
        int n = cur;
        while (n == cur)
            n = std::uniform_int_distribution<int>(0, count - 1)(m_rng);
        return n;
    }
    if (cur + 1 < count)
        return cur + 1;
    return m_repeat == RepeatOff ? -1 : 0;
}

void PlayerEngine::onEndReached()
{
    const int n = pickNextIndex(false);
    if (n < 0) {
        setState(Stopped);
        m_position = 0;
        emit positionChanged();
        return;
    }
    startIndex(n);
}

void PlayerEngine::next()
{
    const int n = pickNextIndex(true);
    if (n >= 0)
        startIndex(n);
}

void PlayerEngine::previous()
{
    // Like most players: restart the song unless we're near its start.
    if (m_position > 3000 || m_queue.currentIndex() < 0) {
        seek(0);
        return;
    }
    if (m_shuffle && !m_history.isEmpty()) {
        const int prev = m_history.takeLast();
        m_queue.setCurrentIndex(-1); // don't record this jump in history
        startIndex(prev);
        return;
    }
    const int cur = m_queue.currentIndex();
    if (cur > 0)
        startIndex(cur - 1);
    else
        seek(0);
}

void PlayerEngine::seek(qint64 ms)
{
    if (!m_player)
        return;
    ms = std::max<qint64>(0, ms);
#if WAVES_LIBVLC_4
    libvlc_media_player_set_time(m_player, ms, false);
#else
    libvlc_media_player_set_time(m_player, ms);
#endif
    m_position = ms;
    emit positionChanged();
}

void PlayerEngine::setVolume(int v)
{
    v = std::clamp(v, 0, 100);
    if (v == m_volume)
        return;
    m_volume = v;
    QSettings().setValue(QStringLiteral("player/volume"), v);
    applyVolume();
    emit volumeChanged();
}

void PlayerEngine::setMuted(bool m)
{
    if (m == m_muted)
        return;
    m_muted = m;
    applyVolume();
    emit volumeChanged();
}

void PlayerEngine::applyVolume()
{
    if (m_player)
        libvlc_audio_set_volume(m_player, m_muted ? 0 : m_volume);
}

void PlayerEngine::setShuffle(bool s)
{
    if (s == m_shuffle)
        return;
    m_shuffle = s;
    m_history.clear();
    QSettings().setValue(QStringLiteral("player/shuffle"), s);
    emit shuffleChanged();
}

void PlayerEngine::setRepeat(RepeatMode r)
{
    if (r == m_repeat)
        return;
    m_repeat = r;
    QSettings().setValue(QStringLiteral("player/repeat"), int(r));
    emit repeatChanged();
}

void PlayerEngine::cycleRepeat()
{
    setRepeat(RepeatMode((int(m_repeat) + 1) % 3));
}

void PlayerEngine::setRate(qreal rate)
{
    rate = std::clamp(rate, 0.25, 4.0);
    if (qFuzzyCompare(rate, m_rate))
        return;
    m_rate = rate;
    if (m_player)
        libvlc_media_player_set_rate(m_player, float(rate));
    emit rateChanged();
}

#if !WAVES_LIBVLC_4
namespace {
QVariantList describe(libvlc_track_description_t *list, bool keepDisable)
{
    QVariantList result;
    for (auto *t = list; t; t = t->p_next) {
        if (t->i_id < 0 && !keepDisable)
            continue;
        const QString name = t->i_id < 0 ? PlayerEngine::tr("Off") : QString::fromUtf8(t->psz_name ? t->psz_name : "");
        result.append(QVariantMap{{QStringLiteral("id"), t->i_id}, {QStringLiteral("name"), name}});
    }
    libvlc_track_description_list_release(list);
    return result;
}
} // namespace
#endif

QVariantList PlayerEngine::audioTracks() const
{
#if WAVES_LIBVLC_4
    return {}; // TODO: libvlc_media_player_get_tracklist when moving to libVLC 4
#else
    return m_player ? describe(libvlc_audio_get_track_description(m_player), false) : QVariantList();
#endif
}

QVariantList PlayerEngine::subtitleTracks() const
{
#if WAVES_LIBVLC_4
    return {};
#else
    if (!m_player)
        return {};
    QVariantList list = describe(libvlc_video_get_spu_description(m_player), true);
    if (list.isEmpty())
        list.append(QVariantMap{{QStringLiteral("id"), -1}, {QStringLiteral("name"), tr("Off")}});
    return list;
#endif
}

int PlayerEngine::audioTrack() const
{
#if WAVES_LIBVLC_4
    return -1;
#else
    return m_player ? libvlc_audio_get_track(m_player) : -1;
#endif
}

void PlayerEngine::setAudioTrack(int id)
{
#if !WAVES_LIBVLC_4
    if (m_player && libvlc_audio_set_track(m_player, id) == 0)
        emit tracksChanged();
#else
    Q_UNUSED(id);
#endif
}

int PlayerEngine::subtitleTrack() const
{
#if WAVES_LIBVLC_4
    return -1;
#else
    return m_player ? libvlc_video_get_spu(m_player) : -1;
#endif
}

void PlayerEngine::setSubtitleTrack(int id)
{
#if !WAVES_LIBVLC_4
    if (m_player && libvlc_video_set_spu(m_player, id) == 0)
        emit tracksChanged();
#else
    Q_UNUSED(id);
#endif
}

void PlayerEngine::addSubtitleFile(const QUrl &url)
{
    if (!m_player || !url.isValid())
        return;
    const QByteArray uri = url.toEncoded();
    libvlc_media_player_add_slave(m_player, libvlc_media_slave_type_subtitle, uri.constData(), true);
}

// --- Equalizer -------------------------------------------------------------

QStringList PlayerEngine::equalizerPresets() const
{
    QStringList names;
    const unsigned n = libvlc_audio_equalizer_get_preset_count();
    for (unsigned i = 0; i < n; ++i)
        names.append(QString::fromUtf8(libvlc_audio_equalizer_get_preset_name(i)));
    return names;
}

QStringList PlayerEngine::equalizerBandLabels() const
{
    QStringList labels;
    const unsigned n = libvlc_audio_equalizer_get_band_count();
    for (unsigned i = 0; i < n; ++i) {
        const float hz = libvlc_audio_equalizer_get_band_frequency(i);
        labels.append(hz >= 1000 ? QStringLiteral("%1k").arg(double(hz) / 1000.0, 0, 'g', 2)
                                 : QString::number(qRound(hz)));
    }
    return labels;
}

QVariantList PlayerEngine::equalizerGains() const
{
    QVariantList list;
    for (qreal g : m_eqGains)
        list.append(g);
    return list;
}

void PlayerEngine::setEqualizerEnabled(bool on)
{
    if (on == m_eqEnabled)
        return;
    m_eqEnabled = on;
    applyEqualizer();
    saveEqualizer();
    emit equalizerChanged();
}

void PlayerEngine::setEqualizerPreamp(qreal db)
{
    db = std::clamp(db, -20.0, 20.0);
    if (qFuzzyCompare(db + 100, m_eqPreamp + 100))
        return;
    m_eqPreamp = db;
    m_eqPreset = -1;
    applyEqualizer();
    saveEqualizer();
    emit equalizerChanged();
}

void PlayerEngine::applyEqualizerPreset(int index)
{
    libvlc_equalizer_t *eq = libvlc_audio_equalizer_new_from_preset(unsigned(index));
    if (!eq)
        return;
    m_eqPreamp = libvlc_audio_equalizer_get_preamp(eq);
    for (int i = 0; i < m_eqGains.size(); ++i)
        m_eqGains[i] = libvlc_audio_equalizer_get_amp_at_index(eq, unsigned(i));
    libvlc_audio_equalizer_release(eq);
    m_eqPreset = index;
    m_eqEnabled = true;
    applyEqualizer();
    saveEqualizer();
    emit equalizerChanged();
}

void PlayerEngine::setEqualizerBand(int band, qreal db)
{
    if (band < 0 || band >= m_eqGains.size())
        return;
    m_eqGains[band] = std::clamp(db, -20.0, 20.0);
    m_eqPreset = -1;
    applyEqualizer();
    saveEqualizer();
    emit equalizerChanged();
}

void PlayerEngine::applyEqualizer()
{
    if (!m_player)
        return;
    if (!m_eqEnabled) {
        libvlc_media_player_set_equalizer(m_player, nullptr);
        return;
    }
    libvlc_equalizer_t *eq = libvlc_audio_equalizer_new();
    if (!eq)
        return;
    libvlc_audio_equalizer_set_preamp(eq, float(m_eqPreamp));
    for (int i = 0; i < m_eqGains.size(); ++i)
        libvlc_audio_equalizer_set_amp_at_index(eq, float(m_eqGains.at(i)), unsigned(i));
    libvlc_media_player_set_equalizer(m_player, eq); // the player keeps its own copy
    libvlc_audio_equalizer_release(eq);
}

void PlayerEngine::saveEqualizer()
{
    QSettings settings;
    settings.setValue(QStringLiteral("audio/eqEnabled"), m_eqEnabled);
    settings.setValue(QStringLiteral("audio/eqPreset"), m_eqPreset);
    settings.setValue(QStringLiteral("audio/eqPreamp"), m_eqPreamp);
    settings.setValue(QStringLiteral("audio/eqGains"), equalizerGains());
}

// --- Audio output device -----------------------------------------------------

void PlayerEngine::refreshAudioDevices()
{
    QVariantList devices{QVariantMap{{QStringLiteral("id"), QString()}, {QStringLiteral("name"), tr("System default")}}};
    if (m_player) {
        libvlc_audio_output_device_t *list = libvlc_audio_output_device_enum(m_player);
        for (auto *d = list; d; d = d->p_next) {
            const QString id = QString::fromUtf8(d->psz_device ? d->psz_device : "");
            if (id.isEmpty())
                continue;
            const QString name = QString::fromUtf8(d->psz_description ? d->psz_description : d->psz_device);
            devices.append(QVariantMap{{QStringLiteral("id"), id}, {QStringLiteral("name"), name}});
        }
        if (list)
            libvlc_audio_output_device_list_release(list);
    }
    if (devices != m_audioDevices) {
        m_audioDevices = devices;
        emit audioDevicesChanged();
    }
}

void PlayerEngine::setAudioDevice(const QString &id)
{
    if (id == m_audioDevice)
        return;
    m_audioDevice = id;
    QSettings().setValue(QStringLiteral("audio/device"), id);
    applyAudioDevice();
    emit audioDeviceChanged();
}

void PlayerEngine::applyAudioDevice()
{
    if (!m_player || m_audioDevice.isEmpty())
        return;
    const QByteArray id = m_audioDevice.toUtf8();
#if WAVES_LIBVLC_4
    libvlc_audio_output_device_set(m_player, id.constData());
#else
    libvlc_audio_output_device_set(m_player, nullptr, id.constData());
#endif
}

} // namespace Waves
