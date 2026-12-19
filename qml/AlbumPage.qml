import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Waves.Core

// One album: big cover, details, its songs in track order.
Item {
    id: page

    property string album
    property string albumArtist
    signal back()
    signal openArtist(string artist)

    TrackModel { id: tracks; album: page.album; albumArtist: page.albumArtist }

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
            spacing: 20
            IconButton { iconName: "back"; tip: qsTr("Back"); onClicked: page.back() }
            RowLayout {
                spacing: 28
                CoverImage {
                    Layout.preferredWidth: 220
                    Layout.preferredHeight: 220
                    source: tracks.coverUrl
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 6
                    Label { text: qsTr("ALBUM"); color: Theme.textSecondary; font.pixelSize: 11; font.letterSpacing: 1.5 }
                    Label {
                        Layout.fillWidth: true
                        text: page.album
                        color: Theme.textPrimary
                        font.pixelSize: Theme.fontHero
                        font.weight: Font.Bold
                        wrapMode: Text.WordWrap
                        maximumLineCount: 2
                        elide: Text.ElideRight
                    }
                    Label {
                        text: "<a href='#'>" + page.albumArtist + "</a> · " + Theme.count(tracks.count, qsTr("song"), qsTr("songs"))
                              + " · " + Theme.formatTime(tracks.totalDurationMs)
                        textFormat: Text.StyledText
                        linkColor: Theme.textPrimary
                        color: Theme.textSecondary
                        onLinkActivated: page.openArtist(page.albumArtist)
                    }
                }
            }
            RowLayout {
                spacing: 12
                IconButton { iconName: "play"; filled: true; iconSize: 22; implicitWidth: 52; tip: qsTr("Play"); onClicked: Player.playFromModel(tracks, 0) }
                IconButton { iconName: "shuffle"; iconSize: 22; implicitWidth: 44; tip: qsTr("Shuffle"); onClicked: Player.shuffleModel(tracks) }
            }
            Item { Layout.preferredHeight: 4 }
        }

        delegate: TrackRow {
            trackModel: tracks
            showCover: false
            showAlbum: false
            useTrackNumber: true
            onOpenArtist: (a) => page.openArtist(a)
        }
    }
}
