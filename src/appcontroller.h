#ifndef APPCONTROLLER_H
#define APPCONTROLLER_H

#include <QObject>
#include <QSettings>
#include <QVariantList>
#include <QVariantMap>
#include <limits>
#include <memory>
#include <vector>

#include "wasserspiegel_core.h"

class QGeoPositionInfoSource;
class QTimer;

// rust::Box is move-only and has no default constructor, so we hold it in
// a small wrapper. AppController owns it via shared_ptr so in-flight
// QtConcurrent workers keep the old client alive while settings changes
// swap in a new one.
struct ClientHolder
{
    rust::Box<wasserspiegel::CoreClient> box;
};

class AppController : public QObject
{
    Q_OBJECT

    // currently selected station + dashboard values
    Q_PROPERTY(QString stationId READ stationId NOTIFY stationChanged)
    Q_PROPERTY(bool hasStation READ hasStation NOTIFY stationChanged)
    Q_PROPERTY(QString stationName READ stationName NOTIFY stationChanged)
    Q_PROPERTY(QString water READ water NOTIFY stationChanged)
    Q_PROPERTY(double km READ km NOTIFY stationChanged)
    Q_PROPERTY(double currentLevel READ currentLevel NOTIFY stationChanged)
    Q_PROPERTY(QString unit READ unit NOTIFY stationChanged)
    Q_PROPERTY(QString datum READ datum NOTIFY stationChanged)
    Q_PROPERTY(double change1Day READ change1Day NOTIFY stationChanged)
    Q_PROPERTY(double change3Day READ change3Day NOTIFY stationChanged)
    Q_PROPERTY(double change7Day READ change7Day NOTIFY stationChanged)
    Q_PROPERTY(bool fromCache READ fromCache NOTIFY stationChanged)
    Q_PROPERTY(qint64 lastUpdatedMs READ lastUpdatedMs NOTIFY stationChanged)
    Q_PROPERTY(qint64 measuredAtMs READ measuredAtMs NOTIFY stationChanged)
    Q_PROPERTY(QString upstreamStationId READ upstreamStationId NOTIFY stationChanged)
    Q_PROPERTY(QString downstreamStationId READ downstreamStationId NOTIFY stationChanged)

    // network state
    Q_PROPERTY(bool loading READ loading NOTIFY loadingChanged)
    Q_PROPERTY(QString error READ error NOTIFY errorChanged)
    Q_PROPERTY(bool stationMissing READ stationMissing NOTIFY stationMissingChanged)

    // graph series (recomputed when period or data changes)
    Q_PROPERTY(int graphPeriodHours READ graphPeriodHours WRITE setGraphPeriodHours NOTIFY graphSeriesChanged)
    Q_PROPERTY(QVariantList seriesPoints READ seriesPoints NOTIFY graphSeriesChanged)
    Q_PROPERTY(double seriesMin READ seriesMin NOTIFY graphSeriesChanged)
    Q_PROPERTY(double seriesMax READ seriesMax NOTIFY graphSeriesChanged)
    Q_PROPERTY(qint64 seriesStartMs READ seriesStartMs NOTIFY graphSeriesChanged)
    Q_PROPERTY(qint64 seriesEndMs READ seriesEndMs NOTIFY graphSeriesChanged)

    // gauge context, server navigation state, and contextual chart window
    Q_PROPERTY(QVariantList characteristicValues READ characteristicValues NOTIFY characteristicValuesChanged)
    Q_PROPERTY(QVariantMap navigationState READ navigationState NOTIFY navigationStateChanged)
    Q_PROPERTY(QVariantList chartThresholds READ chartThresholds NOTIFY chartWindowChanged)
    Q_PROPERTY(double chartMin READ chartMin NOTIFY chartWindowChanged)
    Q_PROPERTY(double chartMax READ chartMax NOTIFY chartWindowChanged)

