import QtQuick

// Album art with a gradient placeholder when the song has none.
Rectangle {
    id: root

    property url source
    property bool round: false

    radius: round ? width / 2 : 6
    clip: true
    gradient: Gradient {
        orientation: Gradient.Vertical
        GradientStop { position: 0; color: "#1E293B" }
        GradientStop { position: 1; color: "#0F172A" }
    }

    Image {
        anchors.centerIn: parent
        width: parent.width * 0.4
        height: width
        sourceSize: Qt.size(64, 64)
        source: Theme.icon("songs")
        opacity: 0.35
        visible: img.status !== Image.Ready
    }

    Image {
        id: img
        anchors.fill: parent
        source: root.source
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        cache: true
        smooth: true
        mipmap: true
        sourceSize: Qt.size(Math.min(1024, Math.ceil(root.width * 2)), Math.min(1024, Math.ceil(root.height * 2)))
        opacity: status === Image.Ready ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: 180 } }
    }
}
