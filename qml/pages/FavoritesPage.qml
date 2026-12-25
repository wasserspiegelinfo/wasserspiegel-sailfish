import QtQuick 2.0
import Sailfish.Silica 1.0
import "../components"

Page {
    id: page

    property var mapPage: null

    SilicaListView {
        id: listView
        anchors.fill: parent
        model: appController.favoriteStations

        header: PageHeader {
            title: qsTr("Favorites")
        }

        delegate: ListItem {
            id: favoriteRow
            contentHeight: Theme.itemSizeMedium

            readonly property bool available: modelData.available !== false
            readonly property bool canLocate: favoriteRow.available
                && page.mapPage !== null
                && page.mapPage.hasCoordinates(modelData.id)

            Label {
                anchors {
                    left: parent.left
                    leftMargin: Theme.horizontalPageMargin
                    right: trailingRow.left
                    rightMargin: Theme.paddingMedium
                    verticalCenter: parent.verticalCenter
                }
                text: modelData.name + " / " + modelData.water
                      + (favoriteRow.available ? "" : " · " + qsTr("Unavailable"))
                color: favoriteRow.available
                       ? (favoriteRow.highlighted ? Theme.highlightColor : Theme.primaryColor)
                       : Theme.secondaryColor
                opacity: favoriteRow.available ? 1.0 : 0.65
                truncationMode: TruncationMode.Fade
            }

            Row {
                id: trailingRow
                anchors {
                    right: parent.right
                    rightMargin: Theme.horizontalPageMargin
                    verticalCenter: parent.verticalCenter
                }
                spacing: Theme.paddingSmall

                IconButton {
                    width: Theme.itemSizeSmall
                    height: Theme.itemSizeSmall
                    visible: favoriteRow.canLocate
                    icon.source: "image://theme/icon-m-location"
                    onClicked: {
                        if (page.mapPage && favoriteRow.canLocate) {
                            page.mapPage.locateStation(modelData)
                            pageStack.pop()
                        }
                    }
                }

                FavoriteButton {
                    width: Theme.itemSizeSmall
                    height: Theme.itemSizeSmall
                    favorite: true
                    onClicked: appController.removeFavorite(modelData.id)
                }
            }

            onClicked: {
                if (!favoriteRow.available)
                    return
                appController.selectStation(modelData.id, modelData.name, modelData.water)
                pageStack.push(Qt.resolvedUrl("DashboardPage.qml"))
            }
        }

        ViewPlaceholder {
            enabled: listView.count === 0
            text: qsTr("No favorite stations yet")
        }

        VerticalScrollDecorator {}
    }
}
