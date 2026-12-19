import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Waves.Core

// First run: ask for a music folder.
Item {
    signal addFolder()

    ColumnLayout {
        anchors.centerIn: parent
        width: Math.min(parent.width - 64, 460)
        spacing: 14

        Image {
            Layout.alignment: Qt.AlignHCenter
            source: "qrc:/qt/qml/Waves/resources/icons/waves.png"
            sourceSize: Qt.size(192, 192)
            Layout.preferredWidth: 96
            Layout.preferredHeight: 96
            smooth: true
            mipmap: true
        }
        Label {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            text: qsTr("Welcome to Waves")
            color: Theme.textPrimary
            font.pixelSize: 30
            font.weight: Font.Bold
        }
        Label {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.WordWrap
            text: qsTr("Choose the folder with your music. Waves reads the tags and covers, and shows synced lyrics from .lrc files next to your songs.")
            color: Theme.textSecondary
        }
        Button {
            Layout.alignment: Qt.AlignHCenter
            Layout.topMargin: 8
            text: qsTr("Choose music folder")
            highlighted: true
            onClicked: addFolder()
        }
        Label {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            text: qsTr("You can also drag songs or video files onto this window to play them.")
            color: Theme.textMuted
            font.pixelSize: Theme.fontSmall
        }
    }
}
