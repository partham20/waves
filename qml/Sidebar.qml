import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Waves.Core

Rectangle {
    id: sidebar

    property string section: "home"
    signal navigate(string section)

    color: Theme.sidebar
    implicitWidth: 232

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 12
        spacing: 4

        RowLayout {
            Layout.margins: 8
            Layout.bottomMargin: 18
            spacing: 10
            Image {
                source: "qrc:/qt/qml/Waves/resources/icons/waves.png"
                sourceSize: Qt.size(64, 64)
                Layout.preferredWidth: 32
                Layout.preferredHeight: 32
                smooth: true
                mipmap: true
            }
            Label {
                text: "Waves"
                color: Theme.textPrimary
                font.pixelSize: 22
                font.weight: Font.Bold
                font.letterSpacing: -0.5
            }
        }

        Repeater {
            model: [
                { key: "home", label: qsTr("Home"), icon: "home" },
                { key: "songs", label: qsTr("Songs"), icon: "songs" },
                { key: "albums", label: qsTr("Albums"), icon: "album" },
                { key: "artists", label: qsTr("Artists"), icon: "artist" },
            ]
            delegate: SidebarButton {
                required property var modelData
                Layout.fillWidth: true
                text: modelData.label
                iconName: modelData.icon
                current: sidebar.section === modelData.key
                onClicked: sidebar.navigate(modelData.key)
            }
        }

        Item { Layout.fillHeight: true }

        // Scan progress
        ColumnLayout {
            Layout.fillWidth: true
            Layout.margins: 8
            visible: Library.scanning
            spacing: 6
            Label {
                text: qsTr("Scanning your music… %1 files").arg(Library.scannedFiles)
                color: Theme.textSecondary
                font.pixelSize: Theme.fontSmall
                Layout.fillWidth: true
                elide: Text.ElideRight
            }
            ProgressBar {
                Layout.fillWidth: true
                indeterminate: true
                implicitHeight: 3
                background: Rectangle { color: Theme.surface; radius: 2; implicitHeight: 3 }
            }
        }

        SidebarButton {
            Layout.fillWidth: true
            text: qsTr("Settings")
            iconName: "settings"
            current: sidebar.section === "settings"
            onClicked: sidebar.navigate("settings")
        }
    }
}