    // station search
    Q_PROPERTY(QVariantList searchResults READ searchResults NOTIFY searchResultsChanged)
    Q_PROPERTY(bool stationsLoading READ stationsLoading NOTIFY stationsLoadingChanged)
    Q_PROPERTY(QVariantList recentStations READ recentStations NOTIFY recentStationsChanged)
    Q_PROPERTY(QVariantList quickAccessStations READ quickAccessStations NOTIFY quickAccessChanged)
    Q_PROPERTY(QVariantList favoriteStations READ favoriteStations NOTIFY favoritesChanged)
    Q_PROPERTY(QVariantList favoriteIds READ favoriteIds NOTIFY favoritesChanged)
    Q_PROPERTY(bool legacySelectionPending READ legacySelectionPending NOTIFY legacySelectionPendingChanged)

    // water search (catalog-derived distinct water names)
    Q_PROPERTY(QVariantList waterSearchResults READ waterSearchResults NOTIFY waterSearchResultsChanged)
    Q_PROPERTY(bool waterSearchShowingSuggestions READ waterSearchShowingSuggestions NOTIFY waterSearchResultsChanged)
    Q_PROPERTY(bool waterSearchRefreshing READ waterSearchRefreshing NOTIFY stationsLoadingChanged)
    Q_PROPERTY(QString waterSearchCatalogState READ waterSearchCatalogState NOTIFY waterSearchCatalogChanged)
    Q_PROPERTY(QString waterSearchError READ waterSearchError NOTIFY waterSearchCatalogChanged)

    // map landing overview
    Q_PROPERTY(QVariantList mapStations READ mapStations NOTIFY mapOverviewChanged)
    Q_PROPERTY(bool mapUsingCatalogFallback READ mapUsingCatalogFallback NOTIFY mapOverviewChanged)
    Q_PROPERTY(bool mapLoading READ mapLoading NOTIFY mapLoadingChanged)
    Q_PROPERTY(bool mapFromCache READ mapFromCache NOTIFY mapOverviewChanged)
    Q_PROPERTY(QString mapFreshnessState READ mapFreshnessState NOTIFY mapOverviewChanged)
    Q_PROPERTY(qint64 mapGeneratedAtMs READ mapGeneratedAtMs NOTIFY mapOverviewChanged)
    Q_PROPERTY(qint64 mapFetchedAtMs READ mapFetchedAtMs NOTIFY mapOverviewChanged)
    Q_PROPERTY(QString mapError READ mapError NOTIFY mapErrorChanged)
    Q_PROPERTY(QString mapErrorKind READ mapErrorKind NOTIFY mapErrorChanged)

    // river view overview
    Q_PROPERTY(QString riverRequestedWater READ riverRequestedWater NOTIFY riverChanged)
    Q_PROPERTY(QString riverWater READ riverWater NOTIFY riverChanged)
    Q_PROPERTY(QVariantList riverStations READ riverStations NOTIFY riverChanged)
    Q_PROPERTY(bool riverLoading READ riverLoading NOTIFY riverLoadingChanged)
    Q_PROPERTY(bool riverFromCache READ riverFromCache NOTIFY riverChanged)
    Q_PROPERTY(QString riverFreshnessState READ riverFreshnessState NOTIFY riverChanged)
    Q_PROPERTY(qint64 riverGeneratedAtMs READ riverGeneratedAtMs NOTIFY riverChanged)
    Q_PROPERTY(qint64 riverFetchedAtMs READ riverFetchedAtMs NOTIFY riverChanged)
    Q_PROPERTY(QString riverError READ riverError NOTIFY riverErrorChanged)
    Q_PROPERTY(QString riverErrorKind READ riverErrorKind NOTIFY riverErrorChanged)
    Q_PROPERTY(bool riverHasData READ riverHasData NOTIFY riverChanged)

