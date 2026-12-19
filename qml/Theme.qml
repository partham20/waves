pragma Singleton
import QtQuick

// Waves' look in one place: deep blue-black, with a cyan-to-indigo accent.
QtObject {
    readonly property color background: "#0B0E14"
    readonly property color sidebar: "#080A0F"
    readonly property color surface: "#141923"
    readonly property color surfaceHover: "#1C2330"
    readonly property color surfaceActive: "#243042"
    readonly property color playerBar: "#0E121A"
    readonly property color border: "#1F2633"

    readonly property color textPrimary: "#E8EEF2"
    readonly property color textSecondary: "#9AA6B2"
    readonly property color textMuted: "#5E6A78"

    readonly property color accent: "#22D3EE"
    readonly property color accentAlt: "#6366F1"
    readonly property color danger: "#F87171"

    readonly property int radius: 8
    readonly property int radiusLarge: 14
    readonly property int spacing: 8

    readonly property string fontFamily: Qt.platform.os === "windows" ? "Segoe UI Variable Text" : ""
    readonly property int fontSmall: 12
    readonly property int fontBody: 14
    readonly property int fontTitle: 22
    readonly property int fontHero: 44

    function icon(name) {
        return "qrc:/qt/qml/Waves/resources/icons/" + name + ".svg"
    }

    function count(n, one, many) {
        return n + " " + (n === 1 ? one : many)
    }

    function formatTime(ms) {
        if (!ms || ms < 0)
            return "0:00"
        const total = Math.floor(ms / 1000)
        const h = Math.floor(total / 3600)
        const m = Math.floor((total % 3600) / 60)
        const s = total % 60
        const ss = s < 10 ? "0" + s : "" + s
        if (h > 0)
            return h + ":" + (m < 10 ? "0" + m : m) + ":" + ss
        return m + ":" + ss
    }
}
