import QtQuick
import QtQuick.Controls
import Waves.Core

// "Add to playlist" submenu: existing playlists plus "New playlist…".
// Set trackModel and row (row -1 adds the whole model).
Menu {
    id: menu

    property var trackModel
    property int row: -1

    title: qsTr("Add to playlist")

    function addTo(id) {
        if (row < 0)
            Library.addModelToPlaylist(id, trackModel)
        else
            Library.addModelRowToPlaylist(id, trackModel, row)
    }

    MenuItem {
        text: qsTr("New playlist…")
        onTriggered: newDialog.open()
    }
    MenuSeparator { visible: playlists.count > 0 }

    Instantiator {
        model: PlaylistModel { id: playlists }
        delegate: MenuItem {
            required property int playlistId
            required property string name
            text: name
            onTriggered: menu.addTo(playlistId)
        }
        onObjectAdded: (index, object) => menu.insertItem(index + 2, object)
        onObjectRemoved: (index, object) => menu.removeItem(object)
    }

    TextInputDialog {
        id: newDialog
        parent: Overlay.overlay
        title: qsTr("New playlist")
        placeholder: qsTr("Playlist name")
        text: ""
        onSubmitted: (name) => {
            const id = Library.createPlaylist(name)
            if (id >= 0)
                menu.addTo(id)
        }
    }
}
