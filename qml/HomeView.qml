import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Waves.Core

Item {
    id: view
    signal openAlbum(string album, string albumArtist)

    TrackModel { id: everything }
    AlbumModel { id: recent; recentFirst: true; limit: 18 }
    TrackModel { id: recentSongs; sort: TrackModel.ByRecentlyAdded }

    function greeting() {
        const h = new Date().getHours()
        return h < 12 ? qsTr("Good morning") : (h < 17 ? qsTr("Good afternoon") : qsTr("Good evening"))
    }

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
            spacing: 18

            Label { text: view.greeting(); color: Theme.textPrimary; font.pixelSize: 30; font.weight: Font.Bold }

            RowLayout {
                spacing: 12
                Button {
                    text: qsTr("Shuffle all") + " · " + Theme.count(everything.count, qsTr("song"), qsTr("songs"))
                    highlighted: true
                    enabled: everything.count > 0
                    onClicked: Player.shuffleModel(everything)
                }
                Button {
                    text: qsTr("Play newest")
                    enabled: recentSongs.count > 0
                    onClicked: Player.playFromModel(recentSongs, 0)
                }
            }

            Label {
                visible: recent.count > 0
                text: qsTr("Recently added")
                color: Theme.textPrimary
                font.pixelSize: Theme.fontTitle
                font.weight: Font.Bold
                Layout.topMargin: 12
            }

            Flow {
                Layout.fillWidth: true
                spacing: 8
                Repeater {
                    model: recent
                    delegate: ItemDelegate {
                        id: card
                        required property string album
                        required property string albumArtist
                        required property url coverUrl
                        width: 176
                        height: 230
                        padding: 8
                        hoverEnabled: true
                        onClicked: view.openAlbum(album, albumArtist)
                        background: Rectangle { radius: Theme.radiusLarge; color: card.hovered ? Theme.surface : "transparent" }
                        contentItem: ColumnLayout {
                            spacing: 6
                            CoverImage { Layout.preferredWidth: 160; Layout.preferredHeight: 160; source: card.coverUrl }
                            Label { Layout.fillWidth: true; text: card.album; color: Theme.textPrimary; font.weight: Font.DemiBold; elide: Text.ElideRight }
                            Label { Layout.fillWidth: true; text: card.albumArtist; color: Theme.textSecondary; font.pixelSize: Theme.fontSmall; elide: Text.ElideRight }
                        }
                    }
                }
            }
        }
    }
}
