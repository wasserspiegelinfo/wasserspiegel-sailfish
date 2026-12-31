import QtQuick 2.0
import Sailfish.Silica 1.0
import "../components"

Page {
    id: page

    property bool mapLandingPage: true
    property string previewStationId: ""
    property double previewDistanceKm: -1
    property string previewDistanceSource: ""
    property var previewFallbackStation: null
    property var stationList: []
    property var stationById: ({})
    property string freshnessTimeText: ""
    property bool showCachedNotice: false
    property bool legendVisible: false
    property string lastUserCenterKey: ""
    property bool nearbyListDismissed: false

    readonly property var previewStation: page.stationForId(page.previewStationId)
        || ((page.previewFallbackStation
             && page.previewFallbackStation.id === page.previewStationId)
            ? page.previewFallbackStation : null)
    readonly property bool mapLocationBusy: appController.mapLocationLocating
        || appController.mapLocationRefining
        || appController.mapLocationWaitingForMetadata
    readonly property bool userLocationOutOfBounds: appController.mapLocationHasFix
        && !(isFinite(appController.mapUserLatitude) && isFinite(appController.mapUserLongitude)
             && appController.mapUserLatitude >= mapView.bbox.min_lat
             && appController.mapUserLatitude <= mapView.bbox.max_lat
             && appController.mapUserLongitude >= mapView.bbox.min_lon
             && appController.mapUserLongitude <= mapView.bbox.max_lon)
    readonly property bool mapLocationShowStatus: mapLocationBusy
        || appController.mapLocationError !== ""
        || (appController.mapLocationUsingRecentHint && !mapLocationBusy)
        || userLocationOutOfBounds
    readonly property bool showMapGpsPanel: page.previewStation === null
        && !page.nearbyListDismissed
        && (page.mapLocationShowStatus || appController.mapNearbyStations.length > 0)
    readonly property double bottomOverlayHeight: bottomColumn.visible ? bottomColumn.height : 0
    readonly property double maxBottomOverlayHeight: {
        var reserved = Theme.itemSizeSmall + Theme.paddingMedium
                + Theme.paddingLarge + Theme.paddingSmall
        var byMapArea = page.height - chromeColumn.height - reserved
        return Math.max(0, Math.min(page.height * 0.6, byMapArea))
    }

    Component.onCompleted: {
        appController.onMapOpened()
        syncMapState()
        handleMapLocationUpdate()
    }

    onStatusChanged: {
        if (status === PageStatus.Active) {
            appController.onMapActivated()
            handleMapLocationUpdate()
        } else if (status !== PageStatus.Activating) {
            appController.cancelLocationLookup("map")
        }
    }

    Connections {
        target: appController
        onMapOverviewChanged: page.syncMapState()
        onMapErrorChanged: page.syncMapState()
        onMapLocationChanged: page.handleMapLocationUpdate()
    }

    Connections {
        target: Qt.application
        onStateChanged: {
            if (Qt.application.state === Qt.ApplicationActive) {
                appController.onMapActivated()
                page.handleMapLocationUpdate()
            } else {
                appController.cancelLocationLookup("map")
            }
        }
    }

    function syncMapState() {
        var list = appController.mapStations
        var lookup = {}
        for (var i = 0; i < list.length; ++i) {
            if (list[i] && list[i].id)
                lookup[String(list[i].id).toLowerCase()] = list[i]
        }
        stationList = list
        stationById = lookup
        if (previewStationId !== "" && !lookup[String(previewStationId).toLowerCase()]
                && !(previewFallbackStation && previewFallbackStation.id === previewStationId)) {
            closePreview()
        }
        updateDerivedState()
    }

    function dismissMapLocationPanel() {
        if (page.mapLocationBusy)
            appController.cancelLocationLookup("map")
        nearbyListDismissed = true
    }

    function closePreview() {
        previewStationId = ""
        previewDistanceKm = -1
        previewDistanceSource = ""
        previewFallbackStation = null
    }

    function handleMapLocationUpdate() {
        if (page.mapLocationBusy)
            nearbyListDismissed = false
        var hasFix = appController.mapLocationHasFix
        var lat = appController.mapUserLatitude
        var lon = appController.mapUserLongitude
        if (!hasFix || !isFinite(lat) || !isFinite(lon)) {
            lastUserCenterKey = ""
            if (page.previewDistanceSource === "gps")
                closePreview()
            return
        }
        if (mapView.isInBounds(lat, lon)) {
            var key = lat.toFixed(6) + "," + lon.toFixed(6)
            if (key !== lastUserCenterKey) {
                mapView.centerOnUserLocation(lat, lon)
                lastUserCenterKey = key
            }
        } else {
            lastUserCenterKey = ""
        }
    }

    function requestMapLocation() {
        closePreview()
        lastUserCenterKey = ""
        nearbyListDismissed = false
        appController.requestNearestStations("map")
    }

    function cancelMapLocation() {
        appController.cancelLocationLookup("map")
    }

    function mapLocationStatusText() {
        if (appController.mapLocationWaitingForMetadata)
            return qsTr("Finding nearby stations…")
        if (appController.mapLocationRefining)
            return qsTr("Refining location…")
        if (appController.mapLocationLocating)
            return qsTr("Locating…")
        return ""
    }

    function formatAccuracy(m) {
        if (!isFinite(m) || m < 0)
            return ""
        return qsTr("Accuracy ±%1 m").arg(Math.round(m))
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

    function stationForId(id) {
        if (!id)
            return null
        return page.stationById[String(id).toLowerCase()] || null
    }

    function hasCoordinates(id) {
        var s = stationForId(id)
        return !!(s && isFinite(s.latitude) && isFinite(s.longitude))
    }

    function openDetails() {
        if (!previewStation)
            return
        appController.selectStation(previewStation.id, previewStation.name, previewStation.water)
        pageStack.push(Qt.resolvedUrl("DashboardPage.qml"))
    }

    function openRiverView() {
        if (!previewStation || (previewStation.water || "").trim() === "")
            return
        pageStack.push(Qt.resolvedUrl("RiverPage.qml"), {
            requestedWater: previewStation.water,
            returnToDashboard: false
        })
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
        var s = stationForId(station.id)
        if (!s || !isFinite(s.latitude) || !isFinite(s.longitude))
            return
        mapView.centerOn(s.latitude, s.longitude)
        previewFallbackStation = null
        previewStationId = station.id
        previewDistanceKm = -1
        previewDistanceSource = ""
    }

    function findNearest() {
        var center = mapView.centerLatLon()
        var result = appController.findNearestMapStation(center.lat, center.lon)
        if (result.found) {
            var s = stationForId(result.id)
            if (s && isFinite(s.latitude) && isFinite(s.longitude))
                mapView.centerOn(s.latitude, s.longitude)
            previewFallbackStation = null
            previewStationId = result.id
            previewDistanceKm = result.distanceKm
            previewDistanceSource = "map"
        } else {
            page.showMessage(qsTr("No station with coordinates available for nearest lookup"))
        }
    }

    function previewNearbyStation(station) {
        if (!station || !isFinite(station.latitude) || !isFinite(station.longitude))
            return
        previewFallbackStation = station
        previewStationId = station.id
        previewDistanceKm = station.distanceKm
        previewDistanceSource = "gps"
        mapView.centerOn(station.latitude, station.longitude)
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
        height: (chromeMenu.active && !chromeFlickable.dragging) ? parent.height : chromeColumn.height
        z: chromeMenu.active ? 30 : 0
        contentHeight: chromeColumn.height
        interactive: true
        flickableDirection: Flickable.VerticalFlick

        PullDownMenu {
            id: chromeMenu
            busy: appController.mapLoading
            MenuItem {
                text: qsTr("Search stations")
                onClicked: pageStack.push(Qt.resolvedUrl("StationPickerPage.qml"),
                                          { openDashboardOnSelect: true })
            }
            MenuItem {
                text: qsTr("Search water")
                onClicked: pageStack.push(Qt.resolvedUrl("WaterSearchPage.qml"))
            }
            MenuItem {
                text: qsTr("Favorites")
                onClicked: pageStack.push(Qt.resolvedUrl("FavoritesPage.qml"),
                                          { mapPage: page })
            }
            MenuItem {
                text: qsTr("Nearest to map center")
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
                    readonly property bool isFavoriteItem: modelData.isFavorite === true
                    readonly property bool isAvailable: modelData.available !== false
                    readonly property bool showLocate: isAvailable
                        && page.hasCoordinates(modelData.id)
                    readonly property bool showRemove: isFavoriteItem && !isAvailable
                    width: Math.max(Theme.itemSizeLarge * 2,
                                    quickNameLabel.implicitWidth
                                    + (showLocate ? Theme.itemSizeSmall : 0)
                                    + (showRemove ? Theme.itemSizeSmall : 0)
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
                        color: (quickDelegate.highlighted && quickDelegate.isAvailable)
                               ? Theme.highlightColor
                               : (quickDelegate.isAvailable
                                  ? Theme.primaryColor : Theme.secondaryColor)
                        text: modelData.name + " / " + modelData.water
                              + (quickDelegate.isAvailable ? "" : " · " + qsTr("Unavailable"))
                    }

                    IconButton {
                        anchors.right: parent.right
                        width: Theme.itemSizeSmall
                        height: Theme.itemSizeSmall
                        visible: quickDelegate.showLocate
                        icon.source: "image://theme/icon-m-location"
                        onClicked: page.locateStation(modelData)
                    }

                    FavoriteButton {
                        anchors.right: parent.right
                        width: Theme.itemSizeSmall
                        height: Theme.itemSizeSmall
                        visible: quickDelegate.showRemove
                        favorite: true
                        onClicked: appController.removeFavorite(modelData.id)
                    }

                    onClicked: {
                        if (quickDelegate.isAvailable)
                            page.commitStation(modelData)
                    }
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
                visible: appController.stationMissing
                width: parent.width
                height: visible ? Theme.itemSizeSmall : 0
                onClicked: pageStack.push(Qt.resolvedUrl("StationPickerPage.qml"))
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
                    text: qsTr("Station not available - tap to choose a station")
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
            top: parent.top
            topMargin: chromeColumn.height
            left: parent.left
            right: parent.right
            bottom: parent.bottom
        }
        stations: page.stationList
        selectedStationId: page.previewStationId
        fallbackSelectedStation: (page.previewStation
            && !page.stationForId(page.previewStationId)) ? page.previewStation : null
        userLatitude: appController.mapUserLatitude
        userLongitude: appController.mapUserLongitude
        userAccuracyM: appController.mapUserAccuracyM
        userLocationVisible: appController.mapUserLocationVisible
        onStationTapped: {
            page.previewFallbackStation = null
            page.previewStationId = stationId
            page.previewDistanceKm = -1
            page.previewDistanceSource = ""
        }
        onBundledStationsLoading: appController.setBundledStationsLoading()
        onBundledStationsLoaded: appController.setBundledMapStations(stations)
        onBundledStationsUnavailable: appController.setBundledStationsUnavailable()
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

    Column {
        id: bottomColumn
        z: 10
        visible: page.showMapGpsPanel || page.previewStation !== null
        height: implicitHeight
        anchors {
            left: parent.left
            right: parent.right
            bottom: parent.bottom
            leftMargin: Theme.horizontalPageMargin
            rightMargin: Theme.horizontalPageMargin
            bottomMargin: Theme.paddingMedium
        }
        spacing: Theme.paddingSmall

        PanelBackground {
            id: mapGpsPanel
            visible: page.showMapGpsPanel
            width: parent.width
            readonly property double maxHeight: page.maxBottomOverlayHeight
            readonly property double contentMaxHeight: Math.max(0,
                maxHeight - 2 * Theme.paddingMedium - mapGpsHeaderRow.height
                - (mapCancelRow.visible ? mapCancelRow.height + mapGpsColumn.spacing : 0)
                - mapGpsColumn.spacing)
            height: visible ? Math.min(maxHeight,
                2 * Theme.paddingMedium + mapGpsColumn.implicitHeight) : 0

            Rectangle {
                anchors.fill: parent
                color: Theme.rgba("#0b1c30", 0.94)
            }

            MouseArea {
                anchors.fill: parent
            }

            Column {
                id: mapGpsColumn
                x: Theme.paddingMedium
                y: Theme.paddingMedium
                width: parent.width - 2 * Theme.paddingMedium
                spacing: Theme.paddingSmall

                Row {
                    id: mapGpsHeaderRow
                    width: parent.width
                    spacing: Theme.paddingSmall

                    Label {
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - mapRefreshButton.width
                               - mapCloseButton.width - 2 * parent.spacing
                        font.pixelSize: Theme.fontSizeSmall
                        font.bold: true
                        color: Theme.highlightColor
                        truncationMode: TruncationMode.Elide
                        text: qsTr("Nearby stations")
                    }

                    IconButton {
                        id: mapRefreshButton
                        width: Theme.itemSizeSmall
                        height: Theme.itemSizeSmall
                        icon.source: "image://theme/icon-m-refresh"
                        highlighted: page.mapLocationBusy
                        onClicked: page.requestMapLocation()
                    }

                    IconButton {
                        id: mapCloseButton
                        width: Theme.itemSizeSmall
                        height: Theme.itemSizeSmall
                        icon.source: "image://theme/icon-m-close"
                        onClicked: page.dismissMapLocationPanel()
                    }
                }

                Row {
                    id: mapCancelRow
                    anchors.horizontalCenter: parent.horizontalCenter
                    visible: page.mapLocationBusy

                    Button {
                        height: Theme.itemSizeSmall
                        text: qsTr("Cancel")
                        onClicked: page.cancelMapLocation()
                    }
                }

                Flickable {
                    id: mapGpsScroll
                    width: parent.width
                    height: Math.min(mapGpsContent.implicitHeight,
                                     mapGpsPanel.contentMaxHeight)
                    contentWidth: width
                    contentHeight: mapGpsContent.implicitHeight
                    interactive: contentHeight > height
                    clip: true
                    flickableDirection: Flickable.VerticalFlick
                    boundsBehavior: Flickable.StopAtBounds

                    Column {
                        id: mapGpsContent
                        width: parent.width
                        spacing: Theme.paddingSmall

                        Row {
                            visible: page.mapLocationStatusText() !== ""
                            width: parent.width
                            spacing: Theme.paddingSmall

                            BusyIndicator {
                                id: mapStatusBusy
                                size: BusyIndicatorSize.ExtraSmall
                                running: page.mapLocationBusy
                                anchors.verticalCenter: parent.verticalCenter
                            }

                            Label {
                                width: parent.width - parent.spacing - mapStatusBusy.width
                                wrapMode: Text.Wrap
                                font.pixelSize: Theme.fontSizeSmall
                                color: Theme.highlightColor
                                text: page.mapLocationStatusText()
                            }
                        }

                        Label {
                            visible: appController.mapLocationError !== ""
                            width: parent.width
                            wrapMode: Text.Wrap
                            font.pixelSize: Theme.fontSizeSmall
                            color: Theme.errorColor
                            text: appController.mapLocationError
                        }

                        Label {
                            visible: appController.mapLocationUsingRecentHint
                                     && appController.mapLocationError === ""
                            width: parent.width
                            wrapMode: Text.Wrap
                            font.pixelSize: Theme.fontSizeExtraSmall
                            color: Theme.secondaryColor
                            text: appController.mapLocationRefining
                                  ? qsTr("Using recent location")
                                  : qsTr("Using recent location; fresh fix unavailable")
                        }

                        Label {
                            visible: appController.mapLocationHasFix
                                     && appController.mapUserAccuracyM >= 0
                            width: parent.width
                            wrapMode: Text.Wrap
                            font.pixelSize: Theme.fontSizeExtraSmall
                            color: Theme.secondaryColor
                            text: page.formatAccuracy(appController.mapUserAccuracyM)
                        }

                        Label {
                            visible: page.userLocationOutOfBounds
                            width: parent.width
                            wrapMode: Text.Wrap
                            font.pixelSize: Theme.fontSizeExtraSmall
                            color: Theme.secondaryColor
                            text: qsTr("Your location is outside the map area; nearby stations are still listed.")
                        }

                        Repeater {
                            model: appController.mapNearbyStations
                            delegate: BackgroundItem {
                                id: nearbyRow
                                width: mapGpsContent.width
                                height: Theme.itemSizeMedium

                                Column {
                                    anchors {
                                        left: parent.left
                                        right: parent.right
                                        verticalCenter: parent.verticalCenter
                                    }
                                    spacing: Theme.paddingSmall / 2

                                    Label {
                                        width: parent.width
                                        font.pixelSize: Theme.fontSizeSmall
                                        color: nearbyRow.highlighted
                                               ? Theme.highlightColor : Theme.primaryColor
                                        truncationMode: TruncationMode.Fade
                                        text: modelData.name + " / " + modelData.water
                                    }

                                    Label {
                                        width: parent.width
                                        font.pixelSize: Theme.fontSizeExtraSmall
                                        color: Theme.secondaryColor
                                        text: qsTr("%1 km from your location")
                                              .arg(Number(modelData.distanceKm).toFixed(1))
                                    }
                                }

                                onClicked: page.previewNearbyStation(modelData)
                            }
                        }
                    }
                }
            }
        }

        PanelBackground {
            id: stationCard
            visible: page.previewStation !== null
            width: parent.width
            height: visible ? cardColumn.height + 2 * Theme.paddingMedium : 0

            Rectangle {
                anchors.fill: parent
                color: Theme.rgba("#0b1c30", 0.94)
            }

            MouseArea {
                anchors.fill: parent
            }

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
                        width: parent.width - cardFavoriteButton.width
                               - cardCloseButton.width - 2 * parent.spacing
                        font.pixelSize: Theme.fontSizeMedium
                        font.bold: true
                        color: Theme.highlightColor
                        truncationMode: TruncationMode.Fade
                        text: page.previewStation ? page.previewStation.name : ""
                    }
                    FavoriteButton {
                        id: cardFavoriteButton
                        width: Theme.itemSizeSmall
                        height: Theme.itemSizeSmall
                        visible: page.previewStation !== null
                        favorite: page.previewStation !== null
                                  && appController.favoriteIds.indexOf(
                                         (page.previewStation.id || "").toLowerCase()) !== -1
                        onClicked: {
                            if (page.previewStation) {
                                appController.toggleFavorite(
                                    page.previewStation.id,
                                    page.previewStation.name,
                                    page.previewStation.water)
                            }
                        }
                    }
                    IconButton {
                        id: cardCloseButton
                        width: Theme.itemSizeSmall
                        height: Theme.itemSizeSmall
                        icon.source: "image://theme/icon-m-close"
                        onClicked: page.closePreview()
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

                Row {
                    anchors.horizontalCenter: parent.horizontalCenter
                    spacing: Theme.paddingMedium

                    Button {
                        height: Theme.itemSizeSmall
                        width: Math.min(implicitWidth,
                                        (cardColumn.width - parent.spacing) * 0.55)
                        text: page.previewStation ? page.previewStation.water : ""
                        Accessible.name: qsTr("River view") + ": "
                                         + (page.previewStation ? page.previewStation.water : "")
                        enabled: page.previewStation !== null
                                 && (page.previewStation.water || "").trim() !== ""
                        onClicked: page.openRiverView()
                    }

                    Button {
                        height: Theme.itemSizeSmall
                        text: qsTr("Open details")
                        enabled: page.previewStation !== null
                        onClicked: page.openDetails()
                    }
                }
            }
        }
    }

    IconButton {
        id: gpsButton
        z: 20
        width: Theme.itemSizeSmall
        height: Theme.itemSizeSmall
        anchors {
            left: parent.left
            leftMargin: Theme.horizontalPageMargin
            bottom: parent.bottom
            bottomMargin: page.bottomOverlayHeight > 0
                ? page.bottomOverlayHeight + Theme.paddingMedium + Theme.paddingLarge
                : Theme.paddingLarge
        }
        icon.source: "image://theme/icon-m-gps"
        highlighted: page.mapLocationBusy
        onClicked: page.requestMapLocation()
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
            bottomMargin: page.bottomOverlayHeight > 0
                ? page.bottomOverlayHeight + Theme.paddingMedium + Theme.paddingLarge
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
        if (page.previewDistanceKm >= 0) {
            if (page.previewDistanceSource === "gps")
                parts.push(qsTr("%1 km from your location").arg(page.previewDistanceKm.toFixed(1)))
            else
                parts.push(qsTr("%1 km from map center").arg(page.previewDistanceKm.toFixed(1)))
        }
        if (page.previewDistanceSource === "gps")
            parts.push(page.formatAccuracy(appController.mapUserAccuracyM))
        return parts.filter(function(part) { return part !== "" }).join(" · ")
    }
}
