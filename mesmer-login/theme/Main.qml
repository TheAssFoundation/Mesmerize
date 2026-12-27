// Based on sddm-astronaut-theme https://github.com/Keyitdev/sddm-astronaut-theme
// Copyright (C) 2022-2025 Keyitdev
// Based on https://github.com/MarianArlt/sddm-sugar-dark
// Distributed under the GPLv3+ License https://www.gnu.org/licenses/gpl-3.0.html
// Changed for mesmer-login-sddm-theme (Mesmerize), 2026: nothing but the form. The wallpaper and the glass clock are
// behind this window, drawn by the same programs as on the desktop, so that they stay when this window goes.

import QtQuick
import QtQuick.Layouts
import QtQuick.Controls
import QtQuick.Effects

import "Components"

Pane {
    id: root

    /// Between the password and the answer: the form makes way for the desktop.
    property bool loggingIn: false

    readonly property var view: Window.window
    onViewChanged: if (view) view.color = "transparent"

    width: Screen.width
    height: Screen.height
    padding: 0
    background: null

    LayoutMirroring.enabled: Qt.application.layoutDirection === Qt.RightToLeft
    LayoutMirroring.childrenInherit: true

    palette.window: config.BackgroundColor
    palette.highlight: config.HighlightBackgroundColor
    palette.highlightedText: config.HighlightTextColor
    palette.buttonText: config.HoverSystemButtonsIconsColor

    font.family: config.Font
    font.pointSize: config.FontSize !== "" ? config.FontSize : Math.round(height / 83) || 13

    focus: true

    MouseArea {
        anchors.fill: parent
        onClicked: root.forceActiveFocus()
    }

    Item {
        anchors.fill: parent

        opacity: root.loggingIn ? 0 : 1
        enabled: !root.loggingIn
        Behavior on opacity {
            NumberAnimation {
                duration: 180
                easing.type: Easing.InOutQuad
            }
        }

        LoginForm {
            id: form

            height: parent.height
            width: parent.width / 2.5
            anchors.horizontalCenter: parent.horizontalCenter

            // A video can be any colour behind the words.
            layer.enabled: true
            layer.effect: MultiEffect {
                shadowEnabled: true
                shadowColor: "#000000"
                shadowOpacity: 0.75
                shadowBlur: 0.35
                shadowVerticalOffset: 1
            }
        }

        Loader {
            id: virtualKeyboard

            source: "Components/VirtualKeyboard.qml"
            width: parent.width * 0.4
            anchors.horizontalCenter: parent.horizontalCenter
            y: root.height - root.height / 4
            opacity: 0
            state: "hidden"

            function switchState() {
                state = state == "hidden" ? "visible" : "hidden"
                item.activated = state == "visible"
                state == "visible" ? Qt.inputMethod.show() : Qt.inputMethod.hide()
            }

            states: State {
                name: "visible"
                PropertyChanges {
                    target: virtualKeyboard
                    y: root.height - virtualKeyboard.height
                    opacity: 1
                }
            }
            transitions: Transition {
                NumberAnimation {
                    properties: "y, opacity"
                    duration: 100
                    easing.type: Easing.OutQuad
                }
            }
        }
    }

    // No answer at all: the form must not stay away.
    Timer {
        interval: 12000
        running: root.loggingIn
        onTriggered: root.loggingIn = false
    }
}
