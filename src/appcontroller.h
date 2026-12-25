#ifndef APPCONTROLLER_H
#define APPCONTROLLER_H

#include <QObject>
#include <QSettings>
#include <QVariantList>
#include <memory>
#include <vector>

#include "wasserspiegel_core.h"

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
    Q_PROPERTY(double change1Day READ change1Day NOTIFY stationChanged)
    Q_PROPERTY(double change3Day READ change3Day NOTIFY stationChanged)
    Q_PROPERTY(double change7Day READ change7Day NOTIFY stationChanged)
    Q_PROPERTY(bool fromCache READ fromCache NOTIFY stationChanged)
    Q_PROPERTY(qint64 lastUpdatedMs READ lastUpdatedMs NOTIFY stationChanged)
    Q_PROPERTY(qint64 measuredAtMs READ measuredAtMs NOTIFY stationChanged)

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

    // station search
    Q_PROPERTY(QVariantList searchResults READ searchResults NOTIFY searchResultsChanged)
    Q_PROPERTY(bool stationsLoading READ stationsLoading NOTIFY stationsLoadingChanged)
    Q_PROPERTY(QVariantList recentStations READ recentStations NOTIFY recentStationsChanged)
    Q_PROPERTY(QVariantList quickAccessStations READ quickAccessStations NOTIFY quickAccessChanged)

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

    // settings (QSettings-backed; API URL override only, no token)
    Q_PROPERTY(QString apiBase READ apiBase WRITE setApiBase NOTIFY settingsChanged)
    Q_PROPERTY(bool configured READ configured NOTIFY settingsChanged)

    // set when the configured API URL is invalid - the UI offers Settings
    Q_PROPERTY(bool needsConfig READ needsConfig NOTIFY needsConfigChanged)

public:
    explicit AppController(QObject *parent = nullptr);
    ~AppController() override;

    void initialize();

    Q_INVOKABLE void refresh();
    Q_INVOKABLE void selectStation(const QString &id, const QString &name, const QString &water);
    Q_INVOKABLE void searchStations(const QString &query);
    Q_INVOKABLE void applySettings(const QString &apiBase);
    Q_INVOKABLE void testConnection();
    Q_INVOKABLE void reloadStations();
    Q_INVOKABLE void onStationPickerOpened();
    Q_INVOKABLE QString logText() const;
    Q_INVOKABLE void findNearestStation(double lat, double lon);
    Q_INVOKABLE void onMapOpened();
    Q_INVOKABLE void onMapActivated();
    Q_INVOKABLE void reloadMapOverview();
    Q_INVOKABLE QVariantMap findNearestMapStation(double lat, double lon);
    Q_INVOKABLE void setBundledMapStations(const QVariantList &stations);

    // property getters
    QString stationId() const { return m_stationId; }
    bool hasStation() const { return !m_stationId.isEmpty(); }
    QString stationName() const { return m_stationName; }
    QString water() const { return m_water; }
    double km() const { return m_km; }
    double currentLevel() const { return m_currentLevel; }
    QString unit() const { return m_unit; }
    double change1Day() const { return m_change1Day; }
    double change3Day() const { return m_change3Day; }
    double change7Day() const { return m_change7Day; }
    bool fromCache() const { return m_fromCache; }
    qint64 lastUpdatedMs() const { return m_lastUpdatedMs; }
    qint64 measuredAtMs() const { return m_measuredAtMs; }
    bool loading() const { return m_loading; }
    QString error() const { return m_error; }
    bool stationMissing() const { return m_stationMissing; }
    int graphPeriodHours() const { return m_graphPeriodHours; }
    QVariantList seriesPoints() const { return m_seriesPoints; }
    double seriesMin() const { return m_seriesMin; }
    double seriesMax() const { return m_seriesMax; }
    qint64 seriesStartMs() const { return m_seriesStartMs; }
    qint64 seriesEndMs() const { return m_seriesEndMs; }
    QVariantList searchResults() const { return m_searchResults; }
    bool stationsLoading() const { return m_stationsLoading; }
    QVariantList recentStations() const { return m_visibleRecentStations; }
    QVariantList quickAccessStations() const { return m_quickAccessStations; }
    QVariantList mapStations() const { return m_mapStations; }
    bool mapUsingCatalogFallback() const { return m_mapUsingCatalogFallback; }
    bool mapLoading() const { return m_mapLoading; }
    bool mapFromCache() const { return m_mapFromCache; }
    QString mapFreshnessState() const { return m_mapFreshnessState; }
    qint64 mapGeneratedAtMs() const { return m_mapGeneratedAtMs; }
    qint64 mapFetchedAtMs() const { return m_mapFetchedAtMs; }
    QString mapError() const { return m_mapError; }
    QString mapErrorKind() const { return m_mapErrorKind; }
    QString apiBase() const { return m_apiBase; }
    bool configured() const { return !m_apiBase.isEmpty(); }
    bool needsConfig() const { return m_needsConfig; }

    void setGraphPeriodHours(int hours);
    void setApiBase(const QString &value);

