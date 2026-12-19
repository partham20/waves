import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Waves.Core

// One box across artists, albums, songs and videos.
Item {
    id: view

    signal openAlbum(string album, string albumArtist)
    signal openArtist(string artist)

    function focusSearch() { field.forceActiveFocus() }
    Component.onCompleted: Qt.callLater(focusSearch)

    readonly property string query: field.text.trim()

    ArtistModel { id: artists; search: view.query }
    AlbumModel { id: albums; search: view.query }
    TrackModel { id: songs; search: view.query; sort: TrackModel.ByTitle; limit: 50 }
    VideoModel { id: videos; search: view.query }

    Flickable {
        anchors.fill: parent
        contentHeight: column.implicitHeight + 56
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar {}

        ColumnLayout {
            id: column
            x: 28
            y: 28
            width: parent.width - 56
            spacing: 14

            TextField {
                id: field
                Layout.fillWidth: true
                Layout.maximumWidth: 560
                placeholderText: qsTr("What do you want to play?")
                placeholderTextColor: Theme.textMuted
                color: Theme.textPrimary
                font.pixelSize: 16
                leftPadding: 42
                selectByMouse: true
                background: Rectangle {
                    radius: 24
                    implicitHeight: 48
                    color: Theme.surface
                    border.color: field.activeFocus ? Theme.accent : "transparent"
                    Image { source: Theme.icon("search"); sourceSize: Qt.size(18, 18); x: 16; anchors.verticalCenter: parent.verticalCenter; opacity: 0.7 }
                }
                Keys.onEscapePressed: text = ""
            }

            Label {
                visible: view.query.length === 0
                text: qsTr("Search your songs, albums, artists and videos.")
                color: Theme.textSecondary
            }
            Label {
                visible: view.query.length > 0 && artists.count + albums.count + songs.count + videos.count === 0
                text: qsTr("Nothing matches \"%1\"").arg(view.query)
                color: Theme.textSecondary
            }

            // Artists
            Label { visible: view.query.length > 0 && artists.count > 0; text: qsTr("Artists"); color: Theme.textPrimary; font.pixelSize: Theme.fontTitle; font.weight: Font.Bold }
            ListView {
                visible: view.query.length > 0 && artists.count > 0
                Layout.fillWidth: true
                Layout.preferredHeight: 170
                orientation: ListView.Horizontal
                spacing: 8
                clip: true
                model: artists
                delegate: ItemDelegate {
                    id: a
                    required property string name
                    required property url coverUrl
                    width: 130; height: 170; padding: 6
                    hoverEnabled: true
                    onClicked: view.openArtist(name)
                    background: Rectangle { radius: Theme.radiusLarge; color: a.hovered ? Theme.surface : "transparent" }
                    contentItem: ColumnLayout {
                        CoverImage { Layout.preferredWidth: 118; Layout.preferredHeight: 118; round: true; source: a.coverUrl }
                        Label { Layout.fillWidth: true; horizontalAlignment: Text.AlignHCenter; text: a.name; color: Theme.textPrimary; elide: Text.ElideRight }
                    }
                }
            }

            // Albums
            Label { visible: view.query.length > 0 && albums.count > 0; text: qsTr("Albums"); color: Theme.textPrimary; font.pixelSize: Theme.fontTitle; font.weight: Font.Bold }
            ListView {
                visible: view.query.length > 0 && albums.count > 0
                Layout.fillWidth: true
                Layout.preferredHeight: 200
                orientation: ListView.Horizontal
                spacing: 8
                clip: true
                model: albums
                delegate: ItemDelegate {
                    id: al
                    required property string album
                    required property string albumArtist
                    required property url coverUrl
                    width: 150; height: 200; padding: 6
                    hoverEnabled: true
                    onClicked: view.openAlbum(album, albumArtist)
                    background: Rectangle { radius: Theme.radiusLarge; color: al.hovered ? Theme.surface : "transparent" }
                    contentItem: ColumnLayout {
                        CoverImage { Layout.preferredWidth: 138; Layout.preferredHeight: 138; source: al.coverUrl }
                        Label { Layout.fillWidth: true; text: al.album; color: Theme.textPrimary; elide: Text.ElideRight; font.weight: Font.DemiBold }
                        Label { Layout.fillWidth: true; text: al.albumArtist; color: Theme.textSecondary; elide: Text.ElideRight; font.pixelSize: Theme.fontSmall }
                    }
                }
            }

            // Songs
            Label { visible: view.query.length > 0 && songs.count > 0; text: qsTr("Songs"); color: Theme.textPrimary; font.pixelSize: Theme.fontTitle; font.weight: Font.Bold }
            Repeater {
                model: view.query.length > 0 ? songs : null
                delegate: TrackRow {
                    Layout.fillWidth: true
                    trackModel: songs
                    onOpenAlbum: (a, aa) => view.openAlbum(a, aa)
                    onOpenArtist: (a) => view.openArtist(a)
                }
            }

            // Videos
            Label { visible: view.query.length > 0 && videos.count > 0; text: qsTr("Videos"); color: Theme.textPrimary; font.pixelSize: Theme.fontTitle; font.weight: Font.Bold }
            Repeater {
                model: view.query.length > 0 ? videos : null
                delegate: ItemDelegate {
                    id: v
                    required property int index
                    required property string title
                    required property string folder
                    Layout.fillWidth: true
                    hoverEnabled: true
                    onDoubleClicked: Player.openFiles([videos.urlAt(index)])
                    background: Rectangle { radius: Theme.radius; color: v.hovered ? Theme.surfaceHover : "transparent" }
                    contentItem: RowLayout {
                        spacing: 12
                        Image { source: Theme.icon("video"); sourceSize: Qt.size(22, 22) }
                        Label { Layout.fillWidth: true; text: v.title; color: Theme.textPrimary; elide: Text.ElideRight }
                        Label { text: v.folder; color: Theme.textSecondary; font.pixelSize: Theme.fontSmall }
                    }
                }
            }
        }
    }
}
