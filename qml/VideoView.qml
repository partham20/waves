import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Waves.Core

// Video playback filling the content area (or the whole screen).
// Controls fade in on mouse movement and hide after a moment.
Rectangle {
    id: view

    property bool fullscreen: false
    signal toggleFullscreen()
    signal close()

    color: "black"
    focus: true

    VideoOutput {
        id: output
        anchors.fill: parent
        source: Player.video
    }

    property bool controlsVisible: true
    Timer { id: hideTimer; interval: 2500; running: Player.playing; onTriggered: view.controlsVisible = false }
    function poke() { controlsVisible = true; hideTimer.restart() }

    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: view.controlsVisible ? Qt.ArrowCursor : Qt.BlankCursor
        onPositionChanged: view.poke()
        onClicked: { view.poke(); Player.togglePlayPause() }
        onDoubleClicked: view.toggleFullscreen()
    }

    Keys.onPressed: (event) => {
        if (event.key === Qt.Key_F) { view.toggleFullscreen(); event.accepted = true }
        else if (event.key === Qt.Key_Escape && view.fullscreen) { view.toggleFullscreen(); event.accepted = true }
        else if (event.key === Qt.Key_Right) { Player.seek(Player.position + 5000); view.poke(); event.accepted = true }
        else if (event.key === Qt.Key_Left) { Player.seek(Player.position - 5000); view.poke(); event.accepted = true }
    }

    // Top: title and close
    Rectangle {
        anchors.top: parent.top
        width: parent.width
        height: 72
        opacity: view.controlsVisible ? 1 : 0
        visible: opacity > 0
        Behavior on opacity { NumberAnimation { duration: 200 } }
        gradient: Gradient {
            GradientStop { position: 0; color: Qt.rgba(0, 0, 0, 0.7) }
            GradientStop { position: 1; color: "transparent" }
        }
        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 16
            anchors.rightMargin: 16
            IconButton { iconName: "back"; tip: qsTr("Back to library"); onClicked: view.close() }
            Label {
                Layout.fillWidth: true
                text: Player.title
                color: "white"
                font.pixelSize: 18
                font.weight: Font.DemiBold
                elide: Text.ElideRight
            }
        }
    }

    // Bottom: seek and controls
    Rectangle {
        id: controls
        anchors.bottom: parent.bottom
        width: parent.width
        height: 110
        opacity: view.controlsVisible ? 1 : 0
        visible: opacity > 0
        Behavior on opacity { NumberAnimation { duration: 200 } }
        gradient: Gradient {
            GradientStop { position: 0; color: "transparent" }
            GradientStop { position: 1; color: Qt.rgba(0, 0, 0, 0.8) }
        }
        HoverHandler { onHoveredChanged: if (hovered) { view.controlsVisible = true; hideTimer.stop() } else hideTimer.restart() }

        ColumnLayout {
            anchors.fill: parent
            anchors.leftMargin: 20
            anchors.rightMargin: 20
            anchors.bottomMargin: 12
            spacing: 4
            Item { Layout.fillHeight: true }
            RowLayout {
                Layout.fillWidth: true
                spacing: 10
                Label { text: Theme.formatTime(seek.pressed ? seek.value : Player.position); color: "white"; font.pixelSize: 12 }
                SeekBar {
                    id: seek
                    Layout.fillWidth: true
                    from: 0
                    to: Math.max(1, Player.duration)
                    Binding on value { value: Player.position; when: !seek.pressed }
                    onSeekRequested: (v) => Player.seek(v)
                }
                Label { text: Theme.formatTime(Player.duration); color: "white"; font.pixelSize: 12 }
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 6
                IconButton { iconName: "previous"; tip: qsTr("Previous"); onClicked: Player.previous() }
                IconButton { iconName: Player.playing ? "pause" : "play"; filled: true; implicitWidth: 40; tip: Player.playing ? qsTr("Pause") : qsTr("Play"); onClicked: Player.togglePlayPause() }
                IconButton { iconName: "next"; tip: qsTr("Next"); onClicked: Player.next() }
                IconButton {
                    iconName: Player.muted || Player.volume === 0 ? "volume-mute" : "volume"
                    tip: Player.muted ? qsTr("Unmute") : qsTr("Mute")
                    onClicked: Player.muted = !Player.muted
                }
                SeekBar { Layout.preferredWidth: 100; from: 0; to: 100; value: Player.volume; onMoved: Player.volume = Math.round(value) }
                Item { Layout.fillWidth: true }

                ToolButton {
                    text: Player.rate === 1 ? "1×" : Player.rate + "×"
                    font.pixelSize: 13
                    focusPolicy: Qt.NoFocus
                    ToolTip.visible: hovered; ToolTip.text: qsTr("Playback speed")
                    onClicked: speedMenu.popup()
                    Menu {
                        id: speedMenu
                        Repeater {
                            model: [0.5, 0.75, 1, 1.25, 1.5, 2]
                            MenuItem {
                                required property real modelData
                                text: modelData + "×"
                                checkable: true
                                checked: Math.abs(Player.rate - modelData) < 0.01
                                onTriggered: Player.rate = modelData
                            }
                        }
                    }
                }
                ToolButton {
                    text: qsTr("Audio")
                    font.pixelSize: 13
                    focusPolicy: Qt.NoFocus
                    visible: Player.audioTracks.length > 1
                    onClicked: audioMenu.popup()
                    Menu {
                        id: audioMenu
                        Repeater {
                            model: Player.audioTracks
                            MenuItem {
                                required property var modelData
                                text: modelData.name
                                checkable: true
                                checked: modelData.id === Player.audioTrack
                                onTriggered: Player.audioTrack = modelData.id
                            }
                        }
                    }
                }
                ToolButton {
                    text: qsTr("Subtitles")
                    font.pixelSize: 13
                    focusPolicy: Qt.NoFocus
                    onClicked: subtitleMenu.popup()
                    Menu {
                        id: subtitleMenu
                        Repeater {
                            model: Player.subtitleTracks
                            MenuItem {
                                required property var modelData
                                text: modelData.name
                                checkable: true
                                checked: modelData.id === Player.subtitleTrack
                                onTriggered: Player.subtitleTrack = modelData.id
                            }
                        }
                        MenuSeparator {}
                        MenuItem { text: qsTr("Add subtitle file…"); onTriggered: subtitleDialog.open() }
                    }
                }
                ToolButton {
                    text: output.fill ? qsTr("Fit") : qsTr("Fill")
                    font.pixelSize: 13
                    focusPolicy: Qt.NoFocus
                    ToolTip.visible: hovered; ToolTip.text: qsTr("Crop to fill the screen, or fit the whole picture")
                    onClicked: output.fill = !output.fill
                }
                ToolButton {
                    text: view.fullscreen ? qsTr("Exit full screen") : qsTr("Full screen")
                    font.pixelSize: 13
                    focusPolicy: Qt.NoFocus
                    onClicked: view.toggleFullscreen()
                }
            }
        }
    }

    SubtitleDialog { id: subtitleDialog }
}
