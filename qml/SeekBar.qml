import QtQuick
import QtQuick.Controls

// Thin progress bar that thickens on hover; seeks when released.
Slider {
    id: control

    property real trackHeight: hovered || pressed ? 6 : 4
    property color fillColor: hovered || pressed ? Theme.accent : Theme.textPrimary

    signal seekRequested(real value)

    hoverEnabled: true
    focusPolicy: Qt.NoFocus
    live: true
    implicitHeight: 16
    onPressedChanged: if (!pressed) seekRequested(value)

    background: Rectangle {
        x: control.leftPadding
        y: control.topPadding + control.availableHeight / 2 - height / 2
        width: control.availableWidth
        height: control.trackHeight
        radius: height / 2
        color: Theme.surfaceActive

        Rectangle {
            width: control.visualPosition * parent.width
            height: parent.height
            radius: height / 2
            color: control.fillColor
        }
        Behavior on height { NumberAnimation { duration: 100 } }
    }

    handle: Rectangle {
        x: control.leftPadding + control.visualPosition * (control.availableWidth - width)
        y: control.topPadding + control.availableHeight / 2 - height / 2
        width: 12; height: 12; radius: 6
        color: "#FFFFFF"
        visible: control.hovered || control.pressed
    }
}