    // GPS nearby-station lookup (owner-scoped)
    Q_PROPERTY(QString locationOwner READ locationOwner NOTIFY locationOwnerChanged)
    Q_PROPERTY(bool mapLocationLocating READ mapLocationLocating NOTIFY mapLocationChanged)
    Q_PROPERTY(bool mapLocationRefining READ mapLocationRefining NOTIFY mapLocationChanged)
    Q_PROPERTY(bool mapLocationWaitingForMetadata READ mapLocationWaitingForMetadata NOTIFY mapLocationChanged)
    Q_PROPERTY(bool mapLocationUsingRecentHint READ mapLocationUsingRecentHint NOTIFY mapLocationChanged)
    Q_PROPERTY(bool mapLocationHasFix READ mapLocationHasFix NOTIFY mapLocationChanged)
    Q_PROPERTY(QString mapLocationError READ mapLocationError NOTIFY mapLocationChanged)
    Q_PROPERTY(QString mapLocationErrorKind READ mapLocationErrorKind NOTIFY mapLocationChanged)
    Q_PROPERTY(double mapUserLatitude READ mapUserLatitude NOTIFY mapLocationChanged)
    Q_PROPERTY(double mapUserLongitude READ mapUserLongitude NOTIFY mapLocationChanged)
    Q_PROPERTY(double mapUserAccuracyM READ mapUserAccuracyM NOTIFY mapLocationChanged)
    Q_PROPERTY(bool mapUserLocationVisible READ mapUserLocationVisible NOTIFY mapLocationChanged)
    Q_PROPERTY(QVariantList mapNearbyStations READ mapNearbyStations NOTIFY mapLocationChanged)
    Q_PROPERTY(bool pickerLocationLocating READ pickerLocationLocating NOTIFY pickerLocationChanged)
    Q_PROPERTY(bool pickerLocationRefining READ pickerLocationRefining NOTIFY pickerLocationChanged)
    Q_PROPERTY(bool pickerLocationWaitingForMetadata READ pickerLocationWaitingForMetadata NOTIFY pickerLocationChanged)
    Q_PROPERTY(bool pickerLocationUsingRecentHint READ pickerLocationUsingRecentHint NOTIFY pickerLocationChanged)
    Q_PROPERTY(QString pickerLocationError READ pickerLocationError NOTIFY pickerLocationChanged)
    Q_PROPERTY(QString pickerLocationErrorKind READ pickerLocationErrorKind NOTIFY pickerLocationChanged)
    Q_PROPERTY(bool pickerLocationHasFix READ pickerLocationHasFix NOTIFY pickerLocationChanged)
    Q_PROPERTY(double pickerLocationAccuracyM READ pickerLocationAccuracyM NOTIFY pickerLocationChanged)
    Q_PROPERTY(QVariantList pickerNearbyStations READ pickerNearbyStations NOTIFY pickerLocationChanged)

    // settings (QSettings-backed; API URL override only, no token)
    Q_PROPERTY(QString apiBase READ apiBase WRITE setApiBase NOTIFY settingsChanged)
    Q_PROPERTY(bool configured READ configured NOTIFY settingsChanged)

    // set when the configured API URL is invalid - the UI offers Settings
    Q_PROPERTY(bool needsConfig READ needsConfig NOTIFY needsConfigChanged)

public:
    explicit AppController(QObject *parent = nullptr);
    ~AppController() override;

    void initialize();

