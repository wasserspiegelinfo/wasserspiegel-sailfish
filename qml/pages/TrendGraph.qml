import QtQuick 2.0
import Sailfish.Silica 1.0

Item {
    id: graph

    property var points: []
    property real chartMin: 0
    property real chartMax: 1
    property var thresholds: []
    property double startMs: 0
    property double endMs: 0
    property string unit: "cm"

    readonly property real leftMargin: Theme.fontSizeSmall * 2.6
    readonly property real bottomMargin: Theme.fontSizeSmall * 1.6
    readonly property real topPadding: Theme.paddingSmall

    function formatValue(v) {
        if (!isFinite(v)) return "-"
        var rounded = Math.round(v)
        if (Math.abs(v - rounded) < 0.05) {
            if (rounded === 0) rounded = 0
            return String(rounded)
        }
        var s = v.toFixed(1)
        if (s === "-0.0") s = "0.0"
        return s
    }

    function formatAxisDate(ms, withTime) {
        if (!(ms > 0)) return ""
        var d = new Date(ms)
        var text = (d.getMonth() + 1) + "/" + d.getDate()
        if (withTime) {
            var hh = d.getHours() < 10 ? "0" + d.getHours() : String(d.getHours())
            var mm = d.getMinutes() < 10 ? "0" + d.getMinutes() : String(d.getMinutes())
            text += " " + hh + ":" + mm
        }
        return text
    }

    Canvas {
        id: canvas
        anchors {
            top: parent.top
            left: parent.left
            right: parent.right
        }
        height: parent.height - graph.bottomMargin

        // Canvas may not be laid out yet when data first arrives - repaint
        // whenever it becomes available or its size changes.
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        onAvailableChanged: if (available) requestPaint()
        Component.onCompleted: requestPaint()

        onPaint: {
            var ctx = getContext("2d")
            ctx.reset()

            var w = width - graph.leftMargin
            var h = height - 2 * graph.topPadding
            if (w <= 0 || h <= 0) return

            var range = graph.chartMax - graph.chartMin
            if (range <= 0) range = 1

            var pts = graph.points
            if (pts.length < 2) return

            function px(i) { return graph.leftMargin + pts[i].x * w }
            function py(i) {
                return graph.topPadding + (h - (pts[i].y - graph.chartMin) / range * h)
            }

            // Contextual threshold lines, drawn as manual dash segments
            // (Sailfish Qt 5.6 Canvas has no setLineDash).
            var thresholdList = graph.thresholds || []
            var groups = []
            for (var ti = 0; ti < thresholdList.length; ti++) {
                var threshold = thresholdList[ti]
                if (!threshold || !isFinite(threshold.value)) continue
                if (threshold.value < graph.chartMin || threshold.value > graph.chartMax) continue
                var ty = graph.topPadding
                    + (h - (threshold.value - graph.chartMin) / range * h)
                var merged = false
                for (var gi = 0; gi < groups.length; gi++) {
                    if (Math.abs(groups[gi].value - threshold.value) < 0.0001) {
                        groups[gi].labels.push(threshold.shortname || "")
                        merged = true
                        break
                    }
                }
                if (!merged) {
                    groups.push({ value: threshold.value, y: ty, labels: [threshold.shortname || ""] })
                }
            }
            ctx.lineWidth = 1
            ctx.strokeStyle = Theme.rgba(Theme.highlightColor, 0.65)
            var x = graph.leftMargin
            var right = graph.leftMargin + w
            for (var g = 0; g < groups.length; g++) {
                var group = groups[g]
                var y = group.y
                x = graph.leftMargin
                ctx.beginPath()
                while (x < right) {
                    ctx.moveTo(x, y)
                    ctx.lineTo(Math.min(x + 5, right), y)
                    x += 9
                }
                ctx.stroke()
            }

            // Captions are positioned independently of lines: nudge or omit
            // colliding captions while keeping every threshold line visible.
            ctx.fillStyle = Theme.rgba(Theme.highlightColor, 0.9)
            ctx.font = Theme.fontSizeTiny + "px sans-serif"
            ctx.textAlign = "right"
            ctx.textBaseline = "top"
            var captionHeight = Theme.fontSizeTiny + 2
            var captionGroups = groups.slice(0)
            captionGroups.sort(function(a, b) { return a.y - b.y })
            var placedCaptions = []
            for (var cg = 0; cg < captionGroups.length; cg++) {
                var captionGroup = captionGroups[cg]
                var cy = captionGroup.y
                var candidates = []
                if (cy - captionHeight - 2 >= graph.topPadding)
                    candidates.push(cy - captionHeight - 2)
                if (cy + 2 + captionHeight <= height)
                    candidates.push(cy + 2)
                if (cy - 2 * captionHeight - 4 >= graph.topPadding)
                    candidates.push(cy - 2 * captionHeight - 4)
                if (cy + 2 + 2 * captionHeight <= height)
                    candidates.push(cy + 2 + captionHeight + 2)
                var chosenTop = null
                for (var ci = 0; ci < candidates.length; ci++) {
                    var candidate = candidates[ci]
                    var overlaps = false
                    for (var pi = 0; pi < placedCaptions.length; pi++) {
                        var placed = placedCaptions[pi]
                        if (candidate < placed.bottom + 1
                                && candidate + captionHeight > placed.top - 1) {
                            overlaps = true
                            break
                        }
                    }
                    if (!overlaps) {
                        chosenTop = candidate
                        break
                    }
                }
                if (chosenTop === null)
                    continue
                placedCaptions.push({
                    top: chosenTop,
                    bottom: chosenTop + captionHeight
                })
                var label = captionGroup.labels.join("/") + " "
                    + graph.formatValue(captionGroup.value)
                ctx.fillText(label, right - 2, chosenTop)
            }

            // subtle fill under the line
            ctx.beginPath()
            ctx.moveTo(px(0), height)
            for (var i = 0; i < pts.length; i++) ctx.lineTo(px(i), py(i))
            ctx.lineTo(px(pts.length - 1), height)
            ctx.closePath()
            ctx.fillStyle = Theme.rgba(Theme.highlightColor, 0.15)
            ctx.fill()

            // the line itself
            ctx.beginPath()
            for (var j = 0; j < pts.length; j++) {
                if (j === 0) ctx.moveTo(px(j), py(j))
                else ctx.lineTo(px(j), py(j))
            }
            ctx.lineWidth = 2
            ctx.strokeStyle = Theme.highlightColor
            ctx.stroke()

            // latest value dot
            ctx.beginPath()
            ctx.arc(px(pts.length - 1), py(pts.length - 1), 4, 0, Math.PI * 2)
            ctx.fillStyle = Theme.highlightColor
            ctx.fill()
        }
    }

    // min/max labels on the left
    Label {
        anchors { top: parent.top; topMargin: graph.topPadding; left: parent.left }
        font.pixelSize: Theme.fontSizeExtraSmall
        color: Theme.secondaryColor
        text: graph.formatValue(graph.chartMax)
    }
    Label {
        anchors { bottom: canvas.bottom; left: parent.left }
        font.pixelSize: Theme.fontSizeExtraSmall
        color: Theme.secondaryColor
        text: graph.formatValue(graph.chartMin)
    }

    // compact time axis labels for narrower graph widths
    Label {
        anchors { left: parent.left; leftMargin: graph.leftMargin; bottom: parent.bottom }
        font.pixelSize: Theme.fontSizeExtraSmall
        color: Theme.secondaryColor
        text: graph.formatAxisDate(graph.startMs, false)
    }
    Label {
        anchors { right: parent.right; bottom: parent.bottom }
        font.pixelSize: Theme.fontSizeExtraSmall
        color: Theme.secondaryColor
        text: graph.formatAxisDate(graph.endMs, true)
    }

    onPointsChanged: {
        canvas.requestPaint()
        repaintTimer.restart()
    }
    onChartMinChanged: canvas.requestPaint()
    onChartMaxChanged: canvas.requestPaint()
    onThresholdsChanged: canvas.requestPaint()

    // Repaint when the underlying data changes (arrives asynchronously
    // after a station change). The property handlers above can miss it
    // when the graph is mid-transition; the signal is more reliable.
    Connections {
        target: appController
        onGraphSeriesChanged: canvas.requestPaint()
        onChartWindowChanged: canvas.requestPaint()
    }

    // Belt-and-suspenders: force a repaint shortly after the points
    // change, in case the Canvas was not yet laid out / visible.
    Timer {
        id: repaintTimer
        interval: 50
        onTriggered: canvas.requestPaint()
    }
}
