import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Waves.Core

// One artist: their albums, then all their songs.
Item {
    id: page

    property string artist
    signal back()
    signal openAlbum(string album, string albumArtist)

    TrackModel { id: tracks; artist: page.artist; sort: TrackModel.ByAlbum }
    AlbumModel { id: albums; artist: page.artist }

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
            Label { text: qsTr("ARTIST"); color: Theme.textSecondary; font.pixelSize: 11; font.letterSpacing: 1.5 }
            Label {
                Layout.fillWidth: true
                text: page.artist
                color: Theme.textPrimary
                font.pixelSize: Theme.fontHero
                font.weight: Font.Bold
                elide: Text.ElideRight
            }
            Label {
                text: Theme.count(albums.count, qsTr("album"), qsTr("albums")) + " · " + Theme.count(tracks.count, qsTr("song"), qsTr("songs"))
                color: Theme.textSecondary
            }
            RowLayout {
                spacing: 12
                IconButton { iconName: "play"; filled: true; iconSize: 22; implicitWidth: 52; tip: qsTr("Play"); onClicked: Player.playFromModel(tracks, 0) }
                IconButton { iconName: "shuffle"; iconSize: 22; implicitWidth: 44; tip: qsTr("Shuffle"); onClicked: Player.shuffleModel(tracks) }
            }

            Label { visible: albums.count > 0; text: qsTr("Albums"); color: Theme.textPrimary; font.pixelSize: Theme.fontTitle; font.weight: Font.Bold }
            ListView {
                visible: albums.count > 0
                Layout.fillWidth: true
                Layout.preferredHeight: 210
                orientation: ListView.Horizontal
                spacing: 8
                clip: true
                model: albums
                boundsBehavior: Flickable.StopAtBounds
                delegate: ItemDelegate {
                    id: card
                    required property string album
                    required property string albumArtist
                    required property int year
                    required property url coverUrl
                    width: 160
                    height: 210
                    padding: 6
                    hoverEnabled: true
                    onClicked: page.openAlbum(album, albumArtist)
                    background: Rectangle { radius: Theme.radiusLarge; color: card.hovered ? Theme.surface : "transparent" }
                    contentItem: ColumnLayout {
                        spacing: 6
                        CoverImage { Layout.preferredWidth: 148; Layout.preferredHeight: 148; source: card.coverUrl }
                        Label { Layout.fillWidth: true; text: card.album; color: Theme.textPrimary; elide: Text.ElideRight; font.weight: Font.DemiBold }
                        Label { Layout.fillWidth: true; text: card.year > 0 ? String(card.year) : ""; color: Theme.textSecondary; font.pixelSize: Theme.fontSmall }
                    }
                }
            }
            Label { text: qsTr("Songs"); color: Theme.textPrimary; font.pixelSize: Theme.fontTitle; font.weight: Font.Bold }
        }

        delegate: TrackRow {
            trackModel: tracks
            onOpenAlbum: (a, aa) => page.openAlbum(a, aa)
        }
    }
}
