import QtQuick 2.0
import Sailfish.Silica 1.0

Page {
    id: page

    property string searchText: ""
    readonly property string catalogState: appController.waterSearchCatalogState
    readonly property bool catalogLoading: catalogState === "loading"
    readonly property bool catalogReady: catalogState === "ready"
    readonly property bool catalogFailed: catalogState === "failed"
    readonly property bool catalogRefreshing: appController.waterSearchRefreshing
    readonly property bool showingSuggestions: appController.waterSearchShowingSuggestions
    readonly property bool hasResults: appController.waterSearchResults.length > 0
    readonly property bool showStaleError: page.catalogReady
        && appController.waterSearchError !== ""

    function isCurrent() {
        return page.status === PageStatus.Active && pageStack.currentPage === page
    }

    function openWater(waterName) {
        if (!waterName || !page.isCurrent())
            return
        pageStack.push(Qt.resolvedUrl("RiverPage.qml"), {
            requestedWater: waterName,
            returnToDashboard: false
        })
    }

    Component.onCompleted: {
        appController.onWaterSearchOpened()
        appController.searchWaters(page.searchText)
    }

    onStatusChanged: {
        if (page.status === PageStatus.Active)
            appController.onWaterSearchActivated()
    }

    Connections {
        target: Qt.application
        onStateChanged: {
            if (Qt.application.state === Qt.ApplicationActive
                    && page.status === PageStatus.Active)
                appController.onWaterSearchActivated()
        }
    }

    Column {
        id: headerColumn
        // Keep the header above the list/PullDownMenu overlay so the
        // SearchField stays tappable and keeps focus while results update.
        z: 10
        width: parent.width
        spacing: Theme.paddingMedium

        PageHeader {
            title: qsTr("Search water")
        }

        SearchField {
            id: searchField
            width: parent.width
            placeholderText: qsTr("Water name, e.g. Rhein")
            onTextChanged: {
                page.searchText = text
                appController.searchWaters(text)
            }

            EnterKey.enabled: text.length > 0
            EnterKey.iconSource: "image://theme/icon-m-search"
            EnterKey.onClicked: appController.searchWaters(text)
        }

        SectionHeader {
            visible: page.catalogReady && page.showingSuggestions && page.hasResults
            text: qsTr("Suggested waters")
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
            busy: page.catalogLoading || page.catalogRefreshing
            MenuItem {
                text: qsTr("Reload water list")
                onClicked: appController.reloadWaterSearchCatalog()
            }
        }

        header: Column {
            id: stateColumn
            visible: page.catalogLoading || page.catalogFailed || page.showStaleError
            width: listView.width
            height: visible ? implicitHeight + Theme.paddingMedium : 0
            spacing: Theme.paddingSmall
            y: Theme.paddingMedium

            Row {
                visible: page.catalogLoading
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                spacing: Theme.paddingSmall

                BusyIndicator {
                    id: loadingIndicator
                    size: BusyIndicatorSize.ExtraSmall
                    running: page.catalogLoading
                    anchors.verticalCenter: parent.verticalCenter
                }

                Label {
                    width: parent.width - parent.spacing - loadingIndicator.width
                    anchors.verticalCenter: parent.verticalCenter
                    font.pixelSize: Theme.fontSizeSmall
                    color: Theme.highlightColor
                    wrapMode: Text.Wrap
                    text: qsTr("Loading water list…")
                }
            }

            Label {
                visible: page.catalogFailed
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                font.pixelSize: Theme.fontSizeSmall
                color: Theme.highlightColor
                text: qsTr("Could not load water list")
            }

            Label {
                visible: page.catalogFailed && appController.waterSearchError !== ""
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                font.pixelSize: Theme.fontSizeExtraSmall
                color: Theme.secondaryColor
                text: appController.waterSearchError
            }

            Button {
                visible: page.catalogFailed
                enabled: !page.catalogRefreshing
                anchors.horizontalCenter: parent.horizontalCenter
                text: qsTr("Reload")
                onClicked: appController.reloadWaterSearchCatalog()
            }

            Label {
                visible: page.showStaleError
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                font.pixelSize: Theme.fontSizeSmall
                color: Theme.highlightColor
                text: qsTr("Could not refresh water list · showing cached waters")
            }

            Row {
                visible: page.showStaleError
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: Theme.paddingSmall

                BusyIndicator {
                    visible: page.catalogRefreshing
                    running: visible
                    size: BusyIndicatorSize.ExtraSmall
                    anchors.verticalCenter: parent.verticalCenter
                }

                Button {
                    enabled: !page.catalogRefreshing
                    height: Theme.itemSizeSmall
                    text: qsTr("Retry")
                    onClicked: appController.reloadWaterSearchCatalog()
                }
            }
        }

        ViewPlaceholder {
            enabled: page.catalogReady && listView.count === 0
            text: page.showingSuggestions
                  ? qsTr("No waters available")
                  : qsTr("No matching waters")
        }

        model: page.catalogReady ? appController.waterSearchResults : []
        delegate: BackgroundItem {
            id: resultItem
            width: ListView.view.width
            height: Theme.itemSizeMedium

            activeFocusOnTab: true
            Accessible.role: Accessible.Button
            Accessible.focusable: true
            Accessible.name: modelData
            Accessible.description: qsTr("Open River view")
            Accessible.onPressAction: page.openWater(modelData)
            Keys.onPressed: {
                if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter
                        || event.key === Qt.Key_Space) {
                    page.openWater(modelData)
                    event.accepted = true
                }
            }
            onClicked: page.openWater(modelData)

            Rectangle {
                anchors.fill: parent
                color: "transparent"
                border.width: 1
                border.color: Theme.highlightColor
                visible: resultItem.activeFocus
            }

            Label {
                anchors {
                    left: parent.left
                    leftMargin: Theme.horizontalPageMargin
                    right: parent.right
                    rightMargin: Theme.horizontalPageMargin
                    verticalCenter: parent.verticalCenter
                }
                font.pixelSize: Theme.fontSizeMedium
                color: resultItem.highlighted ? Theme.highlightColor : Theme.primaryColor
                text: modelData
                truncationMode: TruncationMode.Fade
            }
        }

        VerticalScrollDecorator {}
    }
}
