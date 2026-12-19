import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Waves.Core

// Full view of the current song: big cover on the left, lyrics on the right.
Rectangle {
    id: view
    signal close()
    signal openArtist(string artist)
    signal openAlbum(string album, string albumArtist)

    color: Theme.background

    // Cover art washed across the background for a bit of colour.
    Image {
        anchors.fill: parent
        source: Player.coverUrl
        fillMode: Image.PreserveAspectCrop
        sourceSize: Qt.size(64, 64) // tiny source, scaled up = soft blur for free
        smooth: true
        opacity: 0.35
        asynchronous: true
    }
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0.0; color: Qt.rgba(0.04, 0.05, 0.08, 0.55) }
            GradientStop { position: 1.0; color: Qt.rgba(0.04, 0.05, 0.08, 0.95) }
        }
    }

    IconButton {
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.margins: 20
        iconName: "back"
        tip: qsTr("Close (Esc)")
        onClicked: view.close()
        z: 2
    }

    RowLayout {
        anchors.fill: parent
        anchors.margins: 48
        anchors.topMargin: 64
        spacing: 56

        ColumnLayout {
            Layout.preferredWidth: Math.min(420, view.width * 0.38)
            Layout.maximumWidth: 420
            Layout.alignment: Qt.AlignVCenter
            spacing: 14

            CoverImage {
                Layout.fillWidth: true
                Layout.preferredHeight: width
                radius: Theme.radiusLarge
                source: Player.coverUrl
            }
            Label {
                Layout.fillWidth: true
                text: Player.title
                color: Theme.textPrimary
                font.pixelSize: 28
                font.weight: Font.Bold
                wrapMode: Text.WordWrap
                maximumLineCount: 2
                elide: Text.ElideRight
            }
            Label {
                Layout.fillWidth: true
                text: "<a href='artist'>" + Player.artist + "</a>"
                      + (Player.album.length ? " · <a href='album'>" + Player.album + "</a>" : "")
                textFormat: Text.StyledText
                linkColor: Theme.textSecondary
                color: Theme.textSecondary
                font.pixelSize: Theme.fontBody + 2
                elide: Text.ElideRight
                onLinkActivated: (link) => link === "artist" ? view.openArtist(Player.albumArtist)
                                                              : view.openAlbum(Player.album, Player.albumArtist)
            }
        }

        LyricsView {
            Layout.fillWidth: true
            Layout.fillHeight: true
        }
    }
}