signals:
    void stationChanged();
    void loadingChanged();
    void errorChanged();
    void stationMissingChanged();
    void graphSeriesChanged();
    void searchResultsChanged();
    void stationsLoadingChanged();
    void settingsChanged();
    void connectionTested(bool ok, const QString &message);
    void stationListReady();
    void needsConfigChanged();
    void recentStationsChanged();
    void quickAccessChanged();
    void mapOverviewChanged();
    void mapLoadingChanged();
    void mapErrorChanged();
    void nearestStationFound();

private:
    void populateFromMetrics(const wasserspiegel::FfiStationMetrics &metrics, bool persist);
    void loadCachedIntoView(const QString &stationId);
    void recomputeSeries();
    void ensureStationListLoaded(bool force = false);
    bool loadCachedStationList();
    QString migrateSelection(bool catalogLoaded);
    void clearSelectionForMissing();
    void resetDisplayValues();
    void rerunSearch();
    void setError(const QString &message, const QString &kind = QString());
    void setNeedsConfig(bool value);
    void setStationMissing(bool value);
    void doFindNearest(double lat, double lon);
    void rememberRecentStation(const QString &id, const QString &name, const QString &water);
    void rebuildQuickAccessStations();
    void loadCachedMapOverview();
    void applyMapOverview(const wasserspiegel::FfiMapOverview &overview, bool fromCache);
    void fetchMapOverview();
    void maybeRefreshMapOverview();
    void rebuildFallbackMapStations();
    void resetMapStateForClientChange();
    bool refreshMapFreshnessState();
    QVariantList mapStationDataToVariantList() const;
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

    QString m_stationId;
    QString m_stationName;
    QString m_water;
    double m_km = 0.0;
    double m_currentLevel = 0.0;
    QString m_unit = QStringLiteral("cm");
    double m_change1Day = 0.0;
    double m_change3Day = 0.0;
    double m_change7Day = 0.0;
    bool m_fromCache = false;
    qint64 m_lastUpdatedMs = 0;
    qint64 m_measuredAtMs = 0;

    bool m_loading = false;
    QString m_error;

    int m_graphPeriodHours = 72;
    QVariantList m_seriesPoints;
    double m_seriesMin = 0.0;
    double m_seriesMax = 1.0;
    qint64 m_seriesStartMs = 0;
    qint64 m_seriesEndMs = 0;

    QVariantList m_searchResults;
    QString m_lastSearchQuery;
    bool m_stationsLoading = false;
    quint64 m_stationListGeneration = 0;
    std::vector<wasserspiegel::FfiStationSummary> m_stationList;
    qint64 m_stationListFetchedAtMs = 0;

    // persisted recent list (may still contain legacy UUIDs until resolved)
    // and the display list with unresolved legacy entries hidden.
    QVariantList m_recentStations;
    QVariantList m_visibleRecentStations;
    QVariantList m_quickAccessStations;
    QVariantList m_suggestedQuickAccess;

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

    double m_pendingLat = 0.0;
    double m_pendingLon = 0.0;
    bool m_pendingNearest = false;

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
