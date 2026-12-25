import QtQuick 2.0
import Sailfish.Silica 1.0

Item {
    id: gauge

    property var characteristics: []
    property real currentLevel: NaN
    property string unit: "cm"

    readonly property real labelHeight: Theme.fontSizeTiny * 1.5
    readonly property real labelStep: labelHeight + Theme.paddingSmall * 0.5
    readonly property real barLeft: Theme.paddingSmall * 0.5
    readonly property real barWidth: Theme.paddingSmall * 0.8
    readonly property real labelLeft: barLeft + barWidth + Theme.paddingSmall
    readonly property real topMargin: labelHeight
    readonly property real bottomMargin: labelHeight

    function formatValue(v) {
        if (!isFinite(v)) return "-"
        var rounded = Math.round(v)
        if (rounded === 0) rounded = 0
        return String(rounded)
    }

    function classify(shortname) {
        var key = (shortname || "").trim().toUpperCase()
        if (key === "NNW" || key === "NW" || key === "MNW")
            return "low"
        if (key === "MW")
            return "average"
        if (key === "MHW" || key === "M_I" || key === "M_II"
                || key === "HSW" || key === "GLW")
            return "flood"
        if (key === "HW" || key === "HHW")
            return "extreme"
        return "average"
    }

    function styleColor(style) {
        if (style === "current") return Theme.highlightColor
        if (style === "low") return Theme.secondaryHighlightColor
        if (style === "flood") return Theme.highlightColor
        if (style === "extreme") return Theme.secondaryColor
        return Theme.primaryColor
    }

    function eligibleEntries() {
        var out = []
        var list = characteristics || []
        var expectedUnit = (unit || "").trim().toLowerCase()
        for (var i = 0; i < list.length; i++) {
            var entry = list[i]
            if (!entry || !isFinite(entry.value))
                continue
            var entryUnit = (entry.unit || "").trim().toLowerCase()
            if (entryUnit !== expectedUnit)
                continue
            if (!appController.isGaugeHeightCharacteristic(
                        entry.shortname || "", entry.unit || ""))
                continue
            out.push(entry)
        }
        return out
    }

    readonly property var gaugeEntries: eligibleEntries()
    readonly property bool hasGauge: gaugeEntries.length > 0

    function buildMarkerData() {
        if (!hasGauge)
            return { markers: [], lo: 0, hi: 1 }
        var refs = gaugeEntries
        var minValue = Infinity
        var maxValue = -Infinity
        for (var i = 0; i < refs.length; i++) {
            minValue = Math.min(minValue, refs[i].value)
            maxValue = Math.max(maxValue, refs[i].value)
        }
        var hasCurrent = isFinite(currentLevel)
        if (hasCurrent) {
            minValue = Math.min(minValue, currentLevel)
            maxValue = Math.max(maxValue, currentLevel)
        }
        if (!isFinite(minValue) || !isFinite(maxValue))
            return { markers: [], lo: 0, hi: 1 }

        var diff = maxValue - minValue
        var span = Math.max(diff, 10.0)
        var mid = (minValue + maxValue) / 2
        var lo = minValue
        var hi = maxValue
        if (diff < span) {
            lo = mid - span / 2
            hi = mid + span / 2
        }
        var usable = Math.max(height - topMargin - bottomMargin, 1)
        function yFor(value) {
            return topMargin + (hi - value) / (hi - lo) * usable
        }

        var markers = []
        for (var r = 0; r < refs.length; r++) {
            var ref = refs[r]
            var shortname = ref.shortname || ""
            markers.push({
                kind: "reference",
                shortname: shortname,
                value: ref.value,
                y: yFor(ref.value),
                style: classify(shortname),
                priority: 1,
                text: shortname + " " + formatValue(ref.value)
            })
        }
        if (hasCurrent) {
            markers.push({
                kind: "current",
                shortname: "",
                value: currentLevel,
                y: yFor(currentLevel),
                style: "current",
                priority: 0,
                text: formatValue(currentLevel) + " " + unit
            })
        }
        return { markers: markers, lo: lo, hi: hi }
    }

    readonly property var markerData: buildMarkerData()

    function buildLabels() {
        var rawMarkers = markerData.markers || []
        if (!rawMarkers.length)
            return []

        // Coincident reference values share one label (e.g. HSW/M_II 760)
        // while keeping the current-level label independent and highest priority.
        var markers = []
        var referenceGroups = []
        for (var mi = 0; mi < rawMarkers.length; mi++) {
            var raw = rawMarkers[mi]
            if (raw.kind === "current") {
                markers.push(raw)
                continue
            }
            var merged = false
            for (var ri = 0; ri < referenceGroups.length; ri++) {
                var group = referenceGroups[ri]
                if (Math.abs(group.value - raw.value) < 0.0001) {
                    group.shortnames.push(raw.shortname || "")
                    group.text = group.shortnames.join("/")
                               + " " + formatValue(group.value)
                    merged = true
                    break
                }
            }
            if (!merged) {
                var texts = [raw.shortname || ""]
                var clone = {
                    kind: raw.kind,
                    shortname: raw.shortname,
                    shortnames: texts,
                    value: raw.value,
                    y: raw.y,
                    style: raw.style,
                    priority: raw.priority,
                    text: raw.shortname + " " + formatValue(raw.value)
                }
                referenceGroups.push(clone)
                markers.push(clone)
            }
        }
        markers.sort(function(a, b) {
            if (a.priority !== b.priority)
                return a.priority - b.priority
            if (a.y !== b.y)
                return a.y - b.y
            return (a.text || "").localeCompare(b.text || "")
        })

        var maxY = Math.max(height - labelHeight, 0)
        var placements = []
        var labels = []
        function overlaps(candidate) {
            var gap = labelStep - labelHeight
            for (var i = 0; i < placements.length; i++) {
                var other = placements[i]
                if (candidate < other + labelHeight + gap
                        && candidate + labelHeight + gap > other)
                    return true
            }
            return false
        }

        for (var m = 0; m < markers.length; m++) {
            var marker = markers[m]
            var desired = Math.max(0, Math.min(marker.y - labelHeight / 2, maxY))
            var chosen = null
            if (marker.priority === 0) {
                chosen = desired
            } else {
                // Nudge up/down within a bounded range; leader lines make any
                // offset explicit, and labels that still collide are skipped
                // while their markers and reference-list values remain.
                var offsets = [0, -1, 1, -2, 2, -3, 3]
                for (var o = 0; o < offsets.length; o++) {
                    var candidate = Math.max(0, Math.min(
                                               desired + offsets[o] * labelStep, maxY))
                    if (!overlaps(candidate)) {
                        chosen = candidate
                        break
                    }
                }
            }
            if (chosen !== null)
                placements.push(chosen)
            labels.push({
                kind: marker.kind,
                shortname: marker.shortname,
                value: marker.value,
                style: marker.style,
                visible: chosen !== null,
                y: chosen !== null ? chosen : desired,
                markerY: marker.y,
                text: marker.text
            })
        }
        return labels
    }

    readonly property var labels: buildLabels()

    onMarkerDataChanged: canvas.requestPaint()
    onLabelsChanged: canvas.requestPaint()
    onHeightChanged: canvas.requestPaint()
    onWidthChanged: canvas.requestPaint()
    onVisibleChanged: if (visible) canvas.requestPaint()

    Canvas {
        id: canvas
        anchors.fill: parent
        onAvailableChanged: if (available) requestPaint()
        Component.onCompleted: requestPaint()

        onPaint: {
            var ctx = getContext("2d")
            ctx.reset()
            var data = gauge.markerData
            var markers = data.markers || []
            if (!markers.length || width <= 0 || height <= 0)
                return

            var usable = Math.max(height - gauge.topMargin - gauge.bottomMargin, 1)
            ctx.fillStyle = Theme.rgba(Theme.primaryColor, 0.18)
            ctx.fillRect(gauge.barLeft, gauge.topMargin,
                         gauge.barWidth, usable)

            // Draw secondary markers first so the current marker stays on top.
            var ordered = markers.slice(0)
            ordered.sort(function(a, b) {
                return b.priority - a.priority
            })
            var cx = gauge.barLeft + gauge.barWidth / 2
            for (var i = 0; i < ordered.length; i++) {
                var marker = ordered[i]
                var color = gauge.styleColor(marker.style)
                ctx.strokeStyle = color
                ctx.fillStyle = color
                ctx.lineWidth = marker.style === "current" ? 2.5 : 1.5

                ctx.beginPath()
                ctx.moveTo(gauge.barLeft + gauge.barWidth, marker.y)
                ctx.lineTo(gauge.labelLeft - 2, marker.y)
                ctx.stroke()

                var r = marker.style === "current" ? 5 : 3.5
                ctx.beginPath()
                if (marker.style === "low") {
                    // downward triangle
                    ctx.moveTo(cx, marker.y + r)
                    ctx.lineTo(cx - r, marker.y - r)
                    ctx.lineTo(cx + r, marker.y - r)
                    ctx.closePath()
                    ctx.fill()
                } else if (marker.style === "flood") {
                    // diamond
                    ctx.moveTo(cx, marker.y - r)
                    ctx.lineTo(cx + r, marker.y)
                    ctx.lineTo(cx, marker.y + r)
                    ctx.lineTo(cx - r, marker.y)
                    ctx.closePath()
                    ctx.fill()
                } else if (marker.style === "extreme") {
                    // square
                    ctx.rect(cx - r, marker.y - r, r * 2, r * 2)
                    ctx.fill()
                } else if (marker.style === "current") {
                    // filled circle
                    ctx.arc(cx, marker.y, r, 0, Math.PI * 2)
                    ctx.fill()
                } else {
                    // hollow circle for averages
                    ctx.arc(cx, marker.y, r, 0, Math.PI * 2)
                    ctx.stroke()
                }
            }

            // Connect nudged labels to their marker so they do not look
            // attached to a neighbouring marker.
            var labels = gauge.labels || []
            ctx.lineWidth = 1
            ctx.strokeStyle = Theme.rgba(Theme.secondaryColor, 0.55)
            for (var l = 0; l < labels.length; l++) {
                var label = labels[l]
                if (!label.visible || label.kind === "current") continue
                var labelCenter = label.y + gauge.labelHeight / 2
                if (Math.abs(labelCenter - label.markerY) < 1) continue
                ctx.beginPath()
                ctx.moveTo(gauge.labelLeft - 2, label.markerY)
                ctx.lineTo(gauge.labelLeft - 2, labelCenter)
                ctx.stroke()
            }
        }
    }

    Repeater {
        model: gauge.labels
        delegate: Label {
            x: gauge.labelLeft
            y: modelData.y
            width: gauge.width - x - Theme.paddingSmall
            height: gauge.labelHeight
            visible: modelData.visible
            text: modelData.text
            color: modelData.kind === "current"
                   ? Theme.highlightColor
                   : Theme.secondaryColor
            font.pixelSize: Theme.fontSizeTiny
            font.bold: modelData.kind === "current"
            verticalAlignment: Text.AlignVCenter
            truncationMode: TruncationMode.Elide
        }
    }

    Accessible.name: qsTr("Gauge staff with current level and reference markers")
}
