import QtQuick
import QtQuick.Controls
import QtQuick.Dialogs
import QtQuick.Layouts
import Waves.Core

Item {
    id: view
    signal openPlaylist(int playlistId)

    PlaylistModel { id: playlists }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 28
        anchors.bottomMargin: 0
        spacing: 16

        RowLayout {
            Label { text: qsTr("Playlists"); color: Theme.textPrimary; font.pixelSize: 30; font.weight: Font.Bold; Layout.fillWidth: true }
            Button { text: qsTr("Import .m3u"); flat: true; onClicked: importDialog.open() }
            Button { text: qsTr("New playlist"); highlighted: true; onClicked: newDialog.open() }
        }

        GridView {
            id: grid
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            model: playlists
            readonly property int columns: Math.max(2, Math.floor(width / 200))
            cellWidth: Math.floor(width / columns)
            cellHeight: cellWidth + 56
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            delegate: ItemDelegate {
                id: card
                required property int playlistId
                required property string name
                required property int trackCount
                required property url coverUrl
                width: grid.cellWidth
                height: grid.cellHeight
                padding: 8
                hoverEnabled: true
                onClicked: view.openPlaylist(playlistId)
                background: Rectangle { radius: Theme.radiusLarge; color: card.hovered ? Theme.surface : "transparent" }
                contentItem: ColumnLayout {
                    spacing: 8
                    CoverImage { Layout.fillWidth: true; Layout.preferredHeight: width; source: card.coverUrl }
                    Label { Layout.fillWidth: true; text: card.name; color: Theme.textPrimary; font.weight: Font.DemiBold; elide: Text.ElideRight }
                    Label { Layout.fillWidth: true; text: Theme.count(card.trackCount, qsTr("song"), qsTr("songs")); color: Theme.textSecondary; font.pixelSize: Theme.fontSmall }
                }
            }
            Label {
                anchors.centerIn: parent
                width: Math.min(parent.width, 420)
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                visible: playlists.count === 0
                text: qsTr("No playlists yet. Make one here, or right-click any song and choose Add to playlist.")
                color: Theme.textSecondary
            }
        }
    }

    TextInputDialog {
        id: newDialog
        title: qsTr("New playlist")
        placeholder: qsTr("Playlist name")
        onSubmitted: (name) => {
            const id = Library.createPlaylist(name)
            if (id >= 0)
                view.openPlaylist(id)
        }
    }

    FileDialog {
        id: importDialog
        title: qsTr("Import a playlist")
        nameFilters: [qsTr("Playlists (*.m3u *.m3u8)")]
        onAccepted: {
            const id = Library.importPlaylist(selectedFile)
            if (id >= 0)
                view.openPlaylist(id)
        }
    }
}
