import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Waves.Core

// Side panel listing the play queue.
Rectangle {
    id: panel
    signal close()

    color: Theme.sidebar
    implicitWidth: 340

    Rectangle { anchors.left: parent.left; height: parent.height; width: 1; color: Theme.border }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 16
        spacing: 12

        RowLayout {
            Label { text: qsTr("Queue"); color: Theme.textPrimary; font.pixelSize: Theme.fontTitle; font.weight: Font.Bold; Layout.fillWidth: true }
            IconButton { iconName: "back"; rotation: 180; tip: qsTr("Hide queue"); onClicked: panel.close() }
        }

        ListView {
            id: list
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            model: Player.queue
            spacing: 2
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            Component.onCompleted: positionViewAtIndex(Math.max(0, Player.queue.currentIndex), ListView.Beginning)

            delegate: ItemDelegate {
                id: item
                required property int index
                required property string title
                required property string artist
                required property url coverUrl
                required property bool isCurrent
                width: list.width
                height: 56
                hoverEnabled: true
                onDoubleClicked: Player.playQueueIndex(index)
                background: Rectangle {
                    radius: Theme.radius
                    color: item.isCurrent ? Theme.surfaceActive : (item.hovered ? Theme.surface : "transparent")
                }
                contentItem: RowLayout {
                    spacing: 10
                    CoverImage { Layout.preferredWidth: 40; Layout.preferredHeight: 40; source: item.coverUrl }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 1
                        Label { Layout.fillWidth: true; text: item.title; elide: Text.ElideRight; color: item.isCurrent ? Theme.accent : Theme.textPrimary }
                        Label { Layout.fillWidth: true; text: item.artist; elide: Text.ElideRight; color: Theme.textSecondary; font.pixelSize: Theme.fontSmall }
                    }
                    ToolButton {
                        visible: item.hovered
                        text: "\u2715"
                        focusPolicy: Qt.NoFocus
                        ToolTip.visible: hovered
                        ToolTip.text: qsTr("Remove from queue")
                        onClicked: Player.removeFromQueue(item.index)
                    }
                }
            }

            Label {
                anchors.centerIn: parent
                visible: list.count === 0
                text: qsTr("The queue is empty")
                color: Theme.textSecondary
            }
        }
    }
}
