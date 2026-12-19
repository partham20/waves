#pragma once

#include <QObject>

#include <memory>

class QWindow;

namespace Waves {

class PlayerEngine;

// Hooks Waves into the operating system's media controls, so media keys
// work while Waves is in the background and the system shows what's
// playing: Windows' media overlay (SystemMediaTransportControls) or MPRIS
// on Linux desktops. Does nothing on other systems.
class MediaControls : public QObject
{
    Q_OBJECT
public:
    MediaControls(PlayerEngine *player, QWindow *window, QObject *parent = nullptr);
    ~MediaControls() override;

    class Backend
    {
    public:
        virtual ~Backend() = default;
        virtual void update() = 0; // track or play state changed
    };

private:
    std::unique_ptr<Backend> m_backend;
};

std::unique_ptr<MediaControls::Backend> createMediaControlsBackend(PlayerEngine *player, QWindow *window, QObject *owner);

} // namespace Waves
