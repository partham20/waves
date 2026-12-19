#include <QDir>
#include <QGuiApplication>
#include <QIcon>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickStyle>
#include <QQuickWindow>
#include <QTimer>
#include <QUrl>
#include <QtQml>

#include "library/AlbumModel.h"
#include "library/ArtistModel.h"
#include "library/Library.h"
#include "library/PlaylistModel.h"
#include "library/TrackModel.h"
#include "lyrics/LyricsModel.h"
#include "player/PlayerEngine.h"
#include "player/VideoItem.h"
#include "player/Thumbnailer.h"
#include "platform/MediaControls.h"

using namespace Waves;

int main(int argc, char *argv[])
{
    QGuiApplication app(argc, argv);
    QGuiApplication::setOrganizationName(QStringLiteral("Waves"));
    QGuiApplication::setApplicationName(QStringLiteral("Waves"));
    QGuiApplication::setApplicationDisplayName(QStringLiteral("Waves"));
    QGuiApplication::setApplicationVersion(QStringLiteral(WAVES_VERSION));
    QGuiApplication::setWindowIcon(QIcon(QStringLiteral(":/qt/qml/Waves/resources/icons/waves.png")));

    // Our own look everywhere; the Basic style is the easiest to restyle.
    QQuickStyle::setStyle(QStringLiteral("Basic"));

    Library library;
    library.open();

    PlayerEngine player;
    LyricsModel lyrics;
    Thumbnailer thumbnailer;
    QObject::connect(&player, &PlayerEngine::currentTrackChanged, &lyrics, [&] { lyrics.loadForTrack(player.path()); });
    QObject::connect(&player, &PlayerEngine::positionChanged, &lyrics, [&] { lyrics.setPosition(player.position()); });

    qmlRegisterSingletonInstance("Waves.Core", 1, 0, "Library", &library);
    qmlRegisterSingletonInstance("Waves.Core", 1, 0, "Player", &player);
    qmlRegisterSingletonInstance("Waves.Core", 1, 0, "Lyrics", &lyrics);
    qmlRegisterType<TrackModel>("Waves.Core", 1, 0, "TrackModel");
    qmlRegisterType<AlbumModel>("Waves.Core", 1, 0, "AlbumModel");
    qmlRegisterType<ArtistModel>("Waves.Core", 1, 0, "ArtistModel");
    qmlRegisterType<PlaylistModel>("Waves.Core", 1, 0, "PlaylistModel");
    qmlRegisterType<VideoModel>("Waves.Core", 1, 0, "VideoModel");
    qmlRegisterType<VideoItem>("Waves.Core", 1, 0, "VideoOutput");
    qmlRegisterUncreatableType<QueueModel>("Waves.Core", 1, 0, "QueueModel", QStringLiteral("Use Player.queue"));

    QQmlApplicationEngine engine;
    // Lets screenshots and manual tests open a given screen: WAVES_START_VIEW=songs|albums|artists|settings|nowplaying
    engine.rootContext()->setContextProperty(QStringLiteral("startView"), qEnvironmentVariable("WAVES_START_VIEW"));
    engine.addImportPath(QStringLiteral("qrc:/qt/qml"));
    QObject::connect(&engine, &QQmlApplicationEngine::objectCreationFailed, &app,
                     [] { QCoreApplication::exit(1); }, Qt::QueuedConnection);
    engine.load(QUrl(QStringLiteral("qrc:/qt/qml/Waves/Main.qml")));
    if (engine.rootObjects().isEmpty())
        return 1;

    // Media keys and the system's now-playing overlay.
    MediaControls mediaControls(&player, qobject_cast<QWindow *>(engine.rootObjects().constFirst()));

    // "Open with Waves" / files passed on the command line.
    QList<QUrl> files;
    const QStringList args = app.arguments().mid(1);
    for (const QString &arg : args) {
        if (!arg.startsWith(QLatin1Char('-')) && QFileInfo::exists(arg))
            files.append(QUrl::fromLocalFile(QFileInfo(arg).absoluteFilePath()));
    }
    if (!library.folders().isEmpty())
        library.rescan(); // pick up changes since last time
    if (!files.isEmpty())
        player.openFiles(files);

    // CI: start, load every screen once, then quit.
    if (qEnvironmentVariableIsSet("WAVES_SMOKE_TEST"))
        QTimer::singleShot(4000, &app, &QCoreApplication::quit);

    return app.exec();
}
