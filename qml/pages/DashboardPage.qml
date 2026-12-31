import QtQuick 2.0
import Sailfish.Silica 1.0
import "../components"

Page {
    id: page

    property bool legendExpanded: false

    readonly property bool hasData: appController.seriesPoints.length > 1
    readonly property string navStateMnwMhw: appController.navigationState
                                             && appController.navigationState.stateMnwMhw
                                             ? appController.navigationState.stateMnwMhw
                                             : "unknown"
    readonly property string navStateNswHsw: appController.navigationState
                                             && appController.navigationState.stateNswHsw
                                             ? appController.navigationState.stateNswHsw
                                             : "unknown"
    readonly property real mwValue: findCharacteristicValue("MW")
    readonly property var referenceRows: buildReferenceRows(appController.characteristicValues)
    readonly property var legendEntries: buildLegendEntries(appController.characteristicValues)

    function upper(value) {
        return (value || "").trim().toUpperCase()
    }

    function isDepthKey(key) {
        return key === "TUGLW" || key === "TURNW"
    }

    function isAverageKey(key) {
        return key === "MNW" || key === "MW" || key === "MHW"
    }

    function isMarkKey(key) {
        return key === "GLW" || key === "HSW" || key === "M_I" || key === "M_II"
            || isDepthKey(key)
    }

    function isExtremeKey(key) {
        return key === "NNW" || key === "NW" || key === "HW" || key === "HHW"
    }

    function knownLabel(shortname) {
        var key = upper(shortname)
        if (key === "MNW") return qsTr("Mean low water")
        if (key === "MW") return qsTr("Mean daily water level")
        if (key === "MHW") return qsTr("Mean high water")
        if (key === "NNW") return qsTr("Lowest low water")
        if (key === "NW") return qsTr("Lowest daily water level")
        if (key === "HW") return qsTr("Highest water level")
        if (key === "HHW") return qsTr("Highest flood level")
        if (key === "GLW") return qsTr("Equivalent water level")
        if (key === "TUGLW") return qsTr("Fairway depth below GlW")
        if (key === "TURNW") return qsTr("Fairway depth below reference low water")
        if (key === "M_I") return qsTr("Flood mark I")
        if (key === "M_II") return qsTr("Flood mark II")
        if (key === "HSW") return qsTr("Highest navigable water level")
        return ""
    }

    function characteristicLabel(entry) {
        var known = knownLabel(entry.shortname)
        if (known !== "") return known
        return (entry.longname || "").trim()
    }

    function metadataText(entry, key) {
        var parts = []
        if (entry.timespanStart || entry.timespanEnd) {
            if (entry.timespanStart && entry.timespanEnd)
                parts.push(entry.timespanStart + " – " + entry.timespanEnd)
            else
                parts.push(entry.timespanStart || entry.timespanEnd)
        }
        if (entry.validFrom)
            parts.push(qsTr("valid from %1").arg(entry.validFrom))
        if (entry.occurrences && entry.occurrences.length > 0)
            parts.push(qsTr("occurrences: %1").arg(entry.occurrences.join(", ")))
        if (isDepthKey(key))
            parts.push(qsTr("channel depth (not gauge height)"))
        return parts.join(" · ")
    }

    function buildGroup(entries, group) {
        var out = []
        var list = entries || []
        for (var i = 0; i < list.length; i++) {
            var entry = list[i]
            if (!entry) continue
            var key = upper(entry.shortname)
            if (group === "averages") {
                if (!isAverageKey(key)) continue
            } else if (group === "marks") {
                if (!isMarkKey(key)) continue
            } else if (group === "extremes") {
                if (!isExtremeKey(key)) continue
            } else {
                if (isAverageKey(key) || isMarkKey(key) || isExtremeKey(key)) continue
            }
            out.push({
                kind: "entry",
                shortname: (entry.shortname || "").trim(),
                label: characteristicLabel(entry),
                value: entry.value,
                unit: entry.unit || "",
                meta: metadataText(entry, key)
            })
        }
        return out
    }

    function buildReferenceRows(entries) {
        var groups = [
            { title: qsTr("Averages"), key: "averages" },
            { title: qsTr("Shipping & flood marks"), key: "marks" },
            { title: qsTr("Historical extremes"), key: "extremes" },
            { title: qsTr("Other reference values"), key: "other" }
        ]
        var rows = []
        for (var g = 0; g < groups.length; g++) {
            var groupRows = buildGroup(entries, groups[g].key)
            if (groupRows.length === 0) continue
            rows.push({ kind: "header", title: groups[g].title })
            for (var r = 0; r < groupRows.length; r++)
                rows.push(groupRows[r])
        }
        return rows
    }

    function buildLegendEntries(entries) {
        var out = []
        var list = entries || []
        for (var i = 0; i < list.length; i++) {
            var entry = list[i]
            if (!entry) continue
            var shortname = (entry.shortname || "").trim()
            if (shortname === "") continue
            var description = knownLabel(shortname)
            if (description === "")
                description = (entry.longname || "").trim()
            if (isDepthKey(upper(shortname))) {
                var depthNote = qsTr("fairway depth, not a gauge height")
                description = description === ""
                              ? depthNote
                              : description + " — " + depthNote
            }
            out.push({ shortname: shortname, description: description })
        }
        return out
    }

    function findCharacteristicValue(shortname) {
        var key = upper(shortname)
        var expectedUnit = (appController.unit || "").trim().toLowerCase()
        var list = appController.characteristicValues || []
        for (var i = 0; i < list.length; i++) {
            var entry = list[i]
            if (!entry || upper(entry.shortname) !== key || !isFinite(entry.value))
                continue
            if ((entry.unit || "").trim().toLowerCase() !== expectedUnit)
                continue
            return entry.value
        }
        return NaN
    }

    function formatValue(v) {
        if (!isFinite(v)) return "-"
        var rounded = Math.round(v)
        if (rounded === 0) rounded = 0
        return String(rounded)
    }

    function levelDisplayText() {
        if (!isFinite(appController.currentLevel)) return "–"
        var text = formatValue(appController.currentLevel) + " " + appController.unit
        if (appController.datum === "normalnull")
            text += " " + qsTr("above NN")
        return text
    }

    function formatSignedValue(v, decimals) {
        if (!isFinite(v)) return "-"
        var value = Math.abs(v) < (decimals > 0 ? 0.05 : 0.5) ? 0 : v
        var text = decimals > 0 ? value.toFixed(decimals) : String(Math.round(value))
        if (text === "-0.0") text = "0.0"
        if (text === "-0") text = "0"
        return value > 0 ? "+" + text : text
    }

    function formatDelta(v) {
        return formatSignedValue(v, 1) + " " + appController.unit
    }

    function deltaColor(v) {
        if (!isFinite(v)) return Theme.secondaryColor
        return v > 0 ? "#4caf50" : (v < 0 ? "#f44336" : Theme.secondaryColor)
    }

    function navStateBase(state) {
        if (state === "low") return qsTr("Low")
        if (state === "normal") return qsTr("Normal")
        if (state === "high") return qsTr("High")
        return qsTr("Unknown")
    }

    function navStateDisplay(state) {
        var text
        if (state === "low") text = "▼ " + qsTr("Low")
        else if (state === "high") text = "▲ " + qsTr("High")
        else if (state === "normal") text = qsTr("Normal")
        else text = "○ " + qsTr("Unknown")
        if (appController.fromCache)
            text += " · " + qsTr("last update")
        return text
    }

    function heroContextText() {
        var parts = []
        if (page.navStateMnwMhw !== "unknown")
            parts.push(navStateBase(page.navStateMnwMhw))
        if (isFinite(page.mwValue) && isFinite(appController.currentLevel)) {
            var diff = appController.currentLevel - page.mwValue
            parts.push(formatSignedValue(diff, 0) + " " + appController.unit
                       + " " + qsTr("vs MW"))
        }
        return parts.join(" · ")
    }

    function periodLabel() {
        if (appController.graphPeriodHours === 24) return qsTr("24 h")
        if (appController.graphPeriodHours === 72) return qsTr("3 d")
        if (appController.graphPeriodHours === 240) return qsTr("10 d")
        return appController.graphPeriodHours + " h"
    }

    function periodRangeText() {
        if (!page.hasData) return ""
        return qsTr("%1: %2–%3 %4")
            .arg(periodLabel())
            .arg(formatValue(appController.seriesMin))
            .arg(formatValue(appController.seriesMax))
            .arg(appController.unit)
    }

    function scrollToLegend() {
        if (!page.legendExpanded) return
        var y = legendSection.mapToItem(content, 0, 0).y
        var maxY = Math.max(0, flickable.contentHeight - flickable.height)
        scrollAnim.to = Math.max(0, Math.min(y - Theme.paddingLarge, maxY))
        scrollAnim.restart()
    }

    function returnToMapRoot() {
        var mapPage = pageStack.find(function(p) {
            return p && p.mapLandingPage === true
        })
        if (mapPage && pageStack.currentPage !== mapPage)
            pageStack.pop(mapPage, PageStackAction.Immediate)
    }

    onStatusChanged: {
        if (status === PageStatus.Active && appController.stationMissing)
            Qt.callLater(page.returnToMapRoot)
    }

    onLegendExpandedChanged: {
        if (expandingSection.expanded !== legendExpanded)
            expandingSection.expanded = legendExpanded
        if (legendExpanded)
            scrollTimer.restart()
    }

    SilicaFlickable {
        id: flickable
        anchors.fill: parent
        contentHeight: content.height + Theme.paddingLarge

        PullDownMenu {
            busy: appController.loading
            MenuItem {
                text: qsTr("Settings")
                onClicked: pageStack.push(Qt.resolvedUrl("SettingsPage.qml"))
            }
            MenuItem {
                text: qsTr("Change station")
                onClicked: pageStack.push(Qt.resolvedUrl("StationPickerPage.qml"))
            }
            MenuItem {
                text: qsTr("Refresh")
                onClicked: appController.refresh()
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
            id: content
            width: parent.width
            spacing: Theme.paddingMedium

            Item {
                width: parent.width
                height: dashboardHeader.topMargin
            }

            Item {
                id: navigationRow
                width: parent.width
                height: Theme.itemSizeMedium

                IconButton {
                    id: upstreamButton
                    anchors {
                        left: parent.left
                        leftMargin: Theme.horizontalPageMargin
                        verticalCenter: parent.verticalCenter
                    }
                    width: Theme.itemSizeMedium
                    height: Theme.itemSizeMedium
                    icon.source: "image://theme/icon-m-left"
                    enabled: appController.stationId !== ""
                             && appController.upstreamStationId !== ""
                             && !appController.loading
                             && !appController.legacySelectionPending
                    Accessible.name: qsTr("Upstream station")
                    Accessible.role: Accessible.Button
                    Accessible.focusable: true
                    Accessible.onPressAction: {
                        if (enabled)
                            appController.moveToAdjacentStation(
                                appController.upstreamStationId)
                    }
                    onClicked: appController.moveToAdjacentStation(
                                   appController.upstreamStationId)
                }

                IconButton {
                    id: downstreamButton
                    anchors {
                        right: parent.right
                        rightMargin: Theme.horizontalPageMargin
                        verticalCenter: parent.verticalCenter
                    }
                    width: Theme.itemSizeMedium
                    height: Theme.itemSizeMedium
                    icon.source: "image://theme/icon-m-right"
                    enabled: appController.stationId !== ""
                             && appController.downstreamStationId !== ""
                             && !appController.loading
                             && !appController.legacySelectionPending
                    Accessible.name: qsTr("Downstream station")
                    Accessible.role: Accessible.Button
                    Accessible.focusable: true
                    Accessible.onPressAction: {
                        if (enabled)
                            appController.moveToAdjacentStation(
                                appController.downstreamStationId)
                    }
                    onClicked: appController.moveToAdjacentStation(
                                   appController.downstreamStationId)
                }

                Button {
                    id: riverButton
                    anchors.centerIn: parent
                    width: Math.min(parent.width - 2 * Theme.itemSizeMedium
                                    - 2 * Theme.horizontalPageMargin,
                                    Theme.itemSizeLarge * 2.2)
                    height: Theme.itemSizeSmall
                    text: appController.water
                    Accessible.name: qsTr("River view") + ": " + appController.water
                    visible: appController.water.trim() !== ""
                             && !appController.legacySelectionPending
                    enabled: visible && appController.stationId !== ""
                    onClicked: pageStack.push(Qt.resolvedUrl("RiverPage.qml"), {
                        requestedWater: appController.water,
                        returnToDashboard: true
                    })
                }
            }

            Item {
                width: parent.width
                height: Math.max(dashboardHeader.height, dashboardFavorite.height)

                PageHeader {
                    id: dashboardHeader
                    width: parent.width - (dashboardFavorite.visible
                                           ? dashboardFavorite.width : 0)
                    title: appController.stationName !== ""
                           ? appController.stationName
                           : qsTr("Wasserspiegel")
                }

                FavoriteButton {
                    id: dashboardFavorite
                    anchors {
                        right: parent.right
                        rightMargin: Theme.horizontalPageMargin
                        verticalCenter: parent.verticalCenter
                    }
                    width: Theme.itemSizeMedium
                    height: Theme.itemSizeMedium
                    visible: appController.hasStation && !appController.legacySelectionPending
                    favorite: appController.favoriteIds.indexOf(
                                  (appController.stationId || "").toLowerCase()) !== -1
                    onClicked: appController.toggleFavorite(
                                   appController.stationId,
                                   appController.stationName,
                                   appController.water)
                }
            }

            // ---- config banner (tap to open Settings) ----

            BackgroundItem {
                visible: appController.needsConfig
                width: parent.width
                height: Theme.itemSizeSmall

                onClicked: pageStack.push(Qt.resolvedUrl("SettingsPage.qml"))

                Label {
                    anchors {
                        left: parent.left
                        leftMargin: Theme.horizontalPageMargin
                        right: parent.right
                        rightMargin: Theme.horizontalPageMargin
                        verticalCenter: parent.verticalCenter
                    }
                    text: qsTr("API URL is invalid or unreachable - tap to set up")
                    font.pixelSize: Theme.fontSizeSmall
                    color: Theme.highlightColor
                    wrapMode: Text.Wrap
                }
            }

            BackgroundItem {
                visible: appController.stationMissing
                width: parent.width
                height: Theme.itemSizeSmall

                onClicked: pageStack.push(Qt.resolvedUrl("StationPickerPage.qml"))

                Label {
                    anchors {
                        left: parent.left
                        leftMargin: Theme.horizontalPageMargin
                        right: parent.right
                        rightMargin: Theme.horizontalPageMargin
                        verticalCenter: parent.verticalCenter
                    }
                    text: qsTr("Station not available - tap to choose a station")
                    font.pixelSize: Theme.fontSizeSmall
                    color: Theme.highlightColor
                    wrapMode: Text.Wrap
                }
            }

            // ---- split hero: current level + stacked deltas ----

            Item {
                id: hero
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                height: Math.max(heroLeft.height, heroDeltas.height)

                Column {
                    id: heroLeft
                    width: parent.width - heroDeltas.width - Theme.paddingMedium
                    spacing: Theme.paddingSmall

                    Label {
                        width: parent.width
                        text: levelDisplayText()
                        font.pixelSize: Theme.fontSizeHuge * 1.45
                        font.bold: true
                        color: Theme.highlightColor
                        truncationMode: TruncationMode.Fade
                    }

                    Label {
                        width: parent.width
                        visible: text !== ""
                        text: heroContextText()
                        font.pixelSize: Theme.fontSizeSmall
                        color: Theme.secondaryColor
                        wrapMode: Text.Wrap
                    }
                }

                Grid {
                    id: heroDeltas
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    columns: 2
                    columnSpacing: Theme.paddingMedium
                    rowSpacing: Theme.paddingSmall

                    Label {
                        text: qsTr("24 h")
                        font.pixelSize: Theme.fontSizeExtraSmall
                        color: Theme.secondaryHighlightColor
                    }
                    Label {
                        text: formatDelta(appController.change1Day)
                        font.pixelSize: Theme.fontSizeSmall
                        color: deltaColor(appController.change1Day)
                    }
                    Label {
                        text: qsTr("3 d")
                        font.pixelSize: Theme.fontSizeExtraSmall
                        color: Theme.secondaryHighlightColor
                    }
                    Label {
                        text: formatDelta(appController.change3Day)
                        font.pixelSize: Theme.fontSizeSmall
                        color: deltaColor(appController.change3Day)
                    }
                    Label {
                        text: qsTr("7 d")
                        font.pixelSize: Theme.fontSizeExtraSmall
                        color: Theme.secondaryHighlightColor
                    }
                    Label {
                        text: formatDelta(appController.change7Day)
                        font.pixelSize: Theme.fontSizeSmall
                        color: deltaColor(appController.change7Day)
                    }
                }
            }

            // ---- offline / error notices ----

            Label {
                visible: appController.fromCache && !appController.loading
                width: parent.width - 2 * Theme.horizontalPageMargin
                x: Theme.horizontalPageMargin
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                font.pixelSize: Theme.fontSizeExtraSmall
                color: Theme.secondaryColor
                text: qsTr("Offline - showing data from %1")
                        .arg(Format.formatDate(new Date(appController.lastUpdatedMs), Formatter.Timepoint))
            }

            Label {
                visible: appController.error !== "" && !appController.loading
                width: parent.width - 2 * Theme.horizontalPageMargin
                x: Theme.horizontalPageMargin
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                font.pixelSize: Theme.fontSizeExtraSmall
                color: Theme.errorColor
                text: appController.error
            }

            // ---- server navigation states ----

            Column {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                spacing: Theme.paddingSmall

                Row {
                    width: parent.width
                    Label {
                        width: parent.width * 0.55
                        text: qsTr("Range (MNW–MHW)")
                        font.pixelSize: Theme.fontSizeSmall
                        color: Theme.secondaryHighlightColor
                    }
                    Label {
                        width: parent.width * 0.45
                        horizontalAlignment: Text.AlignRight
                        text: navStateDisplay(page.navStateMnwMhw)
                        font.pixelSize: Theme.fontSizeSmall
                        color: Theme.primaryColor
                    }
                }
                Row {
                    width: parent.width
                    Label {
                        width: parent.width * 0.55
                        text: qsTr("Shipping (NSW–HSW)")
                        font.pixelSize: Theme.fontSizeSmall
                        color: Theme.secondaryHighlightColor
                    }
                    Label {
                        width: parent.width * 0.45
                        horizontalAlignment: Text.AlignRight
                        text: navStateDisplay(page.navStateNswHsw)
                        font.pixelSize: Theme.fontSizeSmall
                        color: Theme.primaryColor
                    }
                }
                Label {
                    visible: appController.fromCache
                    width: parent.width
                    wrapMode: Text.Wrap
                    font.pixelSize: Theme.fontSizeExtraSmall
                    color: Theme.secondaryColor
                    text: qsTr("Navigation states reflect the last server evaluation from cached data.")
                }
            }

            // ---- period selector + chart + gauge band ----

            Rectangle {
                width: parent.width
                height: chartBand.height
                color: Theme.rgba(Theme.highlightColor, 0.08)

                Column {
                    id: chartBand
                    width: parent.width
                    spacing: Theme.paddingSmall

                    Row {
                        id: periodRow
                        x: Theme.horizontalPageMargin
                        width: parent.width - 2 * Theme.horizontalPageMargin
                        spacing: Theme.paddingSmall

                        property var periods: [
                            { label: qsTr("24 h"), hours: 24 },
                            { label: qsTr("3 d"), hours: 72 },
                            { label: qsTr("10 d"), hours: 240 }
                        ]

                        Row {
                            id: periodButtons
                            spacing: Theme.paddingSmall

                            Repeater {
                                model: periodRow.periods
                                delegate: BackgroundItem {
                                    height: Theme.itemSizeSmall
                                    width: Theme.itemSizeMedium * 1.3

                                    Rectangle {
                                        anchors.fill: parent
                                        radius: Theme.paddingSmall
                                        color: appController.graphPeriodHours === modelData.hours
                                               ? Theme.highlightBackgroundColor
                                               : Theme.secondaryHighlightColor
                                        opacity: appController.graphPeriodHours === modelData.hours
                                                 ? 0.8 : 0.2
                                    }

                                    Label {
                                        anchors.centerIn: parent
                                        text: modelData.label
                                        font.pixelSize: Theme.fontSizeSmall
                                        color: appController.graphPeriodHours === modelData.hours
                                               ? Theme.highlightColor
                                               : Theme.primaryColor
                                    }

                                    onClicked: appController.graphPeriodHours = modelData.hours
                                }
                            }
                        }

                        Label {
                            width: parent.width - periodButtons.width - parent.spacing
                            horizontalAlignment: Text.AlignRight
                            anchors.verticalCenter: parent.verticalCenter
                            text: page.periodRangeText()
                            font.pixelSize: Theme.fontSizeExtraSmall
                            color: Theme.secondaryColor
                            truncationMode: TruncationMode.Elide
                        }
                    }

                    Item {
                        id: chartRow
                        x: Theme.horizontalPageMargin
                        width: parent.width - 2 * Theme.horizontalPageMargin
                        height: Theme.itemSizeLarge * 3.2

                        TrendGraph {
                            id: trendGraph
                            width: chartRow.width - (gaugeStaff.hasGauge
                                                     ? gaugeStaff.width + Theme.paddingMedium : 0)
                            height: parent.height
                            points: appController.seriesPoints
                            chartMin: appController.chartMin
                            chartMax: appController.chartMax
                            thresholds: appController.chartThresholds
                            startMs: appController.seriesStartMs
                            endMs: appController.seriesEndMs
                            unit: appController.unit
                        }

                        GaugeStaff {
                            id: gaugeStaff
                            anchors.right: parent.right
                            width: Theme.itemSizeLarge * 1.35
                            height: parent.height
                            characteristics: appController.characteristicValues
                            currentLevel: appController.currentLevel
                            unit: appController.unit
                            visible: hasGauge
                        }
                    }
                }
            }

            // ---- grouped reference values ----

            SectionHeader {
                visible: page.referenceRows.length > 0
                text: qsTr("Reference values")
            }

            Repeater {
                model: page.referenceRows
                delegate: Column {
                    x: Theme.horizontalPageMargin
                    width: page.width - 2 * Theme.horizontalPageMargin
                    spacing: Theme.paddingSmall

                    Label {
                        visible: modelData.kind === "header"
                        width: parent.width
                        text: modelData.kind === "header" ? modelData.title : ""
                        font.pixelSize: Theme.fontSizeSmall
                        font.bold: true
                        color: Theme.highlightColor
                    }

                    Row {
                        visible: modelData.kind === "entry"
                        width: parent.width
                        spacing: Theme.paddingSmall

                        Column {
                            width: parent.width - valueLabel.width - parent.spacing
                            spacing: Theme.paddingSmall / 2

                            Label {
                                width: parent.width
                                wrapMode: Text.Wrap
                                text: modelData.kind === "entry"
                                      ? (modelData.shortname
                                         + (modelData.label !== ""
                                            ? "  " + modelData.label : ""))
                                      : ""
                                font.pixelSize: Theme.fontSizeSmall
                                color: Theme.primaryColor
                            }

                            Label {
                                visible: modelData.kind === "entry" && modelData.meta !== ""
                                width: parent.width
                                wrapMode: Text.Wrap
                                text: modelData.kind === "entry" ? modelData.meta : ""
                                font.pixelSize: Theme.fontSizeExtraSmall
                                color: Theme.secondaryColor
                            }
                        }

                        Label {
                            id: valueLabel
                            text: modelData.kind === "entry"
                                  ? formatValue(modelData.value) + " " + modelData.unit
                                  : ""
                            font.pixelSize: Theme.fontSizeSmall
                            color: Theme.primaryColor
                        }
                    }
                }
            }

            // ---- inline legend + info button ----

            Item {
                id: legendSection
                width: parent.width
                height: expandingSection.height

                ExpandingSection {
                    id: expandingSection
                    width: parent.width - legendButton.width
                    title: qsTr("Legend & abbreviations")
                    onExpandedChanged: {
                        if (page.legendExpanded !== expanded)
                            page.legendExpanded = expanded
                    }

                    content.sourceComponent: Column {
                        width: expandingSection.width
                        spacing: Theme.paddingSmall

                        Label {
                            x: Theme.horizontalPageMargin
                            width: parent.width - 2 * Theme.horizontalPageMargin
                            wrapMode: Text.Wrap
                            font.pixelSize: Theme.fontSizeExtraSmall
                            color: Theme.secondaryColor
                            text: qsTr("Reference values use the station's summary unit (cm) with API dates, timespans, and occurrence dates. Values in another unit are listed but not plotted on the shared scales.")
                        }

                        Label {
                            x: Theme.horizontalPageMargin
                            width: parent.width - 2 * Theme.horizontalPageMargin
                            wrapMode: Text.Wrap
                            font.pixelSize: Theme.fontSizeExtraSmall
                            color: Theme.secondaryColor
                            text: qsTr("TuGLW and TuRNW describe fairway depths below a reference level, not gauge heights, so they are not plotted on the gauge staff or trend graph.")
                        }

                        Label {
                            visible: page.legendEntries.length > 0
                            x: Theme.horizontalPageMargin
                            width: parent.width - 2 * Theme.horizontalPageMargin
                            text: qsTr("Abbreviations at this station")
                            font.pixelSize: Theme.fontSizeSmall
                            font.bold: true
                            color: Theme.highlightColor
                        }

                        Repeater {
                            model: page.legendEntries
                            delegate: Label {
                                x: Theme.horizontalPageMargin
                                width: parent.width - 2 * Theme.horizontalPageMargin
                                wrapMode: Text.Wrap
                                text: modelData.description !== ""
                                      ? modelData.shortname + " – " + modelData.description
                                      : modelData.shortname
                                font.pixelSize: Theme.fontSizeExtraSmall
                                color: Theme.primaryColor
                            }
                        }

                        Label {
                            visible: page.legendEntries.length === 0
                            x: Theme.horizontalPageMargin
                            width: parent.width - 2 * Theme.horizontalPageMargin
                            wrapMode: Text.Wrap
                            font.pixelSize: Theme.fontSizeExtraSmall
                            color: Theme.secondaryColor
                            text: qsTr("No station-specific reference values are available; navigation states are explained below.")
                        }

                        Label {
                            x: Theme.horizontalPageMargin
                            width: parent.width - 2 * Theme.horizontalPageMargin
                            wrapMode: Text.Wrap
                            font.pixelSize: Theme.fontSizeSmall
                            font.bold: true
                            color: Theme.highlightColor
                            text: qsTr("Navigation states")
                        }

                        Label {
                            x: Theme.horizontalPageMargin
                            width: parent.width - 2 * Theme.horizontalPageMargin
                            wrapMode: Text.Wrap
                            font.pixelSize: Theme.fontSizeExtraSmall
                            color: Theme.secondaryColor
                            text: qsTr("Range (MNW–MHW) compares the latest fresh measurement with the mean low water (MNW) and mean high water (MHW) thresholds. Shipping (NSW–HSW) compares it with the highest navigable water level (HSW). Missing or stale data makes the server report Unknown at evaluation time. Cached or offline states show the last server evaluation, not live freshness.")
                        }

                        Item {
                            width: parent.width
                            height: Theme.paddingMedium
                        }
                    }
                }

                IconButton {
                    id: legendButton
                    anchors {
                        right: parent.right
                        rightMargin: Theme.paddingMedium
                        top: parent.top
                    }
                    width: Theme.itemSizeMedium
                    height: Theme.itemSizeMedium
                    icon.source: "image://theme/icon-m-about"
                    onClicked: page.legendExpanded = !page.legendExpanded
                    Accessible.name: page.legendExpanded
                                    ? qsTr("Hide legend and abbreviations")
                                    : qsTr("Show legend and abbreviations")
                    Accessible.description: qsTr("Toggles the Legend & abbreviations section")
                }
            }

            // ---- station details ----

            Column {
                width: parent.width
                spacing: Theme.paddingSmall

                DetailItem {
                    label: qsTr("River")
                    value: appController.water
                }
                DetailItem {
                    label: qsTr("Station")
                    value: appController.stationName
                }
                DetailItem {
                    label: qsTr("from source")
                    value: appController.km > 0 ? appController.km.toFixed(1) : "-"
                }
                DetailItem {
                    label: qsTr("Last measurement")
                    value: appController.measuredAtMs > 0
                           ? Format.formatDate(new Date(appController.measuredAtMs), Formatter.Timepoint)
                           : "-"
                }
            }
        }
    }

    BusyIndicator {
        anchors.centerIn: parent
        running: appController.loading && !page.hasData
        size: BusyIndicatorSize.Large
    }

    Connections {
        target: appController
        onStationMissingChanged: {
            if (appController.stationMissing && page.status === PageStatus.Active)
                Qt.callLater(page.returnToMapRoot)
        }
    }

    Timer {
        id: scrollTimer
        interval: 60
        onTriggered: page.scrollToLegend()
    }

    PropertyAnimation {
        id: scrollAnim
        target: flickable
        property: "contentY"
        duration: 200
        easing.type: Easing.InOutQuad
    }
}
