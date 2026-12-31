import QtQuick 2.0
import Sailfish.Silica 1.0
import Nemo.KeepAlive 1.2

CoverBackground {
    id: cover

    property var wakeRefreshToken: 0
    readonly property bool coverRefreshEligible: status === Cover.Active
        && appController.hasStation
        && appController.configured
        && !appController.needsConfig
        && !appController.legacySelectionPending

    function isRefreshEligible() {
        return status === Cover.Active
            && appController.hasStation
            && appController.configured
            && !appController.needsConfig
            && !appController.legacySelectionPending
    }

    function finishOrphanedWakeIfNeeded() {
        if (coverRefreshEligible && coverRefreshJob.enabled
                && coverRefreshJob.running && wakeRefreshToken === 0)
            coverRefreshJob.finished()
    }

    function refreshOnActivation() {
        finishOrphanedWakeIfNeeded()
        if (!isRefreshEligible() || appController.loading || !appController.coverRefreshDue())
            return
        appController.refresh()
    }

    onStatusChanged: {
        if (status === Cover.Active)
            refreshOnActivation()
    }

    onCoverRefreshEligibleChanged: {
        if (coverRefreshEligible)
            finishOrphanedWakeIfNeeded()
    }

    Component.onCompleted: {
        if (status === Cover.Active)
            refreshOnActivation()
    }

    BackgroundJob {
        id: coverRefreshJob
        frequency: BackgroundJob.FifteenMinutes
        triggeredOnEnable: false
        enabled: cover.coverRefreshEligible
        onEnabledChanged: {
            if (enabled)
                cover.finishOrphanedWakeIfNeeded()
        }
        onTriggered: {
            if (!cover.isRefreshEligible() || appController.loading
                    || !appController.coverRefreshDue()) {
                cover.wakeRefreshToken = 0
                finished()
                return
            }
            var token = appController.refresh()
            if (!token) {
                cover.wakeRefreshToken = 0
                finished()
                return
            }
            cover.wakeRefreshToken = token
        }
    }

    Connections {
        target: appController
        onRefreshFinished: {
            if (cover.wakeRefreshToken !== 0 && token === cover.wakeRefreshToken) {
                cover.wakeRefreshToken = 0
                if (coverRefreshJob.enabled && coverRefreshJob.running)
                    coverRefreshJob.finished()
            }
        }
    }

    Column {
        anchors.centerIn: parent
        width: parent.width - Theme.paddingMedium * 2
        spacing: Theme.paddingSmall

        Label {
            text: appController.hasStation ? appController.stationName : qsTr("Wasserspiegel")
            font.pixelSize: Theme.fontSizeMedium
            color: Theme.highlightColor
            anchors.horizontalCenter: parent.horizontalCenter
            truncationMode: TruncationMode.Fade
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
        }

        Label {
            text: appController.hasStation ? appController.water : ""
            font.pixelSize: Theme.fontSizeExtraSmall
            color: Theme.secondaryColor
            anchors.horizontalCenter: parent.horizontalCenter
        }

        Separator {
            width: parent.width
            color: Theme.primaryColor
            horizontalAlignment: Qt.AlignHCenter
        }

        Label {
            text: {
                if (!appController.hasStation || isNaN(appController.currentLevel))
                    return "–"
                var text = Math.round(appController.currentLevel)
                        + " " + (appController.unit || "cm")
                if (appController.datum === "normalnull")
                    text += " " + qsTr("above NN")
                return text
            }
            font.pixelSize: Theme.fontSizeHuge
            font.bold: true
            anchors.horizontalCenter: parent.horizontalCenter
        }

        Label {
            text: {
                if (!appController.hasStation || isNaN(appController.change1Day))
                    return ""
                var v = appController.change1Day
                return (v > 0 ? "+" : "") + v.toFixed(1) + " cm (24h)"
            }
            font.pixelSize: Theme.fontSizeExtraSmall
            color: {
                if (!appController.hasStation || isNaN(appController.change1Day))
                    return Theme.secondaryColor
                return appController.change1Day > 0 ? "#4caf50" : "#f44336"
            }
            anchors.horizontalCenter: parent.horizontalCenter
        }

        Label {
            text: appController.fromCache ? qsTr("offline") : ""
            font.pixelSize: Theme.fontSizeTiny
            color: Theme.secondaryColor
            anchors.horizontalCenter: parent.horizontalCenter
        }
    }

    CoverActionList {
        id: coverAction

        CoverAction {
            iconSource: "image://theme/icon-s-sync"
            onTriggered: appController.refresh()
        }
    }
}
