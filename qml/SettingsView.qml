import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Waves.Core

Item {
    id: view
    signal addFolder()

    Flickable {
        anchors.fill: parent
        contentHeight: column.implicitHeight + 56
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar {}

        ColumnLayout {
            id: column
            x: 28
            y: 28
            width: Math.min(parent.width - 56, 760)
            spacing: 14

            Label { text: qsTr("Settings"); color: Theme.textPrimary; font.pixelSize: 30; font.weight: Font.Bold }

            Label { text: qsTr("Music folders"); color: Theme.textPrimary; font.pixelSize: Theme.fontTitle; font.weight: Font.DemiBold; Layout.topMargin: 10 }
            Label {
                text: Theme.count(Library.trackCount, qsTr("song"), qsTr("songs")) + qsTr(" in your library")
                color: Theme.textSecondary
            }
            Repeater {
                model: Library.folders
                delegate: Rectangle {
                    required property string modelData
                    Layout.fillWidth: true
                    implicitHeight: 48
                    radius: Theme.radius
                    color: Theme.surface
                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 14
                        anchors.rightMargin: 6
                        Image { source: Theme.icon("folder"); sourceSize: Qt.size(18, 18) }
                        Label { Layout.fillWidth: true; text: modelData; color: Theme.textPrimary; elide: Text.ElideMiddle }
                        Button { text: qsTr("Remove"); flat: true; onClicked: Library.removeFolder(modelData) }
                    }
                }
            }
            RowLayout {
                spacing: 10
                Button { text: qsTr("Add folder"); highlighted: true; onClicked: view.addFolder() }
                Button { text: Library.scanning ? qsTr("Scanning…") : qsTr("Rescan"); enabled: !Library.scanning && Library.folders.length > 0; onClicked: Library.rescan() }
            }
            Label { visible: Library.lastError.length > 0; text: Library.lastError; color: Theme.danger; wrapMode: Text.WordWrap; Layout.fillWidth: true }

            Label { text: qsTr("Lyrics"); color: Theme.textPrimary; font.pixelSize: Theme.fontTitle; font.weight: Font.DemiBold; Layout.topMargin: 18 }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                color: Theme.textSecondary
                text: qsTr("Waves looks for a .lrc file with the same name as the song, in the same folder. If lyrics run early or late, nudge them here (milliseconds; positive shows lines sooner).")
            }
            RowLayout {
                spacing: 10
                SpinBox {
                    from: -10000; to: 10000; stepSize: 100
                    editable: true
                    value: Lyrics.userOffsetMs
                    onValueModified: Lyrics.userOffsetMs = value
                }
                Button { text: qsTr("Reset"); flat: true; onClicked: Lyrics.userOffsetMs = 0 }
            }

            Label { text: qsTr("About"); color: Theme.textPrimary; font.pixelSize: Theme.fontTitle; font.weight: Font.DemiBold; Layout.topMargin: 18 }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                color: Theme.textSecondary
                text: qsTr("Waves %1. Free software under the GNU GPL, version 3 or later.").arg(Qt.application.version)
                      + "\n" + qsTr("Powered by libVLC %1 from the VideoLAN project, Qt and TagLib.").arg(Player.libvlcVersion)
            }
        }
    }
}