    Q_INVOKABLE quint64 refresh();
    Q_INVOKABLE bool coverRefreshDue() const;
    Q_INVOKABLE void selectStation(const QString &id, const QString &name, const QString &water);
    Q_INVOKABLE void moveToAdjacentStation(const QString &id);
    Q_INVOKABLE void searchStations(const QString &query);
    Q_INVOKABLE void onWaterSearchOpened();
    Q_INVOKABLE void onWaterSearchActivated();
    Q_INVOKABLE void searchWaters(const QString &query);
    Q_INVOKABLE void reloadWaterSearchCatalog();
    Q_INVOKABLE void applySettings(const QString &apiBase);
    Q_INVOKABLE void testConnection();
    Q_INVOKABLE void reloadStations();
    Q_INVOKABLE void onStationPickerOpened();
    Q_INVOKABLE QString logText() const;
    Q_INVOKABLE void onMapOpened();
    Q_INVOKABLE void onMapActivated();
    Q_INVOKABLE void reloadMapOverview();
    Q_INVOKABLE void openRiverView(const QString &water);
    Q_INVOKABLE void refreshRiverView();
    Q_INVOKABLE QVariantMap findNearestMapStation(double lat, double lon);
    Q_INVOKABLE void setBundledMapStations(const QVariantList &stations);
    Q_INVOKABLE void setBundledStationsLoading();
    Q_INVOKABLE void setBundledStationsUnavailable();
    Q_INVOKABLE void requestNearestStations(const QString &requester);
    Q_INVOKABLE void cancelLocationLookup(const QString &requester);
    Q_INVOKABLE void clearNearbyStations(const QString &requester);
    Q_INVOKABLE bool isFavorite(const QString &id) const;
    Q_INVOKABLE void toggleFavorite(const QString &id, const QString &name, const QString &water);
    Q_INVOKABLE void removeFavorite(const QString &id);
    Q_INVOKABLE bool isGaugeHeightCharacteristic(const QString &shortname,
                                                  const QString &unit) const;

