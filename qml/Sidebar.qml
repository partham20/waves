import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Waves.Core

Rectangle {
    id: sidebar

    property string section: "home"
    property int currentPlaylist: -1
    signal navigate(string section)
    signal openPlaylist(int playlistId)
    signal openFiles()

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
                { key: "search", label: qsTr("Search"), icon: "search" },
                { key: "songs", label: qsTr("Songs"), icon: "songs" },
                { key: "albums", label: qsTr("Albums"), icon: "album" },
                { key: "artists", label: qsTr("Artists"), icon: "artist" },
                { key: "videos", label: qsTr("Videos"), icon: "video" },
                { key: "playlists", label: qsTr("Playlists"), icon: "playlist" },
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

        // Playlists, newest first
        Rectangle { Layout.fillWidth: true; Layout.topMargin: 10; Layout.bottomMargin: 6; height: 1; color: Theme.border }
        ListView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            model: PlaylistModel {}
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            delegate: ItemDelegate {
                id: pl
                required property int playlistId
                required property string name
                width: ListView.view.width
                height: 34
                hoverEnabled: true
                onClicked: sidebar.openPlaylist(playlistId)
                background: Rectangle {
                    radius: Theme.radius
                    color: sidebar.currentPlaylist === pl.playlistId ? Theme.surfaceActive : (pl.hovered ? Theme.surface : "transparent")
                }
                contentItem: Label {
                    leftPadding: 10
                    text: pl.name
                    color: sidebar.currentPlaylist === pl.playlistId ? Theme.textPrimary : Theme.textSecondary
                    elide: Text.ElideRight
                    verticalAlignment: Text.AlignVCenter
                }
            }
        }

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
            text: qsTr("Open file…")
            iconName: "open"
            onClicked: sidebar.openFiles()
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
