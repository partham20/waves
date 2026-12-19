// Windows: SystemMediaTransportControls, the overlay that appears when
// media keys are pressed, plus the media keys themselves.
// WinRT headers first: Qt's keyword macros (emit, signals, slots) must not
// leak into them.
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <systemmediatransportcontrolsinterop.h>
#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.Media.h>
#include <winrt/Windows.Storage.h>
#include <winrt/Windows.Storage.Streams.h>

#include "platform/MediaControls.h"

#include <QDebug>
#include <QDir>
#include <QPointer>
#include <QWindow>

#include "player/PlayerEngine.h"

namespace Waves {

namespace {

using namespace winrt::Windows::Media;
using winrt::Windows::Storage::StorageFile;
using winrt::Windows::Storage::Streams::RandomAccessStreamReference;

winrt::hstring toH(const QString &s)
{
    return winrt::hstring(reinterpret_cast<const wchar_t *>(s.utf16()), uint32_t(s.size()));
}

class WinBackend : public MediaControls::Backend
{
public:
    WinBackend(PlayerEngine *player, QWindow *window, QObject *owner)
        : m_player(player)
        , m_owner(owner)
    {
        auto interop = winrt::get_activation_factory<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>();
        winrt::check_hresult(interop->GetForWindow(reinterpret_cast<HWND>(window->winId()),
                                                   winrt::guid_of<SystemMediaTransportControls>(),
                                                   winrt::put_abi(m_smtc)));
        m_smtc.IsPlayEnabled(true);
        m_smtc.IsPauseEnabled(true);
        m_smtc.IsNextEnabled(true);
        m_smtc.IsPreviousEnabled(true);
        m_smtc.IsStopEnabled(true);

        QPointer<PlayerEngine> p = player;
        QPointer<QObject> o = owner;
        m_token = m_smtc.ButtonPressed([p, o](const SystemMediaTransportControls &,
                                              const SystemMediaTransportControlsButtonPressedEventArgs &args) {
            const auto button = args.Button();
            // Called on a system thread: hop to the Qt thread.
            QMetaObject::invokeMethod(o.data(), [p, button] {
                if (!p)
                    return;
                switch (button) {
                case SystemMediaTransportControlsButton::Play: p->play(); break;
                case SystemMediaTransportControlsButton::Pause: p->pause(); break;
                case SystemMediaTransportControlsButton::Stop: p->stop(); break;
                case SystemMediaTransportControlsButton::Next: p->next(); break;
                case SystemMediaTransportControlsButton::Previous: p->previous(); break;
                default: break;
                }
            }, Qt::QueuedConnection);
        });
    }

    ~WinBackend() override
    {
        if (m_smtc) {
            m_smtc.ButtonPressed(m_token);
            m_smtc.DisplayUpdater().ClearAll();
            m_smtc.IsEnabled(false);
        }
    }

    void update() override
    {
        try {
            m_smtc.IsEnabled(m_player->hasTrack());
            switch (m_player->state()) {
            case PlayerEngine::Playing:
            case PlayerEngine::Opening: m_smtc.PlaybackStatus(MediaPlaybackStatus::Playing); break;
            case PlayerEngine::Paused: m_smtc.PlaybackStatus(MediaPlaybackStatus::Paused); break;
            default: m_smtc.PlaybackStatus(MediaPlaybackStatus::Stopped); break;
            }

            const QString path = m_player->path();
            if (path == m_shownPath)
                return;
            m_shownPath = path;

            auto updater = m_smtc.DisplayUpdater();
            updater.ClearAll();
            if (m_player->hasVideo()) {
                updater.Type(MediaPlaybackType::Video);
                updater.VideoProperties().Title(toH(m_player->title()));
            } else {
                updater.Type(MediaPlaybackType::Music);
                auto music = updater.MusicProperties();
                music.Title(toH(m_player->title()));
                music.Artist(toH(m_player->artist()));
                music.AlbumTitle(toH(m_player->album()));
            }
            updater.Update();

            const QUrl cover = m_player->coverUrl();
            if (cover.isLocalFile()) {
                // Loading a file is asynchronous in WinRT; finish on completion.
                auto op = StorageFile::GetFileFromPathAsync(toH(QDir::toNativeSeparators(cover.toLocalFile())));
                auto smtc = m_smtc;
                op.Completed([smtc](const auto &result, winrt::Windows::Foundation::AsyncStatus status) {
                    if (status != winrt::Windows::Foundation::AsyncStatus::Completed)
                        return;
                    try {
                        auto u = smtc.DisplayUpdater();
                        u.Thumbnail(RandomAccessStreamReference::CreateFromFile(result.GetResults()));
                        u.Update();
                    } catch (...) {
                    }
                });
            }
        } catch (const winrt::hresult_error &e) {
            qWarning() << "Media controls:" << QString::fromWCharArray(e.message().c_str());
        }
    }

private:
    PlayerEngine *m_player;
    QObject *m_owner;
    SystemMediaTransportControls m_smtc{nullptr};
    winrt::event_token m_token{};
    QString m_shownPath;
};

} // namespace

std::unique_ptr<MediaControls::Backend> createMediaControlsBackend(PlayerEngine *player, QWindow *window, QObject *owner)
{
    if (!window)
        return nullptr;
    try {
        return std::make_unique<WinBackend>(player, window, owner);
    } catch (const winrt::hresult_error &e) {
        qWarning() << "Media controls unavailable:" << QString::fromWCharArray(e.message().c_str());
    } catch (...) {
        qWarning() << "Media controls unavailable";
    }
    return nullptr;
}

} // namespace Waves