    // property getters
    QString stationId() const { return m_stationId; }
    bool hasStation() const { return !m_stationId.isEmpty(); }
    QString stationName() const { return m_stationName; }
    QString water() const { return m_water; }
    double km() const { return m_km; }
    double currentLevel() const { return m_currentLevel; }
    QString unit() const { return m_unit; }
    QString datum() const { return m_datum; }
    double change1Day() const { return m_change1Day; }
    double change3Day() const { return m_change3Day; }
    double change7Day() const { return m_change7Day; }
    bool fromCache() const { return m_fromCache; }
    qint64 lastUpdatedMs() const { return m_lastUpdatedMs; }
    qint64 measuredAtMs() const { return m_measuredAtMs; }
    QString upstreamStationId() const { return m_upstreamStationId; }
    QString downstreamStationId() const { return m_downstreamStationId; }
    bool loading() const { return m_loading; }
    QString error() const { return m_error; }
    bool stationMissing() const { return m_stationMissing; }
    int graphPeriodHours() const { return m_graphPeriodHours; }
    QVariantList seriesPoints() const { return m_seriesPoints; }
    double seriesMin() const { return m_seriesMin; }
    double seriesMax() const { return m_seriesMax; }
    qint64 seriesStartMs() const { return m_seriesStartMs; }
    qint64 seriesEndMs() const { return m_seriesEndMs; }
    QVariantList characteristicValues() const { return m_characteristicValues; }
    QVariantMap navigationState() const { return m_navigationState; }
    QVariantList chartThresholds() const { return m_chartThresholds; }
    double chartMin() const { return m_chartMin; }
    double chartMax() const { return m_chartMax; }
    QVariantList searchResults() const { return m_searchResults; }
    bool stationsLoading() const { return m_stationsLoading; }
    QVariantList recentStations() const { return m_visibleRecentStations; }
    QVariantList quickAccessStations() const { return m_quickAccessStations; }
    QVariantList favoriteStations() const { return m_visibleFavoriteStations; }
    QVariantList favoriteIds() const { return m_favoriteIds; }
    bool legacySelectionPending() const { return m_legacySelectionPending; }
    QVariantList waterSearchResults() const { return m_waterSearchResults; }
    bool waterSearchShowingSuggestions() const { return m_waterSearchShowingSuggestions; }
    bool waterSearchRefreshing() const { return m_stationsLoading; }
    QString waterSearchCatalogState() const { return m_waterSearchCatalogState; }
    QString waterSearchError() const { return m_waterSearchError; }
    QVariantList mapStations() const { return m_mapStations; }
    bool mapUsingCatalogFallback() const { return m_mapUsingCatalogFallback; }
    bool mapLoading() const { return m_mapLoading; }
    bool mapFromCache() const { return m_mapFromCache; }
    QString mapFreshnessState() const { return m_mapFreshnessState; }
    qint64 mapGeneratedAtMs() const { return m_mapGeneratedAtMs; }
    qint64 mapFetchedAtMs() const { return m_mapFetchedAtMs; }
    QString mapError() const { return m_mapError; }
    QString mapErrorKind() const { return m_mapErrorKind; }
    QString riverRequestedWater() const { return m_riverRequestedWater; }
    QString riverWater() const { return m_riverWater; }
    QVariantList riverStations() const { return m_riverStations; }
    bool riverLoading() const { return m_riverLoading; }
    bool riverFromCache() const { return m_riverFromCache; }
    QString riverFreshnessState() const { return m_riverFreshnessState; }
    qint64 riverGeneratedAtMs() const { return m_riverGeneratedAtMs; }
    qint64 riverFetchedAtMs() const { return m_riverFetchedAtMs; }
    QString riverError() const { return m_riverError; }
    QString riverErrorKind() const { return m_riverErrorKind; }
    bool riverHasData() const { return m_riverHasData; }
    QString locationOwner() const { return m_locationOwner; }
    bool mapLocationLocating() const { return m_mapLocationLocating; }
    bool mapLocationRefining() const { return m_mapLocationRefining; }
    bool mapLocationWaitingForMetadata() const { return m_mapLocationWaitingForMetadata; }
    bool mapLocationUsingRecentHint() const { return m_mapLocationUsingRecentHint; }
    bool mapLocationHasFix() const { return m_mapLocationHasFix; }
    QString mapLocationError() const { return m_mapLocationError; }
    QString mapLocationErrorKind() const { return m_mapLocationErrorKind; }
    double mapUserLatitude() const { return m_mapUserLatitude; }
    double mapUserLongitude() const { return m_mapUserLongitude; }
    double mapUserAccuracyM() const { return m_mapUserAccuracyM; }
    bool mapUserLocationVisible() const { return m_mapLocationHasFix; }
    QVariantList mapNearbyStations() const { return m_mapNearbyStations; }
    bool pickerLocationLocating() const { return m_pickerLocationLocating; }
    bool pickerLocationRefining() const { return m_pickerLocationRefining; }
    bool pickerLocationWaitingForMetadata() const { return m_pickerLocationWaitingForMetadata; }
    bool pickerLocationUsingRecentHint() const { return m_pickerLocationUsingRecentHint; }
    QString pickerLocationError() const { return m_pickerLocationError; }
    QString pickerLocationErrorKind() const { return m_pickerLocationErrorKind; }
    bool pickerLocationHasFix() const { return m_pickerLocationHasFix; }
    double pickerLocationAccuracyM() const { return m_pickerLocationAccuracyM; }
    QVariantList pickerNearbyStations() const { return m_pickerNearbyStations; }
    QString apiBase() const { return m_apiBase; }
    bool configured() const { return !m_apiBase.isEmpty(); }
    bool needsConfig() const { return m_needsConfig; }

