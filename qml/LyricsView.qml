import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Waves.Core

// Synced lyrics: the current line is bright and kept a third of the way down;
// lines already sung fade. Scrolling by hand pauses following for a few
// seconds. Click a line to jump there.
Item {
    id: root

    property bool following: true

    Timer {
        id: resumeFollow
        interval: 4000
        onTriggered: root.following = true
    }

    ListView {
        id: list
        anchors.fill: parent
        visible: Lyrics.synced
        model: Lyrics
        clip: true
        spacing: 6
        boundsBehavior: Flickable.StopAtBounds
        currentIndex: Lyrics.currentIndex
        highlightFollowsCurrentItem: root.following
        highlightRangeMode: root.following ? ListView.ApplyRange : ListView.NoHighlightRange
        preferredHighlightBegin: height * 0.33
        preferredHighlightEnd: height * 0.33 + 60
        highlightMoveDuration: 450
        highlightMoveVelocity: -1
        header: Item { height: list.height * 0.33 }
        footer: Item { height: list.height * 0.6 }
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        onMovementStarted: {
            root.following = false
            resumeFollow.stop()
        }
        onMovementEnded: resumeFollow.restart()

        delegate: Item {
            id: line
            required property int index
            required property string text
            readonly property bool current: index === Lyrics.currentIndex
            readonly property bool past: index < Lyrics.currentIndex

            width: list.width
            height: label.implicitHeight

            Label {
                id: label
                width: parent.width
                text: line.text.length ? line.text : "\u266A"
                wrapMode: Text.WordWrap
                font.pixelSize: 28
                font.weight: Font.Bold
                color: line.current ? Theme.textPrimary : (line.past ? Theme.textMuted : Theme.textSecondary)
                opacity: line.current ? 1.0 : (line.past ? 0.55 : 0.8)
                scale: line.current ? 1.0 : 0.97
                transformOrigin: Item.Left
                topPadding: 6
                bottomPadding: 6
                Behavior on color { ColorAnimation { duration: 250 } }
                Behavior on opacity { NumberAnimation { duration: 250 } }
                Behavior on scale { NumberAnimation { duration: 250 } }
            }

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    const t = Lyrics.timeAt(line.index)
                    if (t >= 0)
                        Player.seek(t)
                    root.following = true
                }
            }
        }
    }

    // Plain (unsynced) lyrics
    Flickable {
        anchors.fill: parent
        visible: !Lyrics.synced && Lyrics.plainText.length > 0
        contentHeight: plain.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar {}
        Label {
            id: plain
            width: parent.width
            text: Lyrics.plainText
            wrapMode: Text.WordWrap
            color: Theme.textPrimary
            font.pixelSize: 20
            lineHeight: 1.35
        }
    }

    ColumnLayout {
        anchors.centerIn: parent
        width: Math.min(parent.width, 380)
        visible: !Lyrics.available
        spacing: 8
        Label {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            text: Player.hasTrack ? qsTr("No lyrics for this song") : qsTr("Nothing playing")
            color: Theme.textPrimary
            font.pixelSize: Theme.fontTitle
            font.weight: Font.Bold
        }
        Label {
            Layout.fillWidth: true
            visible: Player.hasTrack
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.WordWrap
            text: qsTr("Put an .lrc file with the same name next to the song, and Waves will show it in time with the music.")
            color: Theme.textSecondary
        }
    }

    Button {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 12
        visible: Lyrics.synced && !root.following
        text: qsTr("Back to current line")
        onClicked: {
            root.following = true
            list.positionViewAtIndex(Math.max(0, Lyrics.currentIndex), ListView.Center)
        }
    }
}
