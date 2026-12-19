import QtQuick 2.0
import Sailfish.Silica 1.0

Page {
    id: page

    property string testResult
    property bool testOk: false

    SilicaFlickable {
        anchors.fill: parent
        contentHeight: content.height

        Column {
            id: content
            width: parent.width
            spacing: Theme.paddingLarge

            PageHeader {
                title: qsTr("Settings")
            }

            TextField {
                id: apiBaseField
                width: parent.width
                label: qsTr("API URL")
                placeholderText: "https://api.wasserspiegel.info"
                text: appController.apiBase
                inputMethodHints: Qt.ImhUrlCharactersOnly
                EnterKey.enabled: true
                EnterKey.iconSource: "image://theme/icon-m-enter-accept"
                EnterKey.onClicked: saveButton.clicked()
            }

            Label {
                width: parent.width - 2 * Theme.horizontalPageMargin
                x: Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                font.pixelSize: Theme.fontSizeExtraSmall
                color: Theme.secondaryColor
                text: qsTr("Leave empty to use the default API URL. No token is needed.")
            }

            Button {
                id: saveButton
                anchors.horizontalCenter: parent.horizontalCenter
                text: qsTr("Save & test")

                onClicked: {
                    testResult = ""
                    appController.applySettings(apiBaseField.text.trim())
                    appController.testConnection()
                }
            }

            Label {
                visible: page.testResult !== ""
                width: parent.width - 2 * Theme.horizontalPageMargin
                x: Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                horizontalAlignment: Text.AlignHCenter
                font.pixelSize: Theme.fontSizeSmall
                color: page.testOk ? Theme.highlightColor : Theme.errorColor
                text: page.testResult
            }

            SectionHeader {
                text: qsTr("About")
            }

            BackgroundItem {
                width: parent.width
                onClicked: pageStack.push(Qt.resolvedUrl("AboutPage.qml"))

                Label {
                    anchors {
                        left: parent.left
                        leftMargin: Theme.horizontalPageMargin
                        verticalCenter: parent.verticalCenter
                    }
                    text: qsTr("About this app")
                    color: Theme.highlightColor
                    font.pixelSize: Theme.fontSizeSmall
                }
            }
        }
    }

    Connections {
        target: appController
        onConnectionTested: {
            page.testOk = ok
            page.testResult = message
            if (ok) {
                // URL works - go back so the dashboard refreshes
                autoPop.start()
            }
        }
    }

    Timer {
        id: autoPop
        interval: 1500
        onTriggered: pageStack.pop()
    }
}