    void setGraphPeriodHours(int hours);
    void setApiBase(const QString &value);

signals:
    void stationChanged();
    void loadingChanged();
    void refreshFinished(quint64 token, bool ok);
    void errorChanged();
    void stationMissingChanged();
    void graphSeriesChanged();
    void characteristicValuesChanged();
    void navigationStateChanged();
    void chartWindowChanged();
    void searchResultsChanged();
    void waterSearchResultsChanged();
    void waterSearchCatalogChanged();
    void stationsLoadingChanged();
    void settingsChanged();
    void connectionTested(bool ok, const QString &message);
    void stationListReady();
    void needsConfigChanged();
    void recentStationsChanged();
    void quickAccessChanged();
    void favoritesChanged();
    void legacySelectionPendingChanged();
    void mapOverviewChanged();
    void mapLoadingChanged();
    void mapErrorChanged();
    void riverChanged();
    void riverLoadingChanged();
    void riverErrorChanged();
    void mapLocationChanged();
    void pickerLocationChanged();
    void locationOwnerChanged();

private:
    void populateFromMetrics(const wasserspiegel::FfiStationMetrics &metrics, bool persist);
    void cancelActiveRefresh();
    void loadCachedIntoView(const QString &stationId);
    void recomputeSeries();
    void ensureStationListLoaded(bool force = false);
    bool loadCachedStationList();
    void applyAdoptedStationCatalog(const QString &catalogBase, bool catalogComplete);
    bool stationCacheIsStale() const;
    bool stationCatalogComplete() const;
    QString currentBaseKey() const;
    void setWaterSearchOutcome(const QString &state, const QString &error);
    void recomputeWaterSearchResults();
    void clearWaterSearchResults();
    void resetWaterSearchForClientChange();
    QString migrateSelection(bool catalogLoaded, bool catalogComplete = true);
    void clearSelectionForMissing();
    void clearSelectionForMissingState();
    void resetDisplayValues();
    void rerunSearch();
    void setError(const QString &message, const QString &kind = QString());
    void setNeedsConfig(bool value);
    void setStationMissing(bool value);
    bool findStationMetadata(const QString &id, QString &canonicalId,
                             QString &name, QString &water) const;
    void reconcileStationMetadata(const QString &id, const QString &name,
                                  const QString &water, bool canonical);
    void rememberRecentStation(const QString &id, const QString &name, const QString &water);
    void rebuildQuickAccessStations();
    bool migrateFavorites(bool catalogLoaded, bool catalogComplete = true);
    void setVisibleFavoriteRecords(const QVariantList &records);
    void rebuildFavoriteView();
    void refreshFavoriteAvailability();
    void persistFavorites();
    bool favoriteAvailable(const QString &id) const;
    bool catalogContainsStation(const QString &id) const;
    void setLegacySelectionPending(bool value);
    void loadCachedMapOverview();
    void applyMapOverview(const wasserspiegel::FfiMapOverview &overview, bool fromCache);
    void fetchMapOverview();
    void maybeRefreshMapOverview();
    void rebuildFallbackMapStations();
    void resetMapStateForClientChange();
    void resetLocationState();
    bool refreshMapFreshnessState();
    QVariantList mapStationDataToVariantList(
        const std::vector<wasserspiegel::FfiMapStation> &data) const;
    void clearRiverState();
    void resetRiverStateForClientChange();
    void loadCachedRiverOverview();
    void applyRiverOverview(const wasserspiegel::FfiWaterOverview &overview, bool fromCache);
    void fetchRiverOverview();
    void maybeRefreshRiverOverview();
    bool refreshRiverFreshnessState();
    void releasePositionSource();
    bool startLocationSource(const QString &owner);
    bool locationHintMetadataFallbackAvailable(const QString &owner) const;
    void handleLocationDeadline(quint64 generation);
    void onPositionUpdated(quint64 generation, double latitude, double longitude,
                           double accuracyM, qint64 timestampMs, bool hasAccuracy);
    void onPositionTimeout(quint64 generation);
    void onProviderTimeout(quint64 generation);
    void scheduleLocationProviderRetry(quint64 generation);
    void onPositionError(quint64 generation, int errorCode);
    void applyHintOrStaleFix(double latitude, double longitude, double accuracyM,
                             qint64 timestampMs, bool hasAccuracy);
    void applyFreshFix(double latitude, double longitude, double accuracyM, bool hasAccuracy);
    void setOwnerPosition(const QString &owner, double latitude, double longitude,
                          double accuracyM, bool hasAccuracy);
    bool updateOwnerNearbyResults(const QString &owner, double latitude, double longitude);
    void setOwnerActiveFlags(const QString &owner, bool locating, bool refining,
                             bool waiting, bool usingHint);
    bool ownerUsingRecentHint(const QString &owner) const;
    bool ownerHasResults(const QString &owner) const;
    bool ownerIsBusy(const QString &owner) const;
    void setOwnerErrorFields(const QString &owner, const QString &kind, const QString &message);
    void setLocationError(const QString &owner, const QString &kind, const QString &message);
    void clearLocationError(const QString &owner);
    void clearPendingLocationFix();
    void clearOwnerLocationState(const QString &owner, bool clearResults);
    void emitLocationChanged(const QString &owner);
    std::vector<wasserspiegel::FfiStationSummary> locationCandidateStations() const;
    bool locationMetadataInFlight() const;
    void maybeResolvePendingLocation();
    QVariantList nearbyStationsToVariantList(
        const rust::Vec<wasserspiegel::FfiNearbyStation> &stations) const;
    bool createClientFor(const QString &apiBase,
                         std::shared_ptr<ClientHolder> &out,
                         QString &errorMessage,
                         QString &errorKind);
    bool createClient();
    static QString settingsFilePath();
    QVariantList summariesToVariantList(
        const rust::Vec<wasserspiegel::FfiStationSummary> &list);
    QVariantList recentStationsToVariantList(
        const rust::Vec<wasserspiegel::FfiRecentStation> &list);

