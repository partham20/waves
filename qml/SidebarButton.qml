import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

AbstractButton {
    id: control

    property string iconName
    property bool current: false

    implicitHeight: 40
    hoverEnabled: true
    focusPolicy: Qt.NoFocus

    background: Rectangle {
        radius: Theme.radius
        color: control.current ? Theme.surfaceActive : (control.hovered ? Theme.surface : "transparent")
        Rectangle {
            visible: control.current
            width: 3; height: 18; radius: 2
            anchors.verticalCenter: parent.verticalCenter
            anchors.left: parent.left
            color: Theme.accent
        }
    }

    contentItem: RowLayout {
        spacing: 14
        Item { Layout.preferredWidth: 4 }
        Image {
            source: Theme.icon(control.iconName)
            sourceSize: Qt.size(20, 20)
            Layout.preferredWidth: 20
            Layout.preferredHeight: 20
            opacity: control.current || control.hovered ? 1 : 0.7
        }
        Label {
            Layout.fillWidth: true
            text: control.text
            color: control.current ? Theme.textPrimary : Theme.textSecondary
            font.pixelSize: Theme.fontBody
            font.weight: control.current ? Font.DemiBold : Font.Normal
            elide: Text.ElideRight
        }
    }
}
