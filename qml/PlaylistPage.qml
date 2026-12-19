import QtQuick
import QtQuick.Controls
import QtQuick.Dialogs
import QtQuick.Layouts
import Waves.Core

Item {
    id: page

    property int playlistId: -1
    property string name: Library.playlistName(playlistId)
    signal back()
    signal openAlbum(string album, string albumArtist)
    signal openArtist(string artist)

    TrackModel { id: tracks; playlistId: page.playlistId }

    Connections {
        target: Library
        function onPlaylistsChanged() { page.name = Library.playlistName(page.playlistId) }
    }

    ListView {
        id: list
        anchors.fill: parent
        anchors.margins: 28
        anchors.bottomMargin: 0
        clip: true
        model: tracks
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar {}

        header: ColumnLayout {
            width: list.width
            spacing: 18
            IconButton { iconName: "back"; tip: qsTr("Back"); onClicked: page.back() }
            RowLayout {
                spacing: 28
                CoverImage { Layout.preferredWidth: 200; Layout.preferredHeight: 200; source: tracks.coverUrl }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 6
                    Label { text: qsTr("PLAYLIST"); color: Theme.textSecondary; font.pixelSize: 11; font.letterSpacing: 1.5 }
                    Label {
                        Layout.fillWidth: true
                        text: page.name
                        color: Theme.textPrimary
                        font.pixelSize: Theme.fontHero
                        font.weight: Font.Bold
                        elide: Text.ElideRight
                    }
                    Label {
                        text: Theme.count(tracks.count, qsTr("song"), qsTr("songs")) + " · " + Theme.formatTime(tracks.totalDurationMs)
                        color: Theme.textSecondary
                    }
                }
            }
            RowLayout {
                spacing: 12
                IconButton { iconName: "play"; filled: true; iconSize: 22; implicitWidth: 52; enabled: tracks.count > 0; tip: qsTr("Play"); onClicked: Player.playFromModel(tracks, 0) }
                IconButton { iconName: "shuffle"; iconSize: 22; implicitWidth: 44; enabled: tracks.count > 0; tip: qsTr("Shuffle"); onClicked: Player.shuffleModel(tracks) }
                Item { Layout.fillWidth: true }
                Button { text: qsTr("Rename"); flat: true; onClicked: renameDialog.open() }
                Button { text: qsTr("Export .m3u"); flat: true; enabled: tracks.count > 0; onClicked: exportDialog.open() }
                Button { text: qsTr("Delete"); flat: true; onClicked: confirmDelete.open() }
            }
            Label {
                visible: tracks.count === 0
                text: qsTr("This playlist is empty. Right-click songs anywhere and choose Add to playlist.")
                color: Theme.textSecondary
            }
        }

        delegate: TrackRow {
            id: row
            trackModel: tracks
            onOpenAlbum: (a, aa) => page.openAlbum(a, aa)
            onOpenArtist: (a) => page.openArtist(a)
            onRemoveFromPlaylist: Library.removeFromPlaylist(page.playlistId, row.playlistPosition)
        }
    }

    TextInputDialog {
        id: renameDialog
        title: qsTr("Rename playlist")
        text: page.name
        onSubmitted: (name) => Library.renamePlaylist(page.playlistId, name)
    }

    Dialog {
        id: confirmDelete
        modal: true
        width: 380
        anchors.centerIn: Overlay.overlay
        title: qsTr("Delete \"%1\"?").arg(page.name)
        standardButtons: Dialog.Cancel | Dialog.Ok
        background: Rectangle { color: Theme.surface; radius: Theme.radiusLarge; border.color: Theme.border }
        Label { text: qsTr("The songs stay in your library."); color: Theme.textSecondary }
        onAccepted: {
            Library.deletePlaylist(page.playlistId)
            page.back()
        }
    }

    FileDialog {
        id: exportDialog
        title: qsTr("Export playlist")
        fileMode: FileDialog.SaveFile
        defaultSuffix: "m3u8"
        nameFilters: [qsTr("Playlist (*.m3u8)")]
        onAccepted: Library.exportPlaylist(page.playlistId, selectedFile)
    }
}