    QSettings m_settings;

    std::shared_ptr<ClientHolder> m_client;
    bool m_clientReady = false;
    bool m_hasData = false;

    rust::Vec<wasserspiegel::FfiMeasurementPoint> m_history;
    std::vector<wasserspiegel::FfiCharacteristic> m_characteristics;

    QString m_stationId;
    QString m_stationName;
    QString m_water;
    double m_km = 0.0;
    double m_currentLevel = 0.0;
    QString m_unit = QStringLiteral("cm");
    QString m_datum;
    double m_change1Day = 0.0;
    double m_change3Day = 0.0;
    double m_change7Day = 0.0;
    bool m_fromCache = false;
    qint64 m_lastUpdatedMs = 0;
    qint64 m_measuredAtMs = 0;
    QString m_upstreamStationId;
    QString m_downstreamStationId;

    bool m_loading = false;
    quint64 m_activeRefreshToken = 0;
    QString m_error;

    int m_graphPeriodHours = 72;
    QVariantList m_seriesPoints;
    double m_seriesMin = 0.0;
    double m_seriesMax = 1.0;
    qint64 m_seriesStartMs = 0;
    qint64 m_seriesEndMs = 0;
    QVariantList m_characteristicValues;
    QVariantMap m_navigationState;
    QVariantList m_chartThresholds;
    double m_chartMin = 0.0;
    double m_chartMax = 1.0;

    QVariantList m_searchResults;
    QString m_lastSearchQuery;
    bool m_stationsLoading = false;
    quint64 m_stationListGeneration = 0;
    std::vector<wasserspiegel::FfiStationSummary> m_stationList;
    qint64 m_stationListFetchedAtMs = 0;

    QVariantList m_waterSearchResults;
    bool m_waterSearchShowingSuggestions = true;
    QString m_waterSearchQuery;
    quint64 m_waterSearchSeed = 0;
    QString m_waterSearchCatalogState = QStringLiteral("loading");
    QString m_waterSearchError;
    QString m_waterSearchCatalogBase;

    // persisted recent list (may still contain legacy UUIDs until resolved)
    // and the display list with unresolved legacy entries hidden.
    QVariantList m_recentStations;
    QVariantList m_visibleRecentStations;
    QVariantList m_quickAccessStations;
    QVariantList m_suggestedQuickAccess;
    QVariantList m_favoriteStations;
    QVariantList m_visibleFavoriteRecords;
    QVariantList m_visibleFavoriteStations;
    QVariantList m_favoriteIds;
    bool m_networkCatalogAuthoritative = false;

