import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Waves.Core

Item {
    id: view

    VideoModel { id: videos; search: filter.text }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 28
        anchors.bottomMargin: 0
        spacing: 16

        RowLayout {
            ColumnLayout {
                spacing: 2
                Label { text: qsTr("Videos"); color: Theme.textPrimary; font.pixelSize: 30; font.weight: Font.Bold }
                Label { text: Theme.count(videos.count, qsTr("video"), qsTr("videos")); color: Theme.textSecondary; font.pixelSize: Theme.fontSmall }
            }
            Item { Layout.fillWidth: true }
            TextField {
                id: filter
                Layout.preferredWidth: 240
                placeholderText: qsTr("Filter videos")
                placeholderTextColor: Theme.textMuted
                color: Theme.textPrimary
                selectByMouse: true
                background: Rectangle { radius: 18; implicitHeight: 36; color: Theme.surface; border.color: filter.activeFocus ? Theme.accent : "transparent" }
            }
        }

        ListView {
            id: list
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            model: videos
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            delegate: ItemDelegate {
                id: item
                required property int index
                required property string title
                required property string folder
                required property string durationText
                required property string sizeText
                required property url thumbnailUrl
                width: list.width
                height: 76
                hoverEnabled: true
                onDoubleClicked: Player.openFiles([videos.urlAt(index)])
                background: Rectangle { radius: Theme.radius; color: item.hovered ? Theme.surfaceHover : "transparent" }
                contentItem: RowLayout {
                    spacing: 14
                    Rectangle {
                        Layout.preferredWidth: 107; Layout.preferredHeight: 60
                        radius: 6
                        clip: true
                        color: Theme.surfaceActive
                        Image { anchors.centerIn: parent; source: Theme.icon("video"); sourceSize: Qt.size(20, 20); opacity: 0.8; visible: thumb.status !== Image.Ready }
                        Image {
                            id: thumb
                            anchors.fill: parent
                            source: item.thumbnailUrl
                            fillMode: Image.PreserveAspectCrop
                            asynchronous: true
                            sourceSize.width: 214
                        }
                    }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 1
                        Label { Layout.fillWidth: true; text: item.title; color: Theme.textPrimary; elide: Text.ElideRight }
                        Label { Layout.fillWidth: true; text: item.folder; color: Theme.textSecondary; font.pixelSize: Theme.fontSmall; elide: Text.ElideRight }
                    }
                    Label { text: item.durationText; color: Theme.textSecondary; font.pixelSize: Theme.fontSmall }
                    Label { Layout.preferredWidth: 70; horizontalAlignment: Text.AlignRight; text: item.sizeText; color: Theme.textSecondary; font.pixelSize: Theme.fontSmall }
                    IconButton { iconName: "play"; iconSize: 14; implicitWidth: 30; visible: item.hovered; onClicked: Player.openFiles([videos.urlAt(item.index)]) }
                }
            }
            Label {
                anchors.centerIn: parent
                visible: videos.count === 0
                text: filter.text.length ? qsTr("No videos match") : qsTr("No videos in your folders yet. Waves lists video files it finds next to your music.")
                color: Theme.textSecondary
            }
        }
    }
}
