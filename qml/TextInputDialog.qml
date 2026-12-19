import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Small modal that asks for one line of text, e.g. a playlist name.
Dialog {
    id: dialog

    property alias text: field.text
    property string placeholder
    signal submitted(string text)

    modal: true
    anchors.centerIn: Overlay.overlay
    width: 380
    standardButtons: Dialog.Ok | Dialog.Cancel
    onOpened: { field.forceActiveFocus(); field.selectAll() }
    onAccepted: if (field.text.trim().length) submitted(field.text.trim())

    background: Rectangle { color: Theme.surface; radius: Theme.radiusLarge; border.color: Theme.border }

    contentItem: ColumnLayout {
        TextField {
            id: field
            Layout.fillWidth: true
            placeholderText: dialog.placeholder
            color: Theme.textPrimary
            selectByMouse: true
            onAccepted: dialog.accept()
        }
    }
}
