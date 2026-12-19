import QtQuick
import QtQuick.Controls

// A round, icon-only button. "active" shows an accent dot under the icon
// (for toggles like shuffle and repeat).
AbstractButton {
    id: control

    property string iconName
    property int iconSize: 20
    property bool active: false
    property bool filled: false        // white disc behind the icon (the main play button)
    property string tip: ""

    implicitWidth: Math.max(iconSize + 16, 32)
    implicitHeight: implicitWidth
    hoverEnabled: true
    focusPolicy: Qt.NoFocus

    ToolTip.visible: tip.length > 0 && hovered
    ToolTip.delay: 600
    ToolTip.text: tip

    background: Rectangle {
        radius: width / 2
        color: control.filled ? (control.pressed ? "#C9D3DB" : "#FFFFFF")
                              : (control.pressed ? Theme.surfaceActive : (control.hovered ? Theme.surfaceHover : "transparent"))
        scale: control.filled && control.hovered ? 1.06 : 1.0
        Behavior on scale { NumberAnimation { duration: 120 } }
    }

    contentItem: Item {
        Image {
            anchors.centerIn: parent
            source: control.iconName.length ? Theme.icon(control.iconName + (control.filled ? "-dark" : "")) : ""
            sourceSize: Qt.size(control.iconSize, control.iconSize)
            width: control.iconSize
            height: control.iconSize
            opacity: control.enabled ? (control.active || control.hovered || control.filled ? 1.0 : 0.75) : 0.3
        }
        Rectangle {
            visible: control.active
            width: 4; height: 4; radius: 2
            color: Theme.accent
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 1
        }
    }
}
