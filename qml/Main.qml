import QtQuick
import QtQuick.Controls
import QtQuick.Dialogs
import QtQuick.Layouts
import Waves.Core

ApplicationWindow {
    id: window

    width: 1280
    height: 820
    minimumWidth: 940
    minimumHeight: 600
    visible: true
    title: Player.hasTrack ? Player.title + " · " + Player.artist + " — Waves" : "Waves"
    color: Theme.background
    font.family: Theme.fontFamily
    font.pixelSize: Theme.fontBody

    palette.window: Theme.background
    palette.windowText: Theme.textPrimary
    palette.base: Theme.surface
    palette.text: Theme.textPrimary
    palette.button: Theme.surface
    palette.buttonText: Theme.textPrimary
    palette.highlight: Theme.accent
    palette.highlightedText: "#0B0E14"
    palette.light: Theme.surfaceHover
    palette.mid: Theme.surfaceActive
    palette.dark: Theme.border
    palette.toolTipBase: Theme.surfaceActive
    palette.toolTipText: Theme.textPrimary

    property string section: "home"
    property bool nowPlayingOpen: false
    property bool queueOpen: false

    function navigate(s) {
        nowPlayingOpen = false
        section = s
        pages.clear()
        pages.push(sectionComponent(s))
    }

    function sectionComponent(s) {
        if (Library.trackCount === 0 && Library.folders.length === 0 && s !== "settings")
            return emptyPage
        switch (s) {
        case "songs": return songsPage
        case "albums": return albumsPage
        case "artists": return artistsPage
        case "settings": return settingsPage
        default: return homePage
        }
    }

    function openAlbum(album, albumArtist) {
        nowPlayingOpen = false
        pages.push(albumPage, { album: album, albumArtist: albumArtist })
    }

    function openArtist(artist) {
        nowPlayingOpen = false
        pages.push(artistPage, { artist: artist })
    }

    FolderDialog {
        id: folderDialog
        title: qsTr("Choose your music folder")
        onAccepted: Library.addFolder(selectedFolder)
    }

    // Keyboard
    Shortcut { sequence: "Space"; context: Qt.ApplicationShortcut; enabled: !(window.activeFocusItem instanceof TextInput); onActivated: Player.togglePlayPause() }
    Shortcut { sequence: "Ctrl+Right"; onActivated: Player.next() }
    Shortcut { sequence: "Ctrl+Left"; onActivated: Player.previous() }
    Shortcut { sequence: "Shift+Right"; onActivated: Player.seek(Player.position + 10000) }
    Shortcut { sequence: "Shift+Left"; onActivated: Player.seek(Player.position - 10000) }
    Shortcut { sequence: "Ctrl+Up"; onActivated: Player.volume = Player.volume + 5 }
    Shortcut { sequence: "Ctrl+Down"; onActivated: Player.volume = Player.volume - 5 }
    Shortcut { sequence: "Ctrl+L"; onActivated: window.nowPlayingOpen = !window.nowPlayingOpen }
    Shortcut { sequence: "Ctrl+F"; onActivated: { window.navigate("songs"); Qt.callLater(() => pages.currentItem && pages.currentItem.focusSearch && pages.currentItem.focusSearch()) } }
    Shortcut { sequence: "Escape"; enabled: window.nowPlayingOpen; onActivated: window.nowPlayingOpen = false }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0

            Sidebar {
                Layout.fillHeight: true
                section: window.section
                onNavigate: (s) => window.navigate(s)
            }

            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true

                StackView {
                    id: pages
                    anchors.fill: parent
                    initialItem: window.sectionComponent(window.section)
                    pushEnter: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 150 } }
                    pushExit: Transition { NumberAnimation { property: "opacity"; from: 1; to: 0; duration: 150 } }
                    popEnter: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 150 } }
                    popExit: Transition { NumberAnimation { property: "opacity"; from: 1; to: 0; duration: 150 } }
                    replaceEnter: pushEnter
                    replaceExit: pushExit
                }

                Loader {
                    anchors.fill: parent
                    active: window.nowPlayingOpen
                    visible: active
                    z: 5
                    sourceComponent: NowPlayingView {
                        onClose: window.nowPlayingOpen = false
                        onOpenArtist: (a) => window.openArtist(a)
                        onOpenAlbum: (a, aa) => window.openAlbum(a, aa)
                    }
                }
            }

            QueueView {
                Layout.fillHeight: true
                visible: window.queueOpen
                onClose: window.queueOpen = false
            }
        }

        PlayerBar {
            Layout.fillWidth: true
            nowPlayingOpen: window.nowPlayingOpen
            queueOpen: window.queueOpen
            onToggleNowPlaying: window.nowPlayingOpen = !window.nowPlayingOpen
            onToggleQueue: window.queueOpen = !window.queueOpen
        }
    }

    Component.onCompleted: {
        if (startView === "nowplaying")
            nowPlayingOpen = true
        else if (startView.length)
            navigate(startView)
    }

    // When the first folder is added, leave the welcome page.
    Connections {
        target: Library
        function onFoldersChanged() {
            if (pages.currentItem && pages.currentItem.objectName === "empty")
                window.navigate(window.section === "settings" ? "settings" : "home")
        }
    }

    // Drop files to play them.
    DropArea {
        anchors.fill: parent
        keys: ["text/uri-list"]
        onDropped: (drop) => {
            if (drop.hasUrls)
                Player.openFiles(drop.urls)
        }
    }

    // Errors from playback, shown briefly at the top.
    Rectangle {
        id: toast
        property string message: Player.errorString
        visible: message.length > 0 && hideTimer.running
        anchors.horizontalCenter: parent.horizontalCenter
        y: 16
        radius: Theme.radius
        color: Theme.surfaceActive
        border.color: Theme.danger
        width: toastLabel.implicitWidth + 32
        height: 40
        z: 10
        Label { id: toastLabel; anchors.centerIn: parent; text: toast.message; color: Theme.textPrimary }
        onMessageChanged: if (message.length) hideTimer.restart()
        Timer { id: hideTimer; interval: 4000 }
    }

    Component { id: emptyPage; EmptyLibrary { objectName: "empty"; onAddFolder: folderDialog.open() } }
    Component { id: homePage; HomeView { onOpenAlbum: (a, aa) => window.openAlbum(a, aa) } }
    Component { id: songsPage; SongsView { onOpenAlbum: (a, aa) => window.openAlbum(a, aa); onOpenArtist: (a) => window.openArtist(a) } }
    Component { id: albumsPage; AlbumsView { onOpenAlbum: (a, aa) => window.openAlbum(a, aa) } }
    Component { id: artistsPage; ArtistsView { onOpenArtist: (a) => window.openArtist(a) } }
    Component { id: settingsPage; SettingsView { onAddFolder: folderDialog.open() } }
    Component {
        id: albumPage
        AlbumPage {
            onBack: pages.pop()
            onOpenArtist: (a) => window.openArtist(a)
        }
    }
    Component {
        id: artistPage
        ArtistPage {
            onBack: pages.pop()
            onOpenAlbum: (a, aa) => window.openAlbum(a, aa)
        }
    }
}
