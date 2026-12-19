#include "platform/MediaControls.h"

#include "player/PlayerEngine.h"

namespace Waves {

MediaControls::MediaControls(PlayerEngine *player, QWindow *window, QObject *parent)
    : QObject(parent)
    , m_backend(createMediaControlsBackend(player, window, this))
{
    if (!m_backend)
        return;
    auto refresh = [this] { m_backend->update(); };
    connect(player, &PlayerEngine::currentTrackChanged, this, refresh);
    connect(player, &PlayerEngine::stateChanged, this, refresh);
    connect(player, &PlayerEngine::durationChanged, this, refresh);
    m_backend->update();
}

MediaControls::~MediaControls() = default;

} // namespace Waves
