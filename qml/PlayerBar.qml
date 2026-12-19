import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Waves.Core

// The bar along the bottom: what's playing, transport controls, seek, volume.
Rectangle {
    id: bar

    property bool nowPlayingOpen: false
    property bool queueOpen: false
    signal toggleNowPlaying()
    signal toggleQueue()

    color: Theme.playerBar
    implicitHeight: 92

    Rectangle { anchors.top: parent.top; width: parent.width; height: 1; color: Theme.border }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 16
        anchors.rightMargin: 16
        spacing: 16

        // Now playing summary
        RowLayout {
            Layout.preferredWidth: 300
            Layout.minimumWidth: 180
            Layout.fillWidth: true
            Layout.maximumWidth: 360
            spacing: 12
            visible: Player.hasTrack

            CoverImage {
                Layout.preferredWidth: 58
                Layout.preferredHeight: 58
                source: Player.coverUrl
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: bar.toggleNowPlaying()
                }
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2
                Label {
                    Layout.fillWidth: true
                    text: Player.title
                    color: Theme.textPrimary
                    font.pixelSize: Theme.fontBody
                    font.weight: Font.DemiBold
                    elide: Text.ElideRight
                }
                Label {
                    Layout.fillWidth: true
                    text: Player.artist
                    color: Theme.textSecondary
                    font.pixelSize: Theme.fontSmall
                    elide: Text.ElideRight
                }
            }
        }
        Item { Layout.preferredWidth: 300; Layout.fillWidth: true; Layout.maximumWidth: 360; visible: !Player.hasTrack }

        // Transport and seek
        ColumnLayout {
            Layout.fillWidth: true
            Layout.maximumWidth: 720
            spacing: 2

            RowLayout {
                Layout.alignment: Qt.AlignHCenter
                spacing: 10
                IconButton {
                    iconName: "shuffle"; iconSize: 18
                    active: Player.shuffle
                    tip: Player.shuffle ? qsTr("Shuffle on") : qsTr("Shuffle off")
                    onClicked: Player.shuffle = !Player.shuffle
                }
                IconButton { iconName: "previous"; iconSize: 20; tip: qsTr("Previous"); onClicked: Player.previous() }
                IconButton {
                    iconName: Player.playing ? "pause" : "play"
                    iconSize: 20
                    filled: true
                    implicitWidth: 40
                    enabled: Player.hasTrack || Player.queue.count > 0
                    tip: Player.playing ? qsTr("Pause") : qsTr("Play")
                    onClicked: Player.togglePlayPause()
                }
                IconButton { iconName: "next"; iconSize: 20; tip: qsTr("Next"); onClicked: Player.next() }
                IconButton {
                    iconName: Player.repeat === Player.RepeatOne ? "repeat-one" : "repeat"
                    iconSize: 18
                    active: Player.repeat !== Player.RepeatOff
                    tip: Player.repeat === Player.RepeatOff ? qsTr("Repeat off")
                         : Player.repeat === Player.RepeatAll ? qsTr("Repeat all") : qsTr("Repeat one")
                    onClicked: Player.cycleRepeat()
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Label {
                    text: Theme.formatTime(seek.pressed ? seek.value : Player.position)
                    color: Theme.textSecondary
                    font.pixelSize: 11
                    Layout.preferredWidth: 40
                    horizontalAlignment: Text.AlignRight
                }
                SeekBar {
                    id: seek
                    Layout.fillWidth: true
                    from: 0
                    to: Math.max(1, Player.duration)
                    enabled: Player.hasTrack
                    // Follow playback unless the user is dragging.
                    Binding on value { value: Player.position; when: !seek.pressed }
                    onSeekRequested: (v) => Player.seek(v)
                }
                Label {
                    text: Theme.formatTime(Player.duration)
                    color: Theme.textSecondary
                    font.pixelSize: 11
                    Layout.preferredWidth: 40
                }
            }
        }

        // Right side: lyrics, queue, volume
        RowLayout {
            Layout.preferredWidth: 300
            Layout.fillWidth: true
            Layout.maximumWidth: 360
            spacing: 4
            Item { Layout.fillWidth: true }
            IconButton {
                iconName: "lyrics"; iconSize: 18
                active: bar.nowPlayingOpen
                tip: Lyrics.available ? qsTr("Lyrics") : qsTr("Now playing")
                onClicked: bar.toggleNowPlaying()
            }
            IconButton {
                iconName: "queue"; iconSize: 18
                active: bar.queueOpen
                tip: qsTr("Queue")
                onClicked: bar.toggleQueue()
            }
            IconButton {
                iconName: Player.muted || Player.volume === 0 ? "volume-mute" : "volume"
                iconSize: 18
                tip: Player.muted ? qsTr("Unmute") : qsTr("Mute")
                onClicked: Player.muted = !Player.muted
            }
            SeekBar {
                Layout.preferredWidth: 110
                from: 0; to: 100
                value: Player.volume
                fillColor: hovered || pressed ? Theme.accent : Theme.textPrimary
                onMoved: Player.volume = Math.round(value)
            }
        }
    }
}
