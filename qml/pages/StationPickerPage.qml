import QtQuick 2.0
import Sailfish.Silica 1.0
import "../components"

Page {
    id: page

    property string searchText: ""
    property bool openDashboardOnSelect: false
    readonly property string trimmedQuery: page.searchText.trim()
    readonly property bool pickerBusy: appController.pickerLocationLocating
        || appController.pickerLocationRefining
        || appController.pickerLocationWaitingForMetadata
    readonly property bool pickerHintEnded: appController.pickerLocationUsingRecentHint
        && !pickerBusy
    readonly property bool pickerShowStatus: page.trimmedQuery === ""
        && (pickerBusy
            || appController.pickerLocationError !== ""
            || pickerHintEnded
            || (appController.pickerLocationHasFix
                && appController.pickerLocationAccuracyM >= 0
                && appController.pickerNearbyStations.length > 0))

    Component.onCompleted: {
        appController.onStationPickerOpened()
        appController.clearNearbyStations("picker")
    }

    Component.onDestruction: {
        appController.cancelLocationLookup("picker")
        appController.clearNearbyStations("picker")
    }

    onStatusChanged: {
        if (status === PageStatus.Deactivating || status === PageStatus.Inactive) {
            appController.cancelLocationLookup("picker")
            appController.clearNearbyStations("picker")
        }
    }

    Connections {
        target: Qt.application
        onStateChanged: {
            if (Qt.application.state !== Qt.ApplicationActive)
                appController.cancelLocationLookup("picker")
        }
    }

    function startPickerLocation() {
        searchField.text = ""
        page.searchText = ""
        appController.searchStations("")
        appController.requestNearestStations("picker")
    }

    function cancelPickerLocation() {
        appController.cancelLocationLookup("picker")
    }

    function pickerStatusText() {
        if (appController.pickerLocationWaitingForMetadata)
            return qsTr("Finding nearby stations…")
        if (appController.pickerLocationRefining)
            return qsTr("Refining location…")
        if (appController.pickerLocationLocating)
            return qsTr("Locating…")
        return ""
    }

    function formatAccuracy(m) {
        if (!isFinite(m) || m < 0)
            return ""
        return qsTr("Accuracy ±%1 m").arg(Math.round(m))
    }

    Column {
        id: headerColumn
        // Keep the header above the list/PullDownMenu overlay so the
        // SearchField remains tappable and keeps focus while results update.
        z: 10
        width: parent.width
        spacing: Theme.paddingMedium

        PageHeader {
            title: qsTr("Select station")
        }

        Row {
            width: parent.width
            spacing: Theme.paddingSmall

            SearchField {
                id: searchField
                width: parent.width - gpsButton.width - parent.spacing
                placeholderText: qsTr("City name or river, e.g. Mannheim")
                onTextChanged: {
                    page.searchText = text
                    appController.searchStations(text)
                }

                EnterKey.enabled: text.length > 0
                EnterKey.iconSource: "image://theme/icon-m-search"
                EnterKey.onClicked: appController.searchStations(text)
            }

            IconButton {
                id: gpsButton
                width: Theme.itemSizeMedium
                height: Theme.itemSizeMedium
                icon.source: "image://theme/icon-m-gps"
                highlighted: page.pickerBusy
                onClicked: page.startPickerLocation()
            }
        }

        PanelBackground {
            visible: page.pickerShowStatus
            x: Theme.horizontalPageMargin
            width: parent.width - 2 * Theme.horizontalPageMargin
            height: visible ? pickerStatusColumn.height + 2 * Theme.paddingMedium : 0

            Column {
                id: pickerStatusColumn
                x: Theme.paddingMedium
                y: Theme.paddingMedium
                width: parent.width - 2 * Theme.paddingMedium
                spacing: Theme.paddingSmall

                Row {
                    visible: page.pickerStatusText() !== ""
                    width: parent.width
                    spacing: Theme.paddingSmall

                    BusyIndicator {
                        id: pickerStatusBusy
                        size: BusyIndicatorSize.ExtraSmall
                        running: page.pickerBusy
                        anchors.verticalCenter: parent.verticalCenter
                    }

                    Label {
                        width: parent.width - parent.spacing - pickerStatusBusy.width
                        wrapMode: Text.Wrap
                        font.pixelSize: Theme.fontSizeSmall
                        color: Theme.highlightColor
                        text: page.pickerStatusText()
                    }
                }

                Label {
                    visible: appController.pickerLocationError !== ""
                    width: parent.width
                    wrapMode: Text.Wrap
                    font.pixelSize: Theme.fontSizeSmall
                    color: Theme.errorColor
                    text: appController.pickerLocationError
                }

                Label {
                    visible: appController.pickerLocationUsingRecentHint
                             && appController.pickerLocationError === ""
                    width: parent.width
                    wrapMode: Text.Wrap
                    font.pixelSize: Theme.fontSizeExtraSmall
                    color: Theme.secondaryColor
                    text: appController.pickerLocationRefining
                          ? qsTr("Using recent location")
                          : qsTr("Using recent location; fresh fix unavailable")
                }

                Label {
                    visible: appController.pickerLocationHasFix
                             && appController.pickerLocationAccuracyM >= 0
                    width: parent.width
                    wrapMode: Text.Wrap
                    font.pixelSize: Theme.fontSizeExtraSmall
                    color: Theme.secondaryColor
                    text: page.formatAccuracy(appController.pickerLocationAccuracyM)
                }

                Row {
                    anchors.horizontalCenter: parent.horizontalCenter
                    spacing: Theme.paddingMedium
                    visible: page.pickerBusy
                             || appController.pickerLocationError !== ""
                             || page.pickerHintEnded

                    Button {
                        visible: page.pickerBusy
                        height: Theme.itemSizeSmall
                        text: qsTr("Cancel")
                        onClicked: page.cancelPickerLocation()
                    }

                    Button {
                        visible: appController.pickerLocationError !== ""
                                 || page.pickerHintEnded
                        height: Theme.itemSizeSmall
                        text: qsTr("Retry")
                        onClicked: page.startPickerLocation()
                    }
                }
            }
        }

        SectionHeader {
            visible: (page.trimmedQuery === ""
                      && appController.pickerNearbyStations.length > 0)
                     || (page.trimmedQuery.length < 2
                         && appController.recentStations.length > 0)
            text: (page.trimmedQuery === ""
                   && appController.pickerNearbyStations.length > 0)
                  ? qsTr("Nearby") : qsTr("Recent")
        }
    }

    SilicaListView {
        id: listView
        anchors {
            top: headerColumn.bottom
            left: parent.left
            right: parent.right
            bottom: parent.bottom
        }

        PullDownMenu {
            busy: appController.stationsLoading || page.pickerBusy
            MenuItem {
                text: qsTr("Nearby stations (GPS)")
                onClicked: page.startPickerLocation()
            }
            MenuItem {
                visible: page.pickerBusy
                text: qsTr("Cancel lookup")
                onClicked: appController.cancelLocationLookup("picker")
            }
            MenuItem {
                visible: appController.pickerNearbyStations.length > 0
                         || appController.pickerLocationError !== ""
                         || appController.pickerLocationHasFix
                text: qsTr("Clear nearby results")
                onClicked: appController.clearNearbyStations("picker")
            }
            MenuItem {
                text: qsTr("Reload station list")
                onClicked: appController.reloadStations()
            }
            MenuItem {
                text: qsTr("Settings")
                onClicked: pageStack.push(Qt.resolvedUrl("SettingsPage.qml"))
            }
        }

        ViewPlaceholder {
            enabled: listView.count === 0 && !appController.stationsLoading
                     && !(page.trimmedQuery.length < 2
                          && (page.pickerBusy
                              || appController.pickerLocationError !== ""))
            text: page.trimmedQuery.length < 2
                  ? qsTr("Search by city name or river")
                  : qsTr("No matching stations")
        }

        model: page.trimmedQuery.length >= 2
               ? appController.searchResults
               : ((page.trimmedQuery.length === 0
                   && appController.pickerNearbyStations.length > 0)
                  ? appController.pickerNearbyStations
                  : appController.recentStations)

        delegate: ListItem {
            id: delegate
            contentHeight: Theme.itemSizeMedium
            property bool hasDistance: modelData
                && modelData.distanceKm !== undefined
                && isFinite(modelData.distanceKm)

            Label {
                anchors {
                    left: parent.left
                    leftMargin: Theme.horizontalPageMargin
                    right: trailingRow.left
                    rightMargin: Theme.paddingMedium
                    verticalCenter: parent.verticalCenter
                }
                text: modelData.name + " / " + modelData.water
                color: delegate.highlighted ? Theme.highlightColor : Theme.primaryColor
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

                Label {
                    id: distanceLabel
                    visible: delegate.hasDistance
                    anchors.verticalCenter: parent.verticalCenter
                    font.pixelSize: Theme.fontSizeExtraSmall
                    color: Theme.secondaryColor
                    text: delegate.hasDistance
                          ? Number(modelData.distanceKm).toFixed(1) + " km" : ""
                }

                FavoriteButton {
                    width: Theme.itemSizeSmall
                    height: Theme.itemSizeSmall
                    favorite: appController.favoriteIds.indexOf(
                                  (modelData.id || "").toLowerCase()) !== -1
                    onClicked: appController.toggleFavorite(
                                   modelData.id, modelData.name, modelData.water)
                }
            }

            onClicked: {
                appController.selectStation(modelData.id, modelData.name, modelData.water)
                if (page.openDashboardOnSelect) {
                    pageStack.replace(Qt.resolvedUrl("DashboardPage.qml"))
                } else if (pageStack.depth > 1) {
                    pageStack.pop()
                } else {
                    pageStack.replace(Qt.resolvedUrl("DashboardPage.qml"))
                }
            }
        }

        VerticalScrollDecorator {}
    }

    BusyIndicator {
        anchors.centerIn: parent
        running: appController.stationsLoading
        size: BusyIndicatorSize.Large
    }

    Label {
        visible: appController.error !== "" && !appController.stationsLoading
        anchors {
            left: parent.left
            right: parent.right
            bottom: parent.bottom
            margins: Theme.horizontalPageMargin
        }
        wrapMode: Text.Wrap
        font.pixelSize: Theme.fontSizeExtraSmall
        color: Theme.errorColor
        text: appController.error
    }

    Connections {
        target: appController
        onStationListReady: {
            if (page.trimmedQuery.length >= 2) {
                appController.searchStations(page.trimmedQuery)
            }
        }
    }
}
