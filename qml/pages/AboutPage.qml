import QtQuick 2.0
import Sailfish.Silica 1.0

Page {
    id: page

    SilicaFlickable {
        anchors.fill: parent
        contentHeight: content.height + Theme.paddingLarge

        Column {
            id: content
            width: parent.width
            spacing: Theme.paddingMedium

            PageHeader {
                title: qsTr("About")
            }

            Label {
                width: parent.width - 2 * Theme.horizontalPageMargin
                x: Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                font.pixelSize: Theme.fontSizeSmall
                color: Theme.primaryColor
                text: qsTr("Wasserspiegel shows current water levels from the German PEGELONLINE service. Open the map to find rivers and stations, browse measurement stations, follow water level trends (24 h / 3 d / 7 d), star favorite stations for quick map access, and keep your favourite station on the home screen cover.")
            }

            SectionHeader {
                text: qsTr("Version")
            }

            DetailItem {
                label: qsTr("Version")
                value: "0.11.0"
            }

            SectionHeader {
                text: qsTr("Location privacy")
            }

            Label {
                width: parent.width - 2 * Theme.horizontalPageMargin
                x: Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                font.pixelSize: Theme.fontSizeSmall
                color: Theme.secondaryColor
                text: qsTr("Wasserspiegel requests your location only when you tap the GPS button, keeps it in memory for that lookup, and does not save, log, or send raw coordinates. Sailfish Positioning may keep its own last-fix cache outside the app.")
            }

            SectionHeader {
                text: qsTr("Links")
            }

            BackgroundItem {
                width: parent.width
                onClicked: Qt.openUrlExternally("https://github.com/timgluz/wasserspiegel-sailfish")

                Label {
                    anchors {
                        left: parent.left
                        leftMargin: Theme.horizontalPageMargin
                        verticalCenter: parent.verticalCenter
                    }
                    text: qsTr("Source code (GitHub)")
                    color: Theme.highlightColor
                    font.pixelSize: Theme.fontSizeSmall
                }
            }

            BackgroundItem {
                width: parent.width
                onClicked: Qt.openUrlExternally("https://www.pegelonline.wsv.de")

                Label {
                    anchors {
                        left: parent.left
                        leftMargin: Theme.horizontalPageMargin
                        verticalCenter: parent.verticalCenter
                    }
                    text: qsTr("Data source: PEGELONLINE")
                    color: Theme.highlightColor
                    font.pixelSize: Theme.fontSizeSmall
                }
            }

            BackgroundItem {
                width: parent.width
                onClicked: Qt.openUrlExternally("https://www.naturalearthdata.com/")

                Label {
                    anchors {
                        left: parent.left
                        leftMargin: Theme.horizontalPageMargin
                        verticalCenter: parent.verticalCenter
                    }
                    text: qsTr("Map data: Natural Earth (public domain), © OpenStreetMap contributors (ODbL)")
                    color: Theme.highlightColor
                    font.pixelSize: Theme.fontSizeSmall
                }
            }

            BackgroundItem {
                width: parent.width
                onClicked: Qt.openUrlExternally("https://github.com/timgluz/wasserspiegel")

                Label {
                    anchors {
                        left: parent.left
                        leftMargin: Theme.horizontalPageMargin
                        verticalCenter: parent.verticalCenter
                    }
                    text: qsTr("TRMNL dashboard version")
                    color: Theme.highlightColor
                    font.pixelSize: Theme.fontSizeSmall
                }
            }

            SectionHeader {
                text: qsTr("Changelog")
            }

            Label {
                width: parent.width - 2 * Theme.horizontalPageMargin
                x: Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                font.pixelSize: Theme.fontSizeSmall
                color: Theme.secondaryColor
                text: "0.11.0\n" +
                      qsTr("  - Search water from the map menu to open River view for any catalog river\n") +
                      qsTr("  - Favorite-first suggested waters and live Unicode-aware filtering\n") +
                      qsTr("  - Offline cached catalog support and preserved map/search state on Back\n") +
                      qsTr("  - River view skips negative-km stations without a current reading\n\n") +
                      "0.10.0\n" +
                      qsTr("  - River view with stations ordered from origin to mouth\n") +
                      qsTr("  - Open River view from the map station preview and station dashboard\n") +
                      qsTr("  - River status tally, offline cache, and header refresh button\n\n") +
                      "0.9.0\n" +
                      qsTr("  - Automatic 15-minute cover refresh while the cover is active\n") +
                      qsTr("  - Stale cover activation refreshes immediately and failures keep the last reading\n") +
                      qsTr("  - Safer validated summary/cache commits and Sailfish KeepAlive packaging\n\n") +
                      "0.8.0\n" +
                      qsTr("  - Move upstream/downstream along the same river from the station dashboard\n") +
                      qsTr("  - Icon-only arrow buttons with offline cached navigation and endpoint/old-server handling\n") +
                      qsTr("  - Normal selection updates saved station, recents, favorites, quick access, and cover\n\n") +
                      "0.7.0\n" +
                      qsTr("  - Station gauge context: split hero, contextual threshold chart, vertical gauge staff\n") +
                      qsTr("  - Grouped reference values with timespans, valid-from dates, and occurrences\n") +
                      qsTr("  - Server navigation states with cached/historical labeling\n") +
                      qsTr("  - Inline legend and abbreviations with info button and German translations\n\n") +
                      "0.6.0\n" +
                      qsTr("  - Favorite stations with star toggles on dashboard, map preview, and picker\n") +
                      qsTr("  - Favorites page with remove, open, and locate actions\n") +
                      qsTr("  - Favorite stations in quick access with offline and migration support\n") +
                      qsTr("  - Modern Sailfish-style app icon\n") +
                      qsTr("  - Reliable GPS lookup progress/timeout handling and map menu fixes\n\n") +
                      "0.5.0\n" +
                      qsTr("  - Explicit one-shot GPS nearby stations on the map and picker\n") +
                      qsTr("  - Top-3 results with distance, accuracy, cancel, and retry guidance\n") +
                      qsTr("  - Recent-location hint, 15 s deadline, and no raw coordinate persistence\n\n") +
                      "0.4.0\n" +
                      qsTr("  - Map landing page with offline Germany/river map and station trends\n") +
                      qsTr("  - Map overview with reference/90-day range statuses and nearest station\n") +
                      qsTr("  - Quick access to recent stations and cached offline map data\n") +
                      qsTr("  - Graceful timeout, error and catalog fallback handling\n\n") +
                      "0.3.0\n" +
                      qsTr("  - Migrated to the new api.wasserspiegel.info service\n") +
                      qsTr("  - No API token needed - optional API URL in Settings\n") +
                      qsTr("  - Automatic migration of saved stations to new IDs\n") +
                      qsTr("  - Improved offline cache and legacy cache cleanup\n") +
                      qsTr("  - Fixed live graph refresh and settings persistence\n") +
                      qsTr("  - Fixed station search focus while typing\n\n") +
                      "0.2.0\n" +
                      qsTr("  - Recent stations on the picker\n") +
                      qsTr("  - Find nearest station via GPS\n") +
                      qsTr("  - Logs page\n") +
                      qsTr("  - About page\n\n") +
                      "0.1.0\n" +
                      qsTr("  - Initial release")
            }
        }
    }
}
