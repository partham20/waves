import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Waves.Core

// One song in a list. Double-click plays it; right-click opens actions.
ItemDelegate {
    id: row

    required property int index
    required property string title
    required property string artist
    required property string album
    required property string albumArtist
    required property string durationText
    required property string path
    required property int trackNumber
    required property url coverUrl
    required property int playlistPosition   // -1 unless the list is a playlist

    property var trackModel
    property bool showCover: true
    property bool showAlbum: true
    property bool useTrackNumber: false

    signal openAlbum(string album, string albumArtist)
    signal openArtist(string artist)
    signal removeFromPlaylist()

    readonly property bool isCurrent: Player.hasTrack && Player.path === path

    width: ListView.view ? ListView.view.width : implicitWidth
    implicitHeight: showCover ? 58 : 48
    hoverEnabled: true
    focusPolicy: Qt.NoFocus

    background: Rectangle {
        radius: Theme.radius
        color: row.down ? Theme.surfaceActive : (row.hovered ? Theme.surfaceHover : "transparent")
    }

    onDoubleClicked: Player.playFromModel(trackModel, index)

    TapHandler {
        acceptedButtons: Qt.RightButton
        onTapped: menu.popup()
    }

    Menu {
        id: menu
        MenuItem { text: qsTr("Play"); onTriggered: Player.playFromModel(row.trackModel, row.index) }
        MenuItem { text: qsTr("Play next"); onTriggered: Player.queueNextFromModel(row.trackModel, row.index) }
        MenuItem { text: qsTr("Add to queue"); onTriggered: Player.appendFromModel(row.trackModel, row.index) }
        AddToPlaylistMenu { trackModel: row.trackModel; row: row.index }
        MenuItem {
            text: qsTr("Remove from this playlist")
            visible: row.playlistPosition >= 0
            height: visible ? implicitHeight : 0
            onTriggered: row.removeFromPlaylist()
        }
        MenuSeparator {}
        MenuItem {
            text: qsTr("Go to album")
            enabled: row.album.length > 0
            onTriggered: row.openAlbum(row.album, row.albumArtist.length ? row.albumArtist : row.artist)
        }
        MenuItem { text: qsTr("Go to artist"); onTriggered: row.openArtist(row.albumArtist.length ? row.albumArtist : row.artist) }
    }

    contentItem: RowLayout {
        spacing: 14

        Item {
            Layout.preferredWidth: 28
            Layout.fillHeight: true
            Label {
                anchors.centerIn: parent
                visible: !row.hovered && !row.isCurrent
                text: row.useTrackNumber && row.trackNumber > 0 ? row.trackNumber : row.index + 1
                color: Theme.textMuted
                font.pixelSize: Theme.fontBody
            }
            IconButton {
                anchors.centerIn: parent
                visible: row.hovered || row.isCurrent
                iconName: row.isCurrent && Player.playing ? "pause" : "play"
                iconSize: 14
                implicitWidth: 28
                onClicked: row.isCurrent ? Player.togglePlayPause() : Player.playFromModel(row.trackModel, row.index)
            }
        }

        CoverImage {
            visible: row.showCover
            Layout.preferredWidth: 42
            Layout.preferredHeight: 42
            source: row.coverUrl
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.preferredWidth: 4
            spacing: 2
            Label {
                Layout.fillWidth: true
                text: row.title
                color: row.isCurrent ? Theme.accent : Theme.textPrimary
                font.pixelSize: Theme.fontBody
                elide: Text.ElideRight
            }
            Label {
                Layout.fillWidth: true
                text: row.artist
                color: Theme.textSecondary
                font.pixelSize: Theme.fontSmall
                elide: Text.ElideRight
            }
        }

        Label {
            visible: row.showAlbum
            Layout.fillWidth: true
            Layout.preferredWidth: 3
            text: row.album
            color: Theme.textSecondary
            font.pixelSize: Theme.fontSmall
            elide: Text.ElideRight
        }

        Label {
            Layout.preferredWidth: 52
            horizontalAlignment: Text.AlignRight
            text: row.durationText
            color: Theme.textSecondary
            font.pixelSize: Theme.fontSmall
        }
        Item { Layout.preferredWidth: 4 }
    }
}
