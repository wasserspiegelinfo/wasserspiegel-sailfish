import QtQuick 2.0
import Sailfish.Silica 1.0

Item {
    id: mapView
    clip: true

    property var stations: []
    property string selectedStationId: ""
    property var fallbackSelectedStation: null
    property double userLatitude: -1
    property double userLongitude: -1
    property double userAccuracyM: -1
    property bool userLocationVisible: false
    property double minZoom: 1.0
    property double maxZoom: 14.0
    property double zoom: 1.0
    property double centerX: 0
    property double centerY: 0
    property bool geometryReady: false
    property var geometryData: null
    property var cities: []
    property double lastPinchTime: 0

    property var bbox: ({ "min_lon": 5.65, "min_lat": 47.1, "max_lon": 15.2, "max_lat": 55.15 })
    readonly property double cosMidLat: Math.cos((bbox.min_lat + bbox.max_lat) * 0.5 * Math.PI / 180.0)
    readonly property double worldWidth: (bbox.max_lon - bbox.min_lon) * cosMidLat
    readonly property double worldHeight: bbox.max_lat - bbox.min_lat
    readonly property double baseScale: Math.min(width / worldWidth, height / worldHeight)
    readonly property double verticalBias: 0.65

    signal stationTapped(string stationId)
    signal viewportChanged(double centerLat, double centerLon)
    signal bundledStationsLoaded(var stations)
    signal bundledStationsUnavailable()
    signal bundledStationsLoading()

    Component.onCompleted: {
        centerX = worldWidth / 2
        centerY = worldHeight / 2
        loadGeometry()
    }
    onWidthChanged: layoutChanged()
    onHeightChanged: layoutChanged()
    onGeometryReadyChanged: if (geometryReady) layoutChanged()
    onStationsChanged: scheduleMarkerRepaint()
    onSelectedStationIdChanged: scheduleMarkerRepaint()
    onFallbackSelectedStationChanged: scheduleMarkerRepaint()
    onUserLatitudeChanged: scheduleMarkerRepaint()
    onUserLongitudeChanged: scheduleMarkerRepaint()
    onUserAccuracyMChanged: scheduleMarkerRepaint()
    onUserLocationVisibleChanged: scheduleMarkerRepaint()

    function loadGeometry() {
        var xhr = new XMLHttpRequest()
        bundledStationsLoading()
        xhr.open("GET", Qt.resolvedUrl("../data/germany-map.json"))
        xhr.onreadystatechange = function() {
            if (xhr.readyState !== XMLHttpRequest.DONE)
                return
            if (xhr.status === 200 || xhr.status === 0) {
                try {
                    var data = JSON.parse(xhr.responseText)
                    geometryData = data
                    if (data.bbox) {
                        bbox = data.bbox
                        centerX = worldWidth / 2
                        centerY = worldHeight / 2
                    }
                    geometryReady = true
                    cities = data.cities || []
                    layoutChanged()
                    bundledStationsLoaded(data.stations || [])
                } catch (e) {
                    console.warn("MapView: failed to parse geometry: " + e)
                    bundledStationsUnavailable()
                }
            } else {
                console.warn("MapView: failed to load geometry (status " + xhr.status + ")")
                bundledStationsUnavailable()
            }
        }
        xhr.send()
    }

    function layoutChanged() {
        clampCenter()
        staticCanvas.requestPaint()
        markersCanvas.requestPaint()
    }

    function projectLon(lon) {
        return (lon - bbox.min_lon) * cosMidLat
    }

    function projectLat(lat) {
        return bbox.max_lat - lat
    }

    function unprojectLon(wx) {
        return bbox.min_lon + wx / cosMidLat
    }

    function unprojectLat(wy) {
        return bbox.max_lat - wy
    }

    function clampCenter() {
        if (width <= 0 || height <= 0 || baseScale <= 0) {
            centerX = worldWidth / 2
            centerY = worldHeight / 2
            return
        }
        var halfW = width / (2 * baseScale * zoom)
        var halfH = height / (2 * baseScale * zoom)
        if (worldWidth <= 2 * halfW) {
            centerX = worldWidth / 2
        } else {
            centerX = Math.max(halfW, Math.min(worldWidth - halfW, centerX))
        }
        if (worldHeight <= 2 * halfH) {
            centerY = worldHeight / 2 + verticalBias * (halfH - worldHeight / 2)
        } else {
            centerY = Math.max(halfH, Math.min(worldHeight - halfH, centerY))
        }
    }

    function screenToWorld(sx, sy) {
        var scale = baseScale * zoom
        return {
            x: centerX + (sx - width / 2) / scale,
            y: centerY + (sy - height / 2) / scale
        }
    }

    function worldToScreen(wx, wy) {
        var scale = baseScale * zoom
        return {
            x: width / 2 + (wx - centerX) * scale,
            y: height / 2 + (wy - centerY) * scale
        }
    }

    function latLonAt(sx, sy) {
        var w = screenToWorld(sx, sy)
        return { lat: unprojectLat(w.y), lon: unprojectLon(w.x) }
    }

    function centerLatLon() {
        return {
            lat: unprojectLat(centerY),
            lon: unprojectLon(centerX)
        }
    }

    function centerOn(lat, lon) {
        if (!isFinite(lat) || !isFinite(lon))
            return
        zoom = Math.max(zoom, 2.2)
        centerX = projectLon(lon)
        centerY = projectLat(lat)
        clampCenter()
        markerRepaintTimer.restart()
        emitViewportChanged()
    }

    function isInBounds(lat, lon) {
        return isFinite(lat) && isFinite(lon)
            && lat >= bbox.min_lat && lat <= bbox.max_lat
            && lon >= bbox.min_lon && lon <= bbox.max_lon
    }

    function centerOnUserLocation(lat, lon) {
        if (!isInBounds(lat, lon))
            return false
        zoom = Math.max(zoom, 3.0)
        centerX = projectLon(lon)
        centerY = projectLat(lat)
        clampCenter()
        markerRepaintTimer.restart()
        emitViewportChanged()
        return true
    }

    function fallbackSelectedMarker() {
        var fb = fallbackSelectedStation
        if (!fb || !fb.id || fb.id !== selectedStationId)
            return null
        if (!isFinite(fb.latitude) || !isFinite(fb.longitude))
            return null
        for (var i = 0; i < stations.length; ++i) {
            if (stations[i] && stations[i].id === fb.id)
                return null
        }
        return fb
    }

    function panBy(dx, dy) {
        var scale = baseScale * zoom
        if (scale <= 0)
            return
        centerX -= dx / scale
        centerY -= dy / scale
        clampCenter()
        markerRepaintTimer.restart()
        emitViewportChanged()
    }

    function setZoom(nextZoom) {
        zoom = Math.max(minZoom, Math.min(maxZoom, nextZoom))
        clampCenter()
        markerRepaintTimer.restart()
        emitViewportChanged()
    }

    function emitViewportChanged() {
        var c = centerLatLon()
        viewportChanged(c.lat, c.lon)
    }

    function scheduleMarkerRepaint() {
        markerRepaintTimer.restart()
    }

    function visibleStationAt(sx, sy) {
        var hitRadius = Math.max(22, (Math.min(width, height) * 0.045)
                                     / Math.sqrt(Math.max(1, mapView.zoom)))
        var best = null
        var bestDist = hitRadius * hitRadius
        for (var i = 0; i < stations.length; ++i) {
            var s = stations[i]
            if (!isFinite(s.latitude) || !isFinite(s.longitude))
                continue
            var p = worldToScreen(projectLon(s.longitude), projectLat(s.latitude))
            if (p.x < -hitRadius || p.y < -hitRadius || p.x > width + hitRadius || p.y > height + hitRadius)
                continue
            var dx = p.x - sx
            var dy = p.y - sy
            var d2 = dx * dx + dy * dy
            if (d2 < bestDist || (d2 === bestDist && best !== null && s.id < best.id)) {
                bestDist = d2
                best = s
            }
        }
        return best
    }

    function markerColor(state) {
        if (state === "rising") return "#d55e00"
        if (state === "falling") return "#0072b2"
        if (state === "stable") return "#009e73"
        return "#9e9e9e"
    }

    function drawMarker(ctx, x, y, state, radius, selected) {
        var color = markerColor(state)
        ctx.save()
        ctx.translate(x, y)
        if (selected) {
            ctx.beginPath()
            ctx.arc(0, 0, radius + 5, 0, Math.PI * 2)
            ctx.lineWidth = 2.5
            ctx.strokeStyle = Theme.highlightColor
            ctx.stroke()
        }
        ctx.beginPath()
        if (state === "rising") {
            ctx.moveTo(0, -radius * 1.15)
            ctx.lineTo(radius, radius * 0.85)
            ctx.lineTo(-radius, radius * 0.85)
            ctx.closePath()
            ctx.fillStyle = color
            ctx.fill()
            ctx.lineWidth = 1
            ctx.strokeStyle = "#ffffff"
            ctx.stroke()
        } else if (state === "falling") {
            ctx.moveTo(0, radius * 1.15)
            ctx.lineTo(radius, -radius * 0.85)
            ctx.lineTo(-radius, -radius * 0.85)
            ctx.closePath()
            ctx.fillStyle = color
            ctx.fill()
            ctx.lineWidth = 1
            ctx.strokeStyle = "#ffffff"
            ctx.stroke()
        } else if (state === "stable") {
            ctx.arc(0, 0, radius * 0.9, 0, Math.PI * 2)
            ctx.fillStyle = color
            ctx.fill()
            ctx.lineWidth = 1
            ctx.strokeStyle = "#ffffff"
            ctx.stroke()
        } else {
            ctx.moveTo(0, -radius)
            ctx.lineTo(radius, 0)
            ctx.lineTo(0, radius)
            ctx.lineTo(-radius, 0)
            ctx.closePath()
            ctx.fillStyle = "#3d3d3d"
            ctx.fill()
            ctx.lineWidth = 1.5
            ctx.strokeStyle = color
            ctx.stroke()
        }
        ctx.restore()
    }

    Canvas {
        id: staticCanvas
        x: mapView.width / 2 - mapView.centerX * mapView.baseScale * mapView.zoom
        y: mapView.height / 2 - mapView.centerY * mapView.baseScale * mapView.zoom
        width: mapView.worldWidth * mapView.baseScale
        height: mapView.worldHeight * mapView.baseScale
        scale: mapView.zoom
        transformOrigin: Item.TopLeft
        visible: mapView.geometryReady && mapView.width > 0 && mapView.height > 0
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        onVisibleChanged: {
            if (visible) requestPaint()
        }

        onPaint: {
            var ctx = getContext("2d")
            ctx.reset()
            if (!mapView.geometryData)
                return
            var data = mapView.geometryData
            var s = mapView.baseScale
            var cosMid = mapView.cosMidLat
            var minLon = mapView.bbox.min_lon
            var maxLat = mapView.bbox.max_lat

            function toX(lon) { return (lon - minLon) * cosMid * s }
            function toY(lat) { return (maxLat - lat) * s }

            // Germany landmass fill and outline.
            if (data.outline) {
                for (var r = 0; r < data.outline.length; ++r) {
                    var ring = data.outline[r]
                    if (ring.length < 3) continue
                    ctx.beginPath()
                    for (var i = 0; i < ring.length; ++i) {
                        var x = toX(ring[i][0])
                        var y = toY(ring[i][1])
                        if (i === 0) ctx.moveTo(x, y)
                        else ctx.lineTo(x, y)
                    }
                    ctx.closePath()
                    ctx.fillStyle = Theme.rgba(Theme.secondaryHighlightColor, 0.12)
                    ctx.fill()
                }
                ctx.beginPath()
                for (var r2 = 0; r2 < data.outline.length; ++r2) {
                    var ring2 = data.outline[r2]
                    if (ring2.length < 3) continue
                    for (var j = 0; j < ring2.length; ++j) {
                        var x2 = toX(ring2[j][0])
                        var y2 = toY(ring2[j][1])
                        if (j === 0) ctx.moveTo(x2, y2)
                        else ctx.lineTo(x2, y2)
                    }
                    ctx.closePath()
                }
                ctx.lineWidth = 1
                ctx.strokeStyle = Theme.rgba(Theme.primaryColor, 0.55)
                ctx.stroke()
            }

            // Major rivers as geographic context only.
            if (data.rivers) {
                ctx.beginPath()
                for (var r3 = 0; r3 < data.rivers.length; ++r3) {
                    var river = data.rivers[r3]
                    var riverLines = river.lines || []
                    for (var rl = 0; rl < riverLines.length; ++rl) {
                        var line = riverLines[rl]
                        if (line.length < 2) continue
                        for (var k = 0; k < line.length; ++k) {
                            var x3 = toX(line[k][0])
                            var y3 = toY(line[k][1])
                            if (k === 0) ctx.moveTo(x3, y3)
                            else ctx.lineTo(x3, y3)
                        }
                    }
                }
                ctx.lineWidth = 1.2
                ctx.strokeStyle = Theme.rgba(Theme.highlightColor, 0.5)
                ctx.stroke()
            }
        }
    }

    Canvas {
        id: markersCanvas
        anchors.fill: parent
        visible: mapView.geometryReady
        onPaint: {
            var start = Date.now()
            var ctx = getContext("2d")
            ctx.reset()
            if (!mapView.geometryReady)
                return
            var scale = mapView.baseScale * mapView.zoom
            if (scale <= 0)
                return
            var markerRadius = Math.min(8.0, 4.0 + (mapView.zoom - 1.0) * 0.8)
            var screenW = width
            var screenH = height
            var margin = markerRadius + 8
            var selected = mapView.selectedStationId

            // Subtle city dots and non-overlapping labels for orientation.
            var placedLabels = []
            if (mapView.cities && mapView.cities.length > 0) {
                var cityFontSize = Math.max(16, Math.round(Theme.fontSizeExtraSmall * 0.85))
                ctx.font = cityFontSize + "px sans-serif"
                ctx.textBaseline = "middle"
                for (var ci = 0; ci < mapView.cities.length; ++ci) {
                    var city = mapView.cities[ci]
                    if (!isFinite(city.latitude) || !isFinite(city.longitude))
                        continue
                    var cwx = mapView.projectLon(city.longitude)
                    var cwy = mapView.projectLat(city.latitude)
                    var csx = screenW / 2 + (cwx - mapView.centerX) * scale
                    var csy = screenH / 2 + (cwy - mapView.centerY) * scale
                    if (csx < 0 || csy < 0 || csx > screenW || csy > screenH)
                        continue
                    ctx.beginPath()
                    ctx.arc(csx, csy, 3.2, 0, Math.PI * 2)
                    ctx.fillStyle = Theme.rgba(Theme.primaryColor, 0.6)
                    ctx.fill()

                    var label = city.name
                    var labelX = csx + 7
                    var labelW = label.length * cityFontSize * 0.56
                    var labelY = csy - cityFontSize * 0.55
                    var labelH = cityFontSize
                    var overlaps = false
                    for (var pi = 0; pi < placedLabels.length; ++pi) {
                        var rect = placedLabels[pi]
                        if (labelX < rect.x + rect.w && labelX + labelW > rect.x
                                && labelY < rect.y + rect.h && labelY + labelH > rect.y) {
                            overlaps = true
                            break
                        }
                    }
                    if (!overlaps && labelX + labelW < screenW - 2) {
                        placedLabels.push({ x: labelX, y: labelY, w: labelW, h: labelH })
                        ctx.fillStyle = Theme.rgba(Theme.primaryColor, 0.72)
                        ctx.fillText(label, labelX, csy)
                    }
                }
            }

            // River names appear at deeper zoom next to the visible river section.
            if (mapView.zoom >= 2.0 && mapView.geometryData
                    && mapView.geometryData.rivers) {
                var riverFontSize = Math.max(14, Math.round(Theme.fontSizeExtraSmall * 0.72))
                ctx.font = "italic " + riverFontSize + "px sans-serif"
                ctx.textBaseline = "middle"
                var riverGroups = mapView.geometryData.rivers
                for (var rg = 0; rg < riverGroups.length; ++rg) {
                    var riverGroup = riverGroups[rg]
                    var riverName = riverGroup.name || ""
                    if (riverName === "")
                        continue
                    var bestPoint = null
                    var bestDist = Number.MAX_VALUE
                    var groupLines = riverGroup.lines || []
                    for (var gli = 0; gli < groupLines.length; ++gli) {
                        var groupLine = groupLines[gli]
                        for (var gi = 0; gi < groupLine.length; ++gi) {
                            var point = groupLine[gi]
                            var pwx = mapView.projectLon(point[0])
                            var pwy = mapView.projectLat(point[1])
                            var psx = screenW / 2 + (pwx - mapView.centerX) * scale
                            var psy = screenH / 2 + (pwy - mapView.centerY) * scale
                            if (psx < 0 || psy < 0 || psx > screenW || psy > screenH)
                                continue
                            var ddx = psx - screenW / 2
                            var ddy = psy - screenH / 2
                            var dist2 = ddx * ddx + ddy * ddy
                            if (dist2 < bestDist) {
                                bestDist = dist2
                                bestPoint = { x: psx, y: psy }
                            }
                        }
                    }
                    if (bestPoint === null)
                        continue
                    var rLabelX = bestPoint.x + 6
                    var rLabelY = bestPoint.y - riverFontSize * 0.55
                    var rLabelW = riverName.length * riverFontSize * 0.52
                    var rLabelH = riverFontSize
                    var rOverlaps = false
                    for (var rpi = 0; rpi < placedLabels.length; ++rpi) {
                        var rRect = placedLabels[rpi]
                        if (rLabelX < rRect.x + rRect.w && rLabelX + rLabelW > rRect.x
                                && rLabelY < rRect.y + rRect.h
                                && rLabelY + rLabelH > rRect.y) {
                            rOverlaps = true
                            break
                        }
                    }
                    if (!rOverlaps && rLabelX + rLabelW < screenW - 2
                            && rLabelY > 2) {
                        placedLabels.push({
                            x: rLabelX,
                            y: rLabelY,
                            w: rLabelW,
                            h: rLabelH
                        })
                        ctx.fillStyle = Theme.rgba(Theme.highlightColor, 0.72)
                        ctx.fillText(riverName, rLabelX, bestPoint.y)
                    }
                }
            }

            var userVisible = mapView.userLocationVisible
                && mapView.isInBounds(mapView.userLatitude, mapView.userLongitude)
            var userScreenX = 0
            var userScreenY = 0
            if (userVisible) {
                var uwx = mapView.projectLon(mapView.userLongitude)
                var uwy = mapView.projectLat(mapView.userLatitude)
                userScreenX = screenW / 2 + (uwx - mapView.centerX) * scale
                userScreenY = screenH / 2 + (uwy - mapView.centerY) * scale
                if (isFinite(mapView.userAccuracyM) && mapView.userAccuracyM >= 0) {
                    var accWorldRadius = (mapView.userAccuracyM / 1000.0) / 111.32
                    var accRadius = Math.max(8.0, Math.min(140.0, accWorldRadius * scale))
                    ctx.beginPath()
                    ctx.arc(userScreenX, userScreenY, accRadius, 0, Math.PI * 2)
                    ctx.fillStyle = "rgba(25, 118, 210, 0.14)"
                    ctx.fill()
                    ctx.lineWidth = 1.2
                    ctx.strokeStyle = "rgba(25, 118, 210, 0.55)"
                    ctx.stroke()
                }
            }

            // Draw non-selected first so the highlighted marker stays on top.
            for (var pass = 0; pass < 2; ++pass) {
                for (var i = 0; i < mapView.stations.length; ++i) {
                    var s = mapView.stations[i]
                    if (!isFinite(s.latitude) || !isFinite(s.longitude))
                        continue
                    var wx = mapView.projectLon(s.longitude)
                    var wy = mapView.projectLat(s.latitude)
                    var sx = screenW / 2 + (wx - mapView.centerX) * scale
                    var sy = screenH / 2 + (wy - mapView.centerY) * scale
                    if (sx < -margin || sy < -margin || sx > screenW + margin || sy > screenH + margin)
                        continue
                    var isSelected = s.id === selected
                    if ((pass === 1) !== isSelected)
                        continue
                    var state = s.markerState || s.trendStatus || "unknown"
                    mapView.drawMarker(ctx, sx, sy, state, markerRadius, isSelected)
                }
            }

            var fallbackMarker = mapView.fallbackSelectedMarker()
            if (fallbackMarker !== null) {
                var fwx = mapView.projectLon(fallbackMarker.longitude)
                var fwy = mapView.projectLat(fallbackMarker.latitude)
                var fsx = screenW / 2 + (fwx - mapView.centerX) * scale
                var fsy = screenH / 2 + (fwy - mapView.centerY) * scale
                if (fsx >= -margin && fsy >= -margin
                        && fsx <= screenW + margin && fsy <= screenH + margin) {
                    mapView.drawMarker(ctx, fsx, fsy, "unknown", markerRadius, true)
                }
            }

            if (userVisible) {
                ctx.save()
                ctx.beginPath()
                ctx.arc(userScreenX, userScreenY, 9.0, 0, Math.PI * 2)
                ctx.fillStyle = "#ffffff"
                ctx.fill()
                ctx.beginPath()
                ctx.arc(userScreenX, userScreenY, 6.0, 0, Math.PI * 2)
                ctx.fillStyle = "#1976d2"
                ctx.fill()
                ctx.lineWidth = 1.5
                ctx.strokeStyle = "#ffffff"
                ctx.stroke()
                ctx.restore()
            }
            var elapsed = Date.now() - start
            if (elapsed > 33)
                console.warn("MapView: marker repaint took " + elapsed + " ms")
        }
    }

    Timer {
        id: markerRepaintTimer
        interval: 16
        repeat: false
        onTriggered: markersCanvas.requestPaint()
    }

    PinchArea {
        anchors.fill: parent
        enabled: mapView.geometryReady
        property double startZoom: 1.0
        property double startCenterX: 0
        property double startCenterY: 0
        property double startPinchX: 0
        property double startPinchY: 0
        onPinchStarted: {
            mapView.lastPinchTime = Date.now()
            startZoom = mapView.zoom
            startCenterX = mapView.centerX
            startCenterY = mapView.centerY
            startPinchX = pinch.center.x
            startPinchY = pinch.center.y
        }
        onPinchUpdated: {
            mapView.lastPinchTime = Date.now()
            var nextZoom = Math.max(mapView.minZoom, Math.min(mapView.maxZoom, startZoom * pinch.scale))
            if (nextZoom <= 0)
                return
            var centerScreenX = mapView.width / 2
            var centerScreenY = mapView.height / 2
            var scale0 = mapView.baseScale * startZoom
            var anchorX = startCenterX + (startPinchX - centerScreenX) / scale0
            var anchorY = startCenterY + (startPinchY - centerScreenY) / scale0
            var scale1 = mapView.baseScale * nextZoom
            mapView.zoom = nextZoom
            mapView.centerX = anchorX - (startPinchX + (pinch.center.x - startPinchX) - centerScreenX) / scale1
            mapView.centerY = anchorY - (startPinchY + (pinch.center.y - startPinchY) - centerScreenY) / scale1
            mapView.clampCenter()
            mapView.scheduleMarkerRepaint()
            mapView.emitViewportChanged()
        }
        onPinchFinished: {
            mapView.lastPinchTime = Date.now()
            markersCanvas.requestPaint()
        }

        MouseArea {
            id: mapMouseArea
            anchors.fill: parent
            enabled: mapView.geometryReady
            preventStealing: true
            property real lastX: 0
            property real lastY: 0
            property real pressX: 0
            property real pressY: 0
            property bool moved: false

            onPressed: {
                lastX = mouse.x
                lastY = mouse.y
                pressX = mouse.x
                pressY = mouse.y
                moved = false
            }
            onPositionChanged: {
                if (!pressed)
                    return
                var dx = mouse.x - lastX
                var dy = mouse.y - lastY
                if (!moved && Math.abs(mouse.x - pressX) + Math.abs(mouse.y - pressY) > 8)
                    moved = true
                if (moved) {
                    mapView.panBy(dx, dy)
                    lastX = mouse.x
                    lastY = mouse.y
                }
            }
            onReleased: {
                if (!moved && Date.now() - mapView.lastPinchTime > 250) {
                    var station = mapView.visibleStationAt(pressX, pressY)
                    if (station)
                        mapView.stationTapped(station.id)
                }
                markersCanvas.requestPaint()
            }
            onCanceled: markersCanvas.requestPaint()
        }
    }
}
