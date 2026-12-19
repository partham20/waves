import QtQuick
import QtQuick.Dialogs
import Waves.Core

FileDialog {
    title: qsTr("Choose a subtitle file")
    nameFilters: [qsTr("Subtitles (*.srt *.ass *.ssa *.vtt *.sub *.idx *.smi)"), qsTr("All files (*)")]
    onAccepted: Player.addSubtitleFile(selectedFile)
}
