import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Waves.Core

Item {
    id: view
    signal openArtist(string artist)

    ArtistModel { id: artists }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 28
        anchors.bottomMargin: 0
        spacing: 16

        Label { text: qsTr("Artists"); color: Theme.textPrimary; font.pixelSize: 30; font.weight: Font.Bold }

        GridView {
            id: grid
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            model: artists
            readonly property int columns: Math.max(2, Math.floor(width / 180))
            cellWidth: Math.floor(width / columns)
            cellHeight: cellWidth + 48
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            delegate: ItemDelegate {
                id: card
                required property string name
                required property int trackCount
                required property url coverUrl
                width: grid.cellWidth
                height: grid.cellHeight
                hoverEnabled: true
                padding: 10
                onClicked: view.openArtist(name)
                background: Rectangle { radius: Theme.radiusLarge; color: card.hovered ? Theme.surface : "transparent" }
                contentItem: ColumnLayout {
                    spacing: 8
                    CoverImage {
                        Layout.fillWidth: true
                        Layout.preferredHeight: width
                        round: true
                        source: card.coverUrl
                    }
                    Label {
                        Layout.fillWidth: true
                        horizontalAlignment: Text.AlignHCenter
                        text: card.name
                        color: Theme.textPrimary
                        font.weight: Font.DemiBold
                        elide: Text.ElideRight
                    }
                    Label {
                        Layout.fillWidth: true
                        horizontalAlignment: Text.AlignHCenter
                        text: Theme.count(card.trackCount, qsTr("song"), qsTr("songs"))
                        color: Theme.textSecondary
                        font.pixelSize: Theme.fontSmall
                    }
                }
            }
        }
    }
}
