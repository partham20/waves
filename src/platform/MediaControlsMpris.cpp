// Linux: MPRIS over D-Bus (org.mpris.MediaPlayer2), which desktop media
// keys, the GNOME/KDE media widgets and playerctl all talk to.
#include "platform/MediaControls.h"

#include <QCoreApplication>
#include <QDBusAbstractAdaptor>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusObjectPath>
#include <QGuiApplication>
#include <QVariantMap>

#include "player/PlayerEngine.h"

namespace Waves {

namespace {

const QString kPath = QStringLiteral("/org/mpris/MediaPlayer2");

class MprisRoot : public QDBusAbstractAdaptor
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.mpris.MediaPlayer2")
    Q_PROPERTY(bool CanQuit READ canQuit)
    Q_PROPERTY(bool CanRaise READ canRaise)
    Q_PROPERTY(bool HasTrackList READ hasTrackList)
    Q_PROPERTY(QString Identity READ identity)
    Q_PROPERTY(QString DesktopEntry READ desktopEntry)
    Q_PROPERTY(QStringList SupportedUriSchemes READ schemes)
    Q_PROPERTY(QStringList SupportedMimeTypes READ mimeTypes)

public:
    explicit MprisRoot(QObject *parent) : QDBusAbstractAdaptor(parent) {}
    bool canQuit() const { return true; }
    bool canRaise() const { return false; }
    bool hasTrackList() const { return false; }
    QString identity() const { return QStringLiteral("Waves"); }
    QString desktopEntry() const { return QStringLiteral("waves"); }
    QStringList schemes() const { return {QStringLiteral("file")}; }
    QStringList mimeTypes() const { return {QStringLiteral("audio/mpeg"), QStringLiteral("audio/flac"), QStringLiteral("video/mp4")}; }

public slots:
    void Raise() {}
    void Quit() { QCoreApplication::quit(); }
};

class MprisPlayer : public QDBusAbstractAdaptor
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.mpris.MediaPlayer2.Player")
    Q_PROPERTY(QString PlaybackStatus READ playbackStatus)
    Q_PROPERTY(QVariantMap Metadata READ metadata)
    Q_PROPERTY(double Volume READ volume WRITE setVolume)
    Q_PROPERTY(qlonglong Position READ position)
    Q_PROPERTY(double Rate READ rate)
    Q_PROPERTY(double MinimumRate READ rate)
    Q_PROPERTY(double MaximumRate READ rate)
    Q_PROPERTY(bool CanGoNext READ yes)
    Q_PROPERTY(bool CanGoPrevious READ yes)
    Q_PROPERTY(bool CanPlay READ yes)
    Q_PROPERTY(bool CanPause READ yes)
    Q_PROPERTY(bool CanSeek READ yes)
    Q_PROPERTY(bool CanControl READ yes)

public:
    MprisPlayer(QObject *parent, PlayerEngine *player) : QDBusAbstractAdaptor(parent), m_player(player) {}

    QString playbackStatus() const
    {
        switch (m_player->state()) {
        case PlayerEngine::Playing:
        case PlayerEngine::Opening: return QStringLiteral("Playing");
        case PlayerEngine::Paused: return QStringLiteral("Paused");
        default: return QStringLiteral("Stopped");
        }
    }

    QVariantMap metadata() const
    {
        if (!m_player->hasTrack())
            return {};
        QVariantMap m;
        m.insert(QStringLiteral("mpris:trackid"), QVariant::fromValue(QDBusObjectPath(QStringLiteral("/org/waves/track/%1").arg(qHash(m_player->path())))));
        m.insert(QStringLiteral("mpris:length"), m_player->duration() * 1000);
        m.insert(QStringLiteral("xesam:title"), m_player->title());
        m.insert(QStringLiteral("xesam:artist"), QStringList{m_player->artist()});
        m.insert(QStringLiteral("xesam:album"), m_player->album());
        m.insert(QStringLiteral("xesam:url"), QUrl::fromLocalFile(m_player->path()).toString());
        if (m_player->coverUrl().isValid())
            m.insert(QStringLiteral("mpris:artUrl"), m_player->coverUrl().toString());
        return m;
    }

    double volume() const { return m_player->volume() / 100.0; }
    void setVolume(double v) { m_player->setVolume(int(v * 100)); }
    qlonglong position() const { return m_player->position() * 1000; }
    double rate() const { return 1.0; }
    bool yes() const { return true; }

    void notify()
    {
        QDBusMessage signal = QDBusMessage::createSignal(kPath, QStringLiteral("org.freedesktop.DBus.Properties"),
                                                         QStringLiteral("PropertiesChanged"));
        signal << QStringLiteral("org.mpris.MediaPlayer2.Player")
               << QVariantMap{{QStringLiteral("PlaybackStatus"), playbackStatus()}, {QStringLiteral("Metadata"), metadata()}}
               << QStringList();
        QDBusConnection::sessionBus().send(signal);
    }

public slots:
    void Next() { m_player->next(); }
    void Previous() { m_player->previous(); }
    void Pause() { m_player->pause(); }
    void PlayPause() { m_player->togglePlayPause(); }
    void Stop() { m_player->stop(); }
    void Play() { m_player->play(); }
    void Seek(qlonglong offsetUs) { m_player->seek(m_player->position() + offsetUs / 1000); }
    void SetPosition(const QDBusObjectPath &, qlonglong positionUs) { m_player->seek(positionUs / 1000); }
    void OpenUri(const QString &uri) { m_player->openFiles({QUrl(uri)}); }

private:
    PlayerEngine *m_player;
};

class MprisBackend : public MediaControls::Backend
{
public:
    MprisBackend(PlayerEngine *player, QObject *owner)
    {
        m_host = new QObject(owner);
        new MprisRoot(m_host);
        m_playerAdaptor = new MprisPlayer(m_host, player);
        auto bus = QDBusConnection::sessionBus();
        bus.registerObject(kPath, m_host);
        m_ok = bus.registerService(QStringLiteral("org.mpris.MediaPlayer2.waves.instance%1").arg(QCoreApplication::applicationPid()));
    }

    void update() override
    {
        if (m_ok)
            m_playerAdaptor->notify();
    }

private:
    QObject *m_host = nullptr;
    MprisPlayer *m_playerAdaptor = nullptr;
    bool m_ok = false;
};

} // namespace

std::unique_ptr<MediaControls::Backend> createMediaControlsBackend(PlayerEngine *player, QWindow *, QObject *owner)
{
    if (!QDBusConnection::sessionBus().isConnected())
        return nullptr;
    return std::make_unique<MprisBackend>(player, owner);
}

} // namespace Waves

#include "MediaControlsMpris.moc"
