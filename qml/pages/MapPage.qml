import QtQuick 2.0
import Sailfish.Silica 1.0
import "../components"

Page {
    id: page

    property string previewStationId: ""
    property double previewDistanceKm: -1
    property var stationList: []
    property var stationById: ({})
    property string freshnessTimeText: ""
    property bool showCachedNotice: false
    property bool legendVisible: false

    readonly property var previewStation: page.stationById[page.previewStationId] || null

    Component.onCompleted: {
        appController.onMapOpened()
        syncMapState()
    }

    onStatusChanged: {
        if (status === PageStatus.Active)
            appController.onMapActivated()
    }

    Connections {
        target: appController
        onMapOverviewChanged: page.syncMapState()
        onMapErrorChanged: page.syncMapState()
    }

    Connections {
        target: Qt.application
        onStateChanged: {
            if (Qt.application.state === Qt.ApplicationActive)
                appController.onMapActivated()
        }
    }

    function syncMapState() {
        var list = appController.mapStations
        var lookup = {}
        for (var i = 0; i < list.length; ++i) {
            if (list[i] && list[i].id)
                lookup[list[i].id] = list[i]
        }
        stationList = list
        stationById = lookup
        if (previewStationId !== "" && !lookup[previewStationId]) {
            previewStationId = ""
            previewDistanceKm = -1
        }
        updateDerivedState()
    }

    function updateDerivedState() {
        if (appController.mapGeneratedAtMs > 0) {
            freshnessTimeText = Format.formatDate(
                new Date(appController.mapGeneratedAtMs), Formatter.Timepoint)
        } else {
            freshnessTimeText = ""
        }
        showCachedNotice = appController.mapFreshnessState === "failed"
            || appController.mapFreshnessState === "stale"
            || appController.mapUsingCatalogFallback
    }

    function hasCoordinates(id) {
        var s = stationById[id]
        return !!(s && isFinite(s.latitude) && isFinite(s.longitude))
    }

    function openDetails() {
        if (!previewStation)
            return
        appController.selectStation(previewStation.id, previewStation.name, previewStation.water)
        pageStack.push(Qt.resolvedUrl("DashboardPage.qml"))
    }

    function commitStation(station) {
        if (!station)
            return
        appController.selectStation(station.id, station.name, station.water)
        pageStack.push(Qt.resolvedUrl("DashboardPage.qml"))
    }

    function locateStation(station) {
        if (!station)
            return
        var s = stationById[station.id]
        if (!s || !isFinite(s.latitude) || !isFinite(s.longitude))
            return
        mapView.centerOn(s.latitude, s.longitude)
        previewStationId = station.id
        previewDistanceKm = -1
    }

    function findNearest() {
        var center = mapView.centerLatLon()
        var result = appController.findNearestMapStation(center.lat, center.lon)
        if (result.found) {
            var s = stationById[result.id]
            if (s && isFinite(s.latitude) && isFinite(s.longitude))
                mapView.centerOn(s.latitude, s.longitude)
            previewStationId = result.id
            previewDistanceKm = result.distanceKm
        } else {
            page.showMessage(qsTr("No station with coordinates available for nearest lookup"))
        }
    }

    property string transientMessage: ""

    function showMessage(text) {
        transientMessage = text
        messageTimer.restart()
    }

    Timer {
        id: messageTimer
        interval: 4000
        onTriggered: page.transientMessage = ""
    }

    function formatDelta(v) {
        if (!isFinite(v))
            return "–"
        var sign = v > 0 ? "+" : ""
        return sign + v.toFixed(1) + " cm"
    }

    function formatLevel(station) {
        if (!station || !station.hasLatest || !isFinite(station.latestValue))
            return "–"
        var text = Math.round(station.latestValue) + " " + station.unit
        if (station.datum === "normalnull")
            text += " " + qsTr("above NN")
        return text
    }

    function trendLabel(status) {
        if (status === "rising") return qsTr("Rising")
        if (status === "falling") return qsTr("Falling")
        if (status === "stable") return qsTr("Stable")
        return qsTr("Unknown")
    }

    function levelLabel(status) {
        if (status === "near_low") return qsTr("Near low")
        if (status === "near_high") return qsTr("Near high")
        if (status === "normal") return qsTr("Normal")
        return qsTr("Unknown")
    }

    function trendColor(status) {
        if (status === "rising") return "#d55e00"
        if (status === "falling") return "#0072b2"
        if (status === "stable") return "#009e73"
        return Theme.secondaryColor
    }

    function markerSymbol(status) {
        if (status === "rising") return "▲"
        if (status === "falling") return "▼"
        if (status === "stable") return "●"
        return "◇"
    }

    SilicaFlickable {
        id: chromeFlickable
        anchors {
            top: parent.top
            left: parent.left
            right: parent.right
        }
        height: chromeColumn.height
        contentHeight: chromeColumn.height
        interactive: true
        flickableDirection: Flickable.VerticalFlick

        PullDownMenu {
            busy: appController.mapLoading
            MenuItem {
                text: qsTr("Search stations")
                onClicked: pageStack.push(Qt.resolvedUrl("StationPickerPage.qml"),
                                          { openDashboardOnSelect: true })
            }
            MenuItem {
                text: qsTr("Nearest station")
                onClicked: findNearest()
            }
            MenuItem {
                text: qsTr("Refresh map")
                onClicked: appController.reloadMapOverview()
            }
            MenuItem {
                text: qsTr("Settings")
                onClicked: pageStack.push(Qt.resolvedUrl("SettingsPage.qml"))
            }
            MenuItem {
                text: qsTr("Logs")
                onClicked: pageStack.push(Qt.resolvedUrl("LogsPage.qml"))
            }
            MenuItem {
                text: qsTr("About")
                onClicked: pageStack.push(Qt.resolvedUrl("AboutPage.qml"))
            }
        }

        Column {
            id: chromeColumn
            width: parent.width
            spacing: Theme.paddingSmall

            PageHeader {
                title: qsTr("Wasserspiegel")
            }

            SilicaListView {
                id: quickAccessStrip
                visible: count > 0
                width: parent.width
                height: visible ? Theme.itemSizeSmall : 0
                orientation: ListView.Horizontal
                model: appController.quickAccessStations
                clip: true

                delegate: BackgroundItem {
                    id: quickDelegate
                    width: Math.max(Theme.itemSizeLarge * 2,
                                    quickNameLabel.implicitWidth
                                    + (page.hasCoordinates(modelData.id)
                                       ? Theme.itemSizeSmall : 0)
                                    + 2 * Theme.horizontalPageMargin)
                    height: Theme.itemSizeSmall

                    Label {
                        id: quickNameLabel
                        anchors {
                            left: parent.left
                            leftMargin: Theme.horizontalPageMargin
                            verticalCenter: parent.verticalCenter
                        }
                        font.pixelSize: Theme.fontSizeExtraSmall
                        color: quickDelegate.highlighted ? Theme.highlightColor : Theme.primaryColor
                        text: modelData.name + " / " + modelData.water
                    }

                    IconButton {
                        anchors.right: parent.right
                        width: Theme.itemSizeSmall
                        height: Theme.itemSizeSmall
                        visible: page.hasCoordinates(modelData.id)
                        icon.source: "image://theme/icon-m-location"
                        onClicked: page.locateStation(modelData)
                    }

                    onClicked: page.commitStation(modelData)
                }
            }

            BackgroundItem {
                visible: appController.needsConfig
                width: parent.width
                height: Theme.itemSizeSmall
                onClicked: pageStack.push(Qt.resolvedUrl("SettingsPage.qml"))
                Label {
                    anchors {
                        fill: parent
                        leftMargin: Theme.horizontalPageMargin
                        rightMargin: Theme.horizontalPageMargin
                    }
                    verticalAlignment: Text.AlignVCenter
                    wrapMode: Text.Wrap
                    font.pixelSize: Theme.fontSizeSmall
                    color: Theme.highlightColor
                    text: qsTr("API URL is invalid - tap to set up")
                }
            }

            BackgroundItem {
                visible: appController.mapError !== "" && !appController.needsConfig
                width: parent.width
                height: visible ? Theme.itemSizeSmall : 0
                onClicked: appController.reloadMapOverview()
                Label {
                    anchors {
                        fill: parent
                        leftMargin: Theme.horizontalPageMargin
                        rightMargin: Theme.horizontalPageMargin
                    }
                    verticalAlignment: Text.AlignVCenter
                    wrapMode: Text.Wrap
                    font.pixelSize: Theme.fontSizeSmall
                    color: Theme.errorColor
                    text: {
                        if (appController.mapErrorKind === "config" && appController.mapUsingCatalogFallback)
                            return qsTr("Map overview unavailable - needs API v0.2.0 or newer. Tap to retry.")
                        return appController.mapError + " - " + qsTr("tap to retry")
                    }
                }
            }

            BackgroundItem {
                visible: page.transientMessage !== ""
                width: parent.width
                height: visible ? Theme.itemSizeSmall : 0
                Label {
                    anchors {
                        fill: parent
                        leftMargin: Theme.horizontalPageMargin
                        rightMargin: Theme.horizontalPageMargin
                    }
                    verticalAlignment: Text.AlignVCenter
                    wrapMode: Text.Wrap
                    font.pixelSize: Theme.fontSizeSmall
                    color: Theme.highlightColor
                    text: page.transientMessage
                }
            }

            Label {
                visible: page.legendVisible
                width: parent.width - 2 * Theme.horizontalPageMargin
                x: Theme.horizontalPageMargin
                font.pixelSize: Theme.fontSizeExtraSmall
                color: Theme.secondaryColor
                text: qsTr("Tap a station or search to see details")
            }

            Label {
                visible: page.legendVisible
                width: parent.width - 2 * Theme.horizontalPageMargin
                x: Theme.horizontalPageMargin
                font.pixelSize: Theme.fontSizeExtraSmall
                color: page.showCachedNotice ? Theme.secondaryHighlightColor : Theme.secondaryColor
                wrapMode: Text.Wrap
                text: {
                    if (appController.mapUsingCatalogFallback && appController.mapFetchedAtMs <= 0)
                        return qsTr("Fallback stations - map overview unavailable")
                    if (page.freshnessTimeText === "")
                        return ""
                    return page.showCachedNotice
                        ? qsTr("Cached - data from %1").arg(page.freshnessTimeText)
                        : qsTr("Data from %1").arg(page.freshnessTimeText)
                }
            }

            Flow {
                visible: page.legendVisible
                width: parent.width - 2 * Theme.horizontalPageMargin
                x: Theme.horizontalPageMargin
                spacing: Theme.paddingMedium

                Repeater {
                    model: [
                        { key: "rising", label: qsTr("Rising") },
                        { key: "falling", label: qsTr("Falling") },
                        { key: "stable", label: qsTr("Stable") },
                        { key: "unknown", label: qsTr("No data / unknown") }
                    ]
                    delegate: Row {
                        spacing: Theme.paddingSmall
                        Label {
                            font.pixelSize: Theme.fontSizeSmall
                            color: page.trendColor(modelData.key)
                            text: page.markerSymbol(modelData.key)
                        }
                        Label {
                            font.pixelSize: Theme.fontSizeExtraSmall
                            color: Theme.secondaryColor
                            text: modelData.label
                        }
                    }
                }
                Label {
                    font.pixelSize: Theme.fontSizeExtraSmall
                    color: Theme.secondaryColor
                    text: qsTr("±5 cm/24 h = stable")
                }
            }
        }
    }

    MapView {
        id: mapView
        anchors {
            top: chromeFlickable.bottom
            left: parent.left
            right: parent.right
            bottom: parent.bottom
        }
        stations: page.stationList
        selectedStationId: page.previewStationId
        onStationTapped: {
            page.previewStationId = stationId
            page.previewDistanceKm = -1
        }
        onBundledStationsLoaded: appController.setBundledMapStations(stations)
    }

    BusyIndicator {
        anchors.centerIn: mapView
        running: appController.mapLoading && page.stationList.length === 0
        size: BusyIndicatorSize.Large
        visible: running
    }

    Label {
        anchors.centerIn: mapView
        visible: !appController.mapLoading && page.stationList.length === 0
        width: mapView.width - 2 * Theme.horizontalPageMargin
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        font.pixelSize: Theme.fontSizeSmall
        color: Theme.secondaryColor
        text: qsTr("No map stations available")
    }

    PanelBackground {
        id: stationCard
        visible: page.previewStation !== null
        anchors {
            left: parent.left
            right: parent.right
            bottom: parent.bottom
            leftMargin: Theme.horizontalPageMargin
            rightMargin: Theme.horizontalPageMargin
            bottomMargin: Theme.paddingMedium
        }
        height: visible ? cardColumn.height + 2 * Theme.paddingMedium : 0

        Column {
            id: cardColumn
            x: Theme.paddingMedium
            y: Theme.paddingMedium
            width: parent.width - 2 * Theme.paddingMedium
            spacing: Theme.paddingSmall

            Row {
                width: parent.width
                spacing: Theme.paddingSmall
                Label {
                    id: cardTitle
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - cardCloseButton.width - parent.spacing
                    font.pixelSize: Theme.fontSizeMedium
                    font.bold: true
                    color: Theme.highlightColor
                    truncationMode: TruncationMode.Fade
                    text: page.previewStation
                          ? page.previewStation.name + " / " + page.previewStation.water
                          : ""
                }
                IconButton {
                    id: cardCloseButton
                    width: Theme.itemSizeSmall
                    height: Theme.itemSizeSmall
                    icon.source: "image://theme/icon-m-close"
                    onClicked: {
                        page.previewStationId = ""
                        page.previewDistanceKm = -1
                    }
                }
            }

            Row {
                width: parent.width
                spacing: Theme.paddingMedium
                Label {
                    font.pixelSize: Theme.fontSizeLarge
                    font.bold: true
                    color: Theme.primaryColor
                    text: page.previewStation ? page.formatLevel(page.previewStation) : "–"
                }
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    font.pixelSize: Theme.fontSizeSmall
                    color: Theme.secondaryColor
                    text: page.previewStation
                          ? page.formatDelta(page.previewStation.change1Day) + " (24 h)"
                          : "–"
                }
            }

            Label {
                width: parent.width
                wrapMode: Text.Wrap
                font.pixelSize: Theme.fontSizeExtraSmall
                color: Theme.secondaryColor
                text: page.previewStation
                      ? qsTr("Trend: %1 · Reference level: %2 · 90-day range: %3")
                          .arg(page.trendLabel(page.previewStation.trendStatus))
                          .arg(page.levelLabel(page.previewStation.levelStatus))
                          .arg(page.levelLabel(page.previewStation.rangeStatus))
                      : ""
            }

            Label {
                width: parent.width
                wrapMode: Text.Wrap
                font.pixelSize: Theme.fontSizeExtraSmall
                color: Theme.secondaryColor
                text: page.previewStation ? page.cardDetailText(page.previewStation) : ""
            }

            Button {
                anchors.horizontalCenter: parent.horizontalCenter
                height: Theme.itemSizeSmall
                text: qsTr("Open details")
                enabled: page.previewStation !== null
                onClicked: page.openDetails()
            }
        }
    }

    IconButton {
        id: legendButton
        z: 20
        width: Theme.itemSizeSmall
        height: Theme.itemSizeSmall
        anchors {
            right: parent.right
            rightMargin: Theme.horizontalPageMargin
            bottom: parent.bottom
            bottomMargin: stationCard.visible
                ? stationCard.height + Theme.paddingMedium + Theme.paddingLarge
                : Theme.paddingLarge
        }
        icon.source: "image://theme/icon-m-about"
        onClicked: page.legendVisible = !page.legendVisible
    }

    function cardDetailText(station) {
        var parts = []
        if (station.measuredAtMs > 0) {
            parts.push(qsTr("Measured %1").arg(
                Format.formatDate(new Date(station.measuredAtMs), Formatter.Timepoint)))
        } else {
            parts.push(qsTr("No measurement"))
        }
        if (station.isStale)
            parts.push(qsTr("Stale data"))
        if (!station.isCollectable || !station.hasLatest)
            parts.push(qsTr("No current data"))
        if (page.previewDistanceKm >= 0)
            parts.push(qsTr("%1 km from map center").arg(page.previewDistanceKm.toFixed(1)))
        return parts.join(" · ")
    }
}
