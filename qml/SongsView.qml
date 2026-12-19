import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Waves.Core

Item {
    id: view

    signal openAlbum(string album, string albumArtist)
    signal openArtist(string artist)

    function focusSearch() { search.forceActiveFocus() }

    TrackModel { id: tracks; search: search.text; sort: sortBox.currentValue }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 28
        anchors.bottomMargin: 0
        spacing: 16

        RowLayout {
            Layout.fillWidth: true
            spacing: 14
            ColumnLayout {
                spacing: 2
                Label { text: qsTr("Songs"); color: Theme.textPrimary; font.pixelSize: 30; font.weight: Font.Bold }
                Label {
                    text: Theme.count(tracks.count, qsTr("song"), qsTr("songs")) + " · " + Theme.formatTime(tracks.totalDurationMs)
                    color: Theme.textSecondary
                    font.pixelSize: Theme.fontSmall
                }
            }
            Item { Layout.fillWidth: true }
            TextField {
                id: search
                Layout.preferredWidth: 260
                placeholderText: qsTr("Search songs, artists, albums")
                placeholderTextColor: Theme.textMuted
                color: Theme.textPrimary
                leftPadding: 34
                selectByMouse: true
                background: Rectangle {
                    radius: 18
                    color: Theme.surface
                    border.color: search.activeFocus ? Theme.accent : "transparent"
                    implicitHeight: 36
                    Image {
                        source: Theme.icon("search")
                        sourceSize: Qt.size(16, 16)
                        anchors.verticalCenter: parent.verticalCenter
                        x: 12
                        opacity: 0.6
                    }
                }
                Keys.onEscapePressed: text = ""
            }
            ComboBox {
                id: sortBox
                Layout.preferredWidth: 170
                textRole: "text"
                valueRole: "value"
                model: [
                    { text: qsTr("Sort: Artist"), value: TrackModel.ByArtist },
                    { text: qsTr("Sort: Title"), value: TrackModel.ByTitle },
                    { text: qsTr("Sort: Album"), value: TrackModel.ByAlbum },
                    { text: qsTr("Sort: Recently added"), value: TrackModel.ByRecentlyAdded },
                ]
            }
        }

        RowLayout {
            spacing: 12
            IconButton {
                iconName: "play"; filled: true; iconSize: 22; implicitWidth: 52
                enabled: tracks.count > 0
                tip: qsTr("Play all")
                onClicked: Player.playFromModel(tracks, 0)
            }
            IconButton {
                iconName: "shuffle"; iconSize: 22; implicitWidth: 44
                enabled: tracks.count > 0
                tip: qsTr("Shuffle all")
                onClicked: Player.shuffleModel(tracks)
            }
        }

        ListView {
            id: list
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            model: tracks
            reuseItems: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            delegate: TrackRow {
                trackModel: tracks
                onOpenAlbum: (a, aa) => view.openAlbum(a, aa)
                onOpenArtist: (a) => view.openArtist(a)
            }
            Label {
                anchors.centerIn: parent
                visible: tracks.count === 0 && search.text.length > 0
                text: qsTr("Nothing matches \"%1\"").arg(search.text)
                color: Theme.textSecondary
            }
        }
    }
}
