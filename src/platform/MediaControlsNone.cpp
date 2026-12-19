#include "platform/MediaControls.h"

namespace Waves {

std::unique_ptr<MediaControls::Backend> createMediaControlsBackend(PlayerEngine *, QWindow *, QObject *)
{
    return nullptr;
}

} // namespace Waves