    std::vector<wasserspiegel::FfiMapStation> m_mapStationData;
    std::vector<wasserspiegel::FfiMapStation> m_bundledMapStationData;
    QVariantList m_mapStations;
    bool m_mapHasOverview = false;
    bool m_mapUsingCatalogFallback = false;
    bool m_mapLoading = false;
    bool m_mapFromCache = false;
    bool m_mapRefreshFailed = false;
    QString m_mapFreshnessState = QStringLiteral("stale");
    qint64 m_mapGeneratedAtMs = 0;
    qint64 m_mapFetchedAtMs = 0;
    QString m_mapError;
    QString m_mapErrorKind;
    quint64 m_mapRequestGeneration = 0;

    std::vector<wasserspiegel::FfiMapStation> m_riverStationData;
    QVariantList m_riverStations;
    QString m_riverRequestedWater;
    QString m_riverWater;
    bool m_riverHasData = false;
    bool m_riverLoading = false;
    bool m_riverFromCache = false;
    bool m_riverRefreshFailed = false;
    QString m_riverFreshnessState = QStringLiteral("stale");
    qint64 m_riverGeneratedAtMs = 0;
    qint64 m_riverFetchedAtMs = 0;
    QString m_riverError;
    QString m_riverErrorKind;
    quint64 m_riverRequestGeneration = 0;

    // GPS nearby-station lookup state (owner-scoped results)
    QGeoPositionInfoSource *m_positionSource = nullptr;
    QTimer *m_locationDeadlineTimer = nullptr;
    QString m_locationOwner;
    quint64 m_locationRequestGeneration = 0;
    quint64 m_locationDeadlineGeneration = 0;
    qint64 m_locationRequestStartedMs = 0;
    qint64 m_locationAttemptStartedMs = 0;
    bool m_locationProviderRetryPending = false;
    bool m_locationAutoRetryUsed = false;
    bool m_locationPendingProviderError = false;
    qint64 m_locationLastHintTimestampMs = 0;
    bool m_locationPendingMetadata = false;
    double m_locationPendingLatitude = std::numeric_limits<double>::quiet_NaN();
    double m_locationPendingLongitude = std::numeric_limits<double>::quiet_NaN();
    bool m_bundledStationsLoading = false;
    bool m_catalogStationsSettled = false;

    bool m_mapLocationLocating = false;
    bool m_mapLocationRefining = false;
    bool m_mapLocationWaitingForMetadata = false;
    bool m_mapLocationUsingRecentHint = false;
    bool m_mapLocationHasFix = false;
    QString m_mapLocationError;
    QString m_mapLocationErrorKind;
    double m_mapUserLatitude = std::numeric_limits<double>::quiet_NaN();
    double m_mapUserLongitude = std::numeric_limits<double>::quiet_NaN();
    double m_mapUserAccuracyM = -1.0;
    QVariantList m_mapNearbyStations;

    bool m_pickerLocationLocating = false;
    bool m_pickerLocationRefining = false;
    bool m_pickerLocationWaitingForMetadata = false;
    bool m_pickerLocationUsingRecentHint = false;
    bool m_pickerLocationHasFix = false;
    double m_pickerLocationAccuracyM = -1.0;
    QString m_pickerLocationError;
    QString m_pickerLocationErrorKind;
    QVariantList m_pickerNearbyStations;

    // Candidate URL from applySettings awaiting a successful connection test.
    QString m_pendingApiBase;
    bool m_hasPendingSettings = false;

    QString m_apiBase;
    bool m_needsConfig = false;
    bool m_stationMissing = false;
    bool m_legacySelectionPending = false;

    quint64 m_requestGeneration = 0;
};

// Installs the Qt message handler that captures qDebug/qWarning output
// (including QML errors) into the in-memory ring buffer exposed via
// AppController::logText().
void wsInstallMessageHandler();

#endif // APPCONTROLLER_H
