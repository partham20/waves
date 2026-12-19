import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Waves.Core

Item {
    id: view
    signal openAlbum(string album, string albumArtist)

    AlbumModel { id: albums }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 28
        anchors.bottomMargin: 0
        spacing: 16

        Label { text: qsTr("Albums"); color: Theme.textPrimary; font.pixelSize: 30; font.weight: Font.Bold }

        GridView {
            id: grid
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            model: albums
            readonly property int columns: Math.max(2, Math.floor(width / 200))
            cellWidth: Math.floor(width / columns)
            cellHeight: cellWidth + 56
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            delegate: AlbumCard {
                width: grid.cellWidth
                height: grid.cellHeight
                onClicked: view.openAlbum(album, albumArtist)
            }
        }
    }

    component AlbumCard: ItemDelegate {
        id: card
        required property string album
        required property string albumArtist
        required property int year
        required property url coverUrl
        hoverEnabled: true
        padding: 8
        background: Rectangle {
            radius: Theme.radiusLarge
            color: card.hovered ? Theme.surface : "transparent"
        }
        contentItem: ColumnLayout {
            spacing: 8
            CoverImage {
                Layout.fillWidth: true
                Layout.preferredHeight: width
                source: card.coverUrl
            }
            Label {
                Layout.fillWidth: true
                text: card.album
                color: Theme.textPrimary
                font.pixelSize: Theme.fontBody
                font.weight: Font.DemiBold
                elide: Text.ElideRight
            }
            Label {
                Layout.fillWidth: true
                text: card.year > 0 ? card.year + " · " + card.albumArtist : card.albumArtist
                color: Theme.textSecondary
                font.pixelSize: Theme.fontSmall
                elide: Text.ElideRight
            }
        }
    }
}
