import QtQuick 2.0
import Sailfish.Silica 1.0

Page {
    id: page

    // Set by MapPage/DashboardPage when pushing this page. The page owns its
    // requested water so nested River pages restore their own river on Back.
    property string requestedWater: ""
    property bool returnToDashboard: false
    readonly property string requestedKey: requestedWater.trim()
    readonly property bool dataMatchesRequest: requestedKey !== ""
        && (appController.riverRequestedWater || "").trim() === requestedKey
    property var stationList: dataMatchesRequest ? appController.riverStations : []

    readonly property real railX: Theme.horizontalPageMargin + Theme.itemSizeSmall * 1.8
    readonly property real nodeRadius: Theme.itemSizeSmall * 0.23
    readonly property bool hasRows: stationList.length > 0
    readonly property var tally: computeTally(stationList)
    readonly property bool showInitialLoading: requestedKey !== ""
        && (!dataMatchesRequest
            || (appController.riverLoading && !appController.riverHasData))
    readonly property bool showEmpty: dataMatchesRequest
        && !appController.riverLoading
        && appController.riverHasData && stationList.length === 0
    readonly property bool showError: dataMatchesRequest
        && !appController.riverLoading
        && !appController.riverHasData
        && (appController.riverError !== "" || appController.riverErrorKind !== "")
    readonly property bool showNotice: dataMatchesRequest
        && appController.riverHasData
        && (appController.riverFreshnessState === "failed"
            || appController.riverFreshnessState === "stale"
            || appController.riverError !== "")
    readonly property bool isCurrentPage: status === PageStatus.Active
        && pageStack.currentPage === page

    function isCurrent() {
        return page.status === PageStatus.Active && pageStack.currentPage === page
    }

    function restoreIfActive() {
        if (isCurrent() && requestedWater !== "")
            appController.openRiverView(requestedWater)
    }

    Component.onCompleted: restoreIfActive()

    onStatusChanged: {
        if (page.status === PageStatus.Active)
            restoreIfActive()
    }

    Connections {
        target: Qt.application
        onStateChanged: {
            if (Qt.application.state === Qt.ApplicationActive)
                page.restoreIfActive()
        }
    }

    function normalizeTrend(status) {
        var s = (status || "").toLowerCase()
        if (s === "rising" || s === "stable" || s === "falling")
            return s
        return "unknown"
    }

    function computeTally(list) {
        var out = { rising: 0, stable: 0, falling: 0, unknown: 0 }
        if (!list)
            return out
        for (var i = 0; i < list.length; ++i) {
            var s = list[i]
            var key = normalizeTrend(s ? s.trendStatus : "")
            out[key] += 1
        }
        return out
    }

    function trendSymbol(status) {
        var s = normalizeTrend(status)
        if (s === "rising") return "▲"
        if (s === "falling") return "▼"
        if (s === "stable") return "●"
        return "◇"
    }

    function trendLabel(status) {
        var s = normalizeTrend(status)
        if (s === "rising") return qsTr("Rising")
        if (s === "falling") return qsTr("Falling")
        if (s === "stable") return qsTr("Stable")
        return qsTr("Unknown")
    }

    function statusLabel(status) {
        var s = (status || "").toLowerCase()
        if (s === "near_low") return qsTr("Near low")
        if (s === "near_high") return qsTr("Near high")
        if (s === "normal") return qsTr("Normal")
        return qsTr("Unknown")
    }

    function trendColor(status) {
        var s = normalizeTrend(status)
        if (s === "rising") return "#d55e00"
        if (s === "falling") return "#0072b2"
        if (s === "stable") return "#009e73"
        return Theme.secondaryColor
    }

    function changeMagnitudeColor(station) {
        if (!station || !isFinite(station.change1Day))
            return Theme.secondaryColor
        var magnitude = Math.abs(Number(station.change1Day))
        if (magnitude < 2)
            return "#56b4e9"
        if (magnitude < 5)
            return "#e69f00"
        return "#d55e00"
    }

    function formatKm(station) {
        if (!station || !isFinite(station.km))
            return qsTr("km –")
        var km = Number(station.km)
        var text = Math.abs(km - Math.round(km)) < 0.05
            ? String(Math.round(km))
            : km.toFixed(1)
        return qsTr("km %1").arg(text)
    }

    function formatLevel(station) {
        if (!station || !station.hasLatest || !isFinite(station.latestValue))
            return "–"
        var text = Math.round(station.latestValue) + " " + (station.unit || "cm")
        if (station.datum === "normalnull")
            text += " " + qsTr("above NN")
        return text
    }

    function formatTrend(station) {
        if (!station || !isFinite(station.change1Day))
            return "–"
        var v = Number(station.change1Day)
        var rounded = Math.abs(v) < 0.05 ? 0 : v
        var text = (rounded > 0 ? "+" : "") + rounded.toFixed(1)
        if (text === "-0.0") text = "0.0"
        return text + " " + (station.unit || "cm")
    }

    function statusText(station) {
        if (!station)
            return ""
        var text = trendLabel(station.trendStatus)
                + " · " + statusLabel(station.levelStatus)
                + " · " + statusLabel(station.rangeStatus)
        if (station.isStale)
            text += " · " + qsTr("Stale")
        return text
    }

    function statusLine(station) {
        if (!station)
            return ""
        return trendSymbol(station.trendStatus) + " " + statusText(station)
    }

    function formatTime(ms) {
        if (!ms || ms <= 0)
            return ""
        return Format.formatDate(new Date(ms), Formatter.Timepoint)
    }

    function contextText() {
        if (!page.dataMatchesRequest)
            return ""
        var parts = []
        if (appController.riverHasData)
            parts.push(qsTr("%1 active stations").arg(page.stationList.length))
        var updated = formatTime(appController.riverGeneratedAtMs)
        if (updated !== "")
            parts.push(qsTr("Updated %1").arg(updated))
        parts.push(qsTr("10 days"))
        return parts.join(" · ")
    }

    function noticeText() {
        if (!page.dataMatchesRequest)
            return ""
        var kind = appController.riverErrorKind
        if (kind === "config")
            return qsTr("River view is unavailable on this API server")
        if (appController.riverFreshnessState === "failed"
                || appController.riverError !== "") {
            if (appController.riverFromCache
                    && (kind === "network" || kind === "unknown"))
                return qsTr("Offline · showing cached river data")
            return qsTr("Refresh failed · showing last river data")
        }
        if (appController.riverFreshnessState === "stale")
            return qsTr("Cached data · older than one hour")
        return ""
    }

    function openStation(station) {
        if (!station || !station.id || !isCurrent() || !dataMatchesRequest)
            return
        appController.selectStation(station.id, station.name, station.water)
        if (returnToDashboard) {
            pageStack.pop()
        } else {
            pageStack.push(Qt.resolvedUrl("DashboardPage.qml"))
        }
    }

    function retry() {
        if (!isCurrent() || !dataMatchesRequest || appController.riverLoading)
            return
        appController.refreshRiverView()
    }

    SilicaFlickable {
        id: flickable
        anchors.fill: parent
        contentHeight: content.height + Theme.paddingLarge

        PullDownMenu {
            busy: appController.riverLoading
            MenuItem {
                text: qsTr("Refresh")
                onClicked: page.retry()
            }
        }

        Column {
            id: content
            width: parent.width
            spacing: Theme.paddingSmall

            Item {
                width: parent.width
                height: Math.max(header.height, refreshButton.height)

                PageHeader {
                    id: header
                    width: parent.width - (refreshButton.visible
                                           ? refreshButton.width : 0)
                    title: page.dataMatchesRequest && appController.riverWater !== ""
                           ? appController.riverWater : page.requestedWater
                }

                IconButton {
                    id: refreshButton
                    anchors {
                        right: parent.right
                        rightMargin: Theme.horizontalPageMargin
                        verticalCenter: parent.verticalCenter
                    }
                    width: Theme.itemSizeSmall
                    height: Theme.itemSizeSmall
                    icon.source: "image://theme/icon-m-refresh"
                    highlighted: appController.riverLoading
                    enabled: page.isCurrent() && page.dataMatchesRequest
                             && !appController.riverLoading && page.requestedKey !== ""
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Refresh river")
                    Accessible.description: qsTr("Force refresh the river overview")
                    Accessible.focusable: true
                    Accessible.onPressAction: {
                        if (enabled)
                            page.retry()
                    }
                    onClicked: page.retry()
                }
            }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                horizontalAlignment: Text.AlignRight
                wrapMode: Text.Wrap
                font.pixelSize: Theme.fontSizeExtraSmall
                color: Theme.secondaryColor
                text: page.contextText()
            }

            Item {
                visible: page.hasRows
                width: parent.width
                height: Theme.fontSizeSmall + Theme.paddingSmall

                Label {
                    anchors {
                        left: parent.left
                        leftMargin: Theme.horizontalPageMargin
                        verticalCenter: parent.verticalCenter
                    }
                    font.pixelSize: Theme.fontSizeExtraSmall
                    color: Theme.secondaryColor
                    text: qsTr("Origin → Mouth")
                }

                Row {
                    anchors {
                        right: parent.right
                        rightMargin: Theme.horizontalPageMargin
                        verticalCenter: parent.verticalCenter
                    }
                    spacing: Theme.paddingMedium

                    Repeater {
                        model: [
                            { key: "rising", symbol: "▲" },
                            { key: "stable", symbol: "●" },
                            { key: "falling", symbol: "▼" },
                            { key: "unknown", symbol: "◇" }
                        ]
                        delegate: Row {
                            spacing: Theme.paddingSmall * 0.5

                            Label {
                                font.pixelSize: Theme.fontSizeExtraSmall
                                color: page.trendColor(modelData.key)
                                text: modelData.symbol
                            }

                            Label {
                                font.pixelSize: Theme.fontSizeExtraSmall
                                color: Theme.primaryColor
                                text: page.tally[modelData.key]
                            }
                        }
                    }
                }
            }

            Label {
                id: noticeLabel
                visible: page.showNotice && page.noticeText() !== ""
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                font.pixelSize: Theme.fontSizeExtraSmall
                color: Theme.secondaryColor
                text: page.noticeText()
            }

            BusyIndicator {
                visible: appController.riverLoading && appController.riverHasData
                running: visible
                anchors.horizontalCenter: parent.horizontalCenter
                size: BusyIndicatorSize.Small
            }

            Item {
                visible: page.hasRows
                width: parent.width
                height: Theme.itemSizeSmall * 0.65

                Rectangle {
                    x: page.railX - width / 2
                    y: Theme.itemSizeSmall * 0.25
                    width: 2
                    height: parent.height - y
                    color: Theme.secondaryColor
                    opacity: 0.45
                }

                Rectangle {
                    x: page.railX - width / 2
                    y: 0
                    width: Theme.itemSizeSmall * 0.42
                    height: width
                    radius: width / 2
                    color: Theme.highlightBackgroundColor
                    border.width: 2
                    border.color: Theme.highlightColor
                }
            }

            Column {
                id: rowsColumn
                visible: page.hasRows
                width: parent.width
                spacing: 0

                Repeater {
                    model: page.stationList
                    delegate: BackgroundItem {
                        id: rowItem

                        width: rowsColumn.width
                        height: Math.max(Theme.itemSizeLarge,
                                         rowBody.height + Theme.paddingMedium * 1.6)

                        onClicked: page.openStation(modelData)

                        Accessible.role: Accessible.Button
                        Accessible.focusable: true
                        Accessible.name: modelData.name + ", " + page.formatLevel(modelData)
                                          + ", " + page.statusLine(modelData)
                        Accessible.description: page.formatKm(modelData)
                                                + ", " + page.formatTrend(modelData)
                        Accessible.onPressAction: page.openStation(modelData)

                        Rectangle {
                            x: page.railX - width / 2
                            y: 0
                            width: 2
                            height: rowItem.height
                            color: Theme.secondaryColor
                            opacity: 0.45
                        }

                        Rectangle {
                            x: page.railX - page.nodeRadius
                            y: Theme.paddingSmall + Theme.fontSizeSmall * 0.35
                            width: page.nodeRadius * 2
                            height: width
                            radius: width / 2
                            color: page.changeMagnitudeColor(modelData)
                        }

                        Label {
                            x: Theme.horizontalPageMargin
                            width: page.railX - x - page.nodeRadius
                                   - Theme.paddingMedium
                            y: Theme.paddingSmall
                            horizontalAlignment: Text.AlignRight
                            font.pixelSize: Theme.fontSizeExtraSmall
                            color: Theme.secondaryColor
                            text: page.formatKm(modelData)
                        }

                        Column {
                            id: rowBody
                            anchors {
                                left: parent.left
                                leftMargin: page.railX + page.nodeRadius
                                            + Theme.paddingMedium
                                right: readingColumn.left
                                rightMargin: Theme.paddingSmall
                            }
                            y: Theme.paddingSmall
                            spacing: Theme.paddingSmall * 0.25

                            Label {
                                width: parent.width
                                font.pixelSize: Theme.fontSizeSmall
                                font.bold: true
                                color: Theme.primaryColor
                                truncationMode: TruncationMode.Fade
                                text: modelData.name
                            }

                            Row {
                                width: parent.width
                                spacing: Theme.paddingSmall * 0.5

                                Label {
                                    id: rowStatusSymbol
                                    font.pixelSize: Theme.fontSizeExtraSmall
                                    color: page.trendColor(modelData.trendStatus)
                                    text: page.trendSymbol(modelData.trendStatus)
                                }

                                Label {
                                    width: parent.width - rowStatusSymbol.implicitWidth
                                           - parent.spacing
                                    wrapMode: Text.Wrap
                                    font.pixelSize: Theme.fontSizeExtraSmall
                                    color: Theme.secondaryColor
                                    text: page.statusText(modelData)
                                }
                            }

                            Label {
                                visible: modelData.measuredAtMs > 0
                                width: parent.width
                                font.pixelSize: Theme.fontSizeExtraSmall
                                color: Theme.secondaryColor
                                text: visible ? qsTr("Measured %1")
                                                    .arg(page.formatTime(modelData.measuredAtMs))
                                              : ""
                            }
                        }

                        Column {
                            id: readingColumn
                            anchors {
                                right: rowChevron.left
                                rightMargin: Theme.paddingSmall
                                top: parent.top
                            }
                            width: Theme.itemSizeLarge * 1.55
                            y: Theme.paddingSmall
                            spacing: Theme.paddingSmall * 0.25

                            Label {
                                width: parent.width
                                horizontalAlignment: Text.AlignRight
                                font.pixelSize: Theme.fontSizeSmall
                                font.bold: true
                                color: Theme.primaryColor
                                text: page.formatLevel(modelData)
                            }

                            Label {
                                width: parent.width
                                horizontalAlignment: Text.AlignRight
                                font.pixelSize: Theme.fontSizeExtraSmall
                                color: Theme.primaryColor
                                text: page.formatTrend(modelData)
                            }

                            Label {
                                width: parent.width
                                horizontalAlignment: Text.AlignRight
                                font.pixelSize: Theme.fontSizeExtraSmall
                                color: Theme.secondaryColor
                                text: qsTr("24 h")
                            }
                        }

                        Label {
                            id: rowChevron
                            anchors {
                                right: parent.right
                                rightMargin: Theme.horizontalPageMargin * 0.6
                                verticalCenter: parent.verticalCenter
                            }
                            font.pixelSize: Theme.fontSizeLarge
                            color: Theme.secondaryColor
                            text: "›"
                        }
                    }
                }
            }

            Item {
                visible: page.hasRows
                width: parent.width
                height: Theme.itemSizeSmall * 0.65

                Rectangle {
                    x: page.railX - width / 2
                    y: 0
                    width: 2
                    height: parent.height * 0.55
                    color: Theme.secondaryColor
                    opacity: 0.45
                }

                Label {
                    x: page.railX - implicitWidth / 2
                    y: parent.height * 0.45
                    font.pixelSize: Theme.fontSizeSmall
                    color: Theme.secondaryColor
                    text: "↓"
                }

                Label {
                    x: page.railX + Theme.paddingMedium
                    anchors.verticalCenter: parent.verticalCenter
                    font.pixelSize: Theme.fontSizeExtraSmall
                    color: Theme.secondaryColor
                    text: qsTr("Downstream")
                }
            }

            Item {
                visible: page.showInitialLoading
                width: parent.width
                height: Theme.itemSizeLarge * 2

                BusyIndicator {
                    id: loadingIndicator
                    anchors.centerIn: parent
                    running: page.showInitialLoading
                }

                Label {
                    anchors {
                        top: loadingIndicator.bottom
                        topMargin: Theme.paddingSmall
                        horizontalCenter: parent.horizontalCenter
                    }
                    font.pixelSize: Theme.fontSizeSmall
                    color: Theme.secondaryColor
                    text: qsTr("Loading river…")
                }
            }

            Item {
                visible: page.showEmpty
                width: parent.width
                height: Theme.itemSizeLarge * 2

                Label {
                    anchors {
                        left: parent.left
                        leftMargin: Theme.horizontalPageMargin
                        right: parent.right
                        rightMargin: Theme.horizontalPageMargin
                        verticalCenter: parent.verticalCenter
                    }
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.Wrap
                    font.pixelSize: Theme.fontSizeSmall
                    color: Theme.secondaryColor
                    text: qsTr("No active stations on this river")
                }
            }

            Column {
                visible: page.showError
                width: parent.width
                spacing: Theme.paddingMedium

                Label {
                    x: Theme.horizontalPageMargin
                    width: parent.width - 2 * Theme.horizontalPageMargin
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.Wrap
                    font.pixelSize: Theme.fontSizeSmall
                    color: appController.riverErrorKind === "not_found"
                           ? Theme.primaryColor : Theme.highlightColor
                    text: {
                        if (appController.riverErrorKind === "not_found")
                            return qsTr("River not found")
                        if (appController.riverErrorKind === "config")
                            return qsTr("River view is unavailable on this API server")
                        return qsTr("Could not load river")
                    }
                }

                Label {
                    x: Theme.horizontalPageMargin
                    width: parent.width - 2 * Theme.horizontalPageMargin
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.Wrap
                    font.pixelSize: Theme.fontSizeExtraSmall
                    color: Theme.secondaryColor
                    text: appController.riverError
                }

                Button {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: qsTr("Retry")
                    enabled: !appController.riverLoading
                    onClicked: page.retry()
                }
            }
        }
    }
}
