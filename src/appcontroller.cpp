#include "appcontroller.h"

#include <QDateTime>
#include <QDebug>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QGeoCoordinate>
#include <QGeoPositionInfo>
#include <QGeoPositionInfoSource>
#include <QList>
#include <QMutex>
#include <QMutexLocker>
#include <QPointer>
#include <QSet>
#include <QStandardPaths>
#include <QTextStream>
#include <QtConcurrent>
#include <QTimer>

#include <algorithm>
#include <cerrno>
#include <cmath>
#include <cstdio>
#include <limits>
#include <random>
#include <stdexcept>
#include <string>

#include <fcntl.h>
#include <sys/stat.h>
#include <unistd.h>

#ifndef WASSERSPIEGEL_DEFAULT_API_BASE
#define WASSERSPIEGEL_DEFAULT_API_BASE ""
#endif

namespace {

const char kFallbackApiBase[] = "https://api.wasserspiegel.info";
const qint64 kStationCacheMaxAgeMs = 24LL * 60 * 60 * 1000;
const qint64 kCoverRefreshIntervalMs = 15LL * 60 * 1000;
const int kLocationTimeoutMs = 15000;
const int kLocationProviderRetryDelayMs = 500;

QString defaultApiBase()
{
    const QString compiled = QString::fromUtf8(WASSERSPIEGEL_DEFAULT_API_BASE).trimmed();
    return compiled.isEmpty() ? QString::fromUtf8(kFallbackApiBase) : compiled;
}

QString rustString(const rust::String &s)
{
    return QString::fromUtf8(s.data(), static_cast<int>(s.size()));
}

template <typename T, typename C>
rust::Slice<const T> constSlice(const C &c)
{
    return rust::Slice<const T>(c);
}

QString rustErrorKind(const rust::Error &e)
{
    const std::string msg(e.what());
    return rustString(wasserspiegel::error_kind(msg));
}

QString rustErrorMessage(const rust::Error &e)
{
    const std::string msg(e.what());
    return rustString(wasserspiegel::error_message(msg));
}

bool validCoordinate(double lat, double lon)
{
    return std::isfinite(lat) && std::isfinite(lon)
        && lat >= -90.0 && lat <= 90.0
        && lon >= -180.0 && lon <= 180.0;
}

bool validAccuracy(double accuracyM)
{
    return std::isfinite(accuracyM) && accuracyM >= 0.0;
}

QString cacheDir()
{
    QString base = QStandardPaths::writableLocation(QStandardPaths::AppDataLocation);
    if (base.isEmpty())
        base = QStandardPaths::writableLocation(QStandardPaths::HomeLocation)
               + QStringLiteral("/.cache/harbour-wasserspiegel");
    return base + QStringLiteral("/cache");
}

QString normalizedNavigationState(const rust::String &state)
{
    const QString value = rustString(state).trimmed().toLower();
    if (value == QStringLiteral("low") || value == QStringLiteral("normal")
        || value == QStringLiteral("high"))
        return value;
    return QStringLiteral("unknown");
}

QVariantMap unknownNavigationStateMap()
{
    QVariantMap map;
    map.insert(QStringLiteral("stateMnwMhw"), QStringLiteral("unknown"));
    map.insert(QStringLiteral("stateNswHsw"), QStringLiteral("unknown"));
    return map;
}

QVariantList characteristicsToVariantList(
    const std::vector<wasserspiegel::FfiCharacteristic> &characteristics)
{
    QVariantList out;
    out.reserve(static_cast<int>(characteristics.size()));
    for (const auto &c : characteristics) {
        QVariantMap item;
        item.insert(QStringLiteral("shortname"), rustString(c.shortname));
        item.insert(QStringLiteral("longname"), rustString(c.longname));
        item.insert(QStringLiteral("unit"), rustString(c.unit));
        item.insert(QStringLiteral("value"), c.value);
        QVariantList occurrences;
        occurrences.reserve(static_cast<int>(c.occurrences.size()));
        for (const auto &occurrence : c.occurrences)
            occurrences.append(rustString(occurrence));
        item.insert(QStringLiteral("occurrences"), occurrences);
        item.insert(QStringLiteral("timespanStart"), rustString(c.timespan_start));
        item.insert(QStringLiteral("timespanEnd"), rustString(c.timespan_end));
        item.insert(QStringLiteral("validFrom"), rustString(c.valid_from));
        out.append(item);
    }
    return out;
}

QVariantList sanitizedFavoriteList(const QVariant &value)
{
    QVariantList out;
    if (value.type() != QVariant::List)
        return out;
    QSet<QString> seen;
    const QVariantList raw = value.toList();
    for (const QVariant &v : raw) {
        if (v.type() != QVariant::Map)
            continue;
        const QVariantMap m = v.toMap();
        const QString id = m.value(QStringLiteral("id")).toString().trimmed();
        if (id.isEmpty()
            || !wasserspiegel::is_valid_station_id(id.toStdString()))
            continue;
        const QString key = id.toLower();
        if (seen.contains(key))
            continue;
        seen.insert(key);
        QVariantMap item;
        item.insert(QStringLiteral("id"), id);
        item.insert(QStringLiteral("name"), m.value(QStringLiteral("name")).toString());
        item.insert(QStringLiteral("water"), m.value(QStringLiteral("water")).toString());
        out.append(item);
    }
    return out;
}

// ---- in-memory log ring buffer (shown on the Logs page) ----

QMutex g_logMutex;
QStringList g_logLines;
const int g_maxLogLines = 400;

QString logLevelName(QtMsgType type)
{
    switch (type) {
    case QtDebugMsg: return QStringLiteral("D");
    case QtWarningMsg: return QStringLiteral("W");
    case QtCriticalMsg: return QStringLiteral("C");
    case QtFatalMsg: return QStringLiteral("F");
    case QtInfoMsg: return QStringLiteral("I");
    }
    return QStringLiteral("?");
}

// Raw POSIX log file (immune to QFile/sandbox interactions). Primary target
// is the app's cache location (persistent under sailjail when the desktop
// OrganizationName matches the runtime org).
int logFd()
{
    static int fd = -1;
    if (fd >= 0)
        return fd;

    QStringList candidates;
    candidates << QStandardPaths::writableLocation(QStandardPaths::CacheLocation)
                      + QStringLiteral("/debug.log");
    const QByteArray runtime = qgetenv("XDG_RUNTIME_DIR");
    if (!runtime.isEmpty())
        candidates << QString::fromUtf8(runtime) + QStringLiteral("/wasserspiegel-debug.log");
    candidates << QStringLiteral("/tmp/wasserspiegel-debug.log");

    for (const QString &p : candidates) {
        const QByteArray dir = QFileInfo(p).absolutePath().toUtf8();
        ::mkdir(dir.constData(), 0755);
        fd = ::open(p.toUtf8().constData(), O_WRONLY | O_CREAT | O_APPEND, 0644);
        if (fd >= 0)
            return fd;
    }
    return -1;
}

void writeBestEffort(int fd, const QByteArray &line)
{
    const char *data = line.constData();
    int remaining = line.size();
    while (remaining > 0) {
        const ssize_t written = ::write(fd, data, static_cast<size_t>(remaining));
        if (written > 0) {
            data += written;
            remaining -= static_cast<int>(written);
        } else if (written < 0 && errno == EINTR) {
            continue;
        } else {
            break;
        }
    }
}

void wsMessageHandler(QtMsgType type, const QMessageLogContext &ctx, const QString &msg)
{
    Q_UNUSED(ctx);
    const QByteArray line = QDateTime::currentDateTime().toString(QStringLiteral("HH:mm:ss.zzz")).toUtf8()
        + ' ' + logLevelName(type).toUtf8()
        + ' ' + msg.toUtf8() + '\n';

    writeBestEffort(2, line);
    const int fd = logFd();
    if (fd >= 0)
        writeBestEffort(fd, line);

    {
        QMutexLocker lock(&g_logMutex);
        g_logLines.append(QString::fromUtf8(line));
        while (g_logLines.size() > g_maxLogLines)
            g_logLines.removeFirst();
    }
}

} // namespace

void wsInstallMessageHandler()
{
    qInstallMessageHandler(wsMessageHandler);
}

QString AppController::settingsFilePath()
{
    QString dir = QStandardPaths::writableLocation(QStandardPaths::AppConfigLocation);
    if (dir.isEmpty())
        dir = QDir::homePath() + QStringLiteral("/.config/harbour-wasserspiegel");
    QDir().mkpath(dir);
    return QDir(dir).filePath(QStringLiteral("settings.ini"));
}

AppController::AppController(QObject *parent)
    : QObject(parent)
    , m_settings(settingsFilePath(), QSettings::IniFormat)
    , m_navigationState(unknownNavigationStateMap())
{
    m_locationDeadlineTimer = new QTimer(this);
    m_locationDeadlineTimer->setSingleShot(true);
    connect(m_locationDeadlineTimer, &QTimer::timeout, this, [this]() {
        handleLocationDeadline(m_locationDeadlineGeneration);
    });
}

AppController::~AppController()
{
    releasePositionSource();
}

void AppController::initialize()
{
    // Legacy Spin-era settings are ignored and removed.
    m_settings.remove(QStringLiteral("api/base"));
    m_settings.remove(QStringLiteral("api/token"));

    const QString fallbackBase = defaultApiBase();
    m_apiBase = fallbackBase;

    QString startupError;
    QString startupKind;
    bool haveClient = false;

    const QString storedOverride = m_settings.value(QStringLiteral("api/url")).toString().trimmed();
    if (!storedOverride.isEmpty() && storedOverride != fallbackBase) {
        std::shared_ptr<ClientHolder> candidate;
        QString err;
        QString kind;
        if (createClientFor(storedOverride, candidate, err, kind)) {
            m_client = candidate;
            m_clientReady = true;
            m_apiBase = storedOverride;
            haveClient = true;
        } else {
            m_settings.remove(QStringLiteral("api/url"));
            startupError = tr("Saved API URL was invalid (%1). Using the default API URL.").arg(err);
            startupKind = kind;
        }
    } else if (!storedOverride.isEmpty()) {
        // Override equal to the compiled default is not persisted.
        m_settings.remove(QStringLiteral("api/url"));
    }

    if (!haveClient) {
        std::shared_ptr<ClientHolder> candidate;
        QString err;
        QString kind;
        if (createClientFor(fallbackBase, candidate, err, kind)) {
            m_client = candidate;
            m_clientReady = true;
            m_apiBase = fallbackBase;
        } else {
            m_clientReady = false;
            startupError = err;
            startupKind = kind;
        }
    }

    m_graphPeriodHours = m_settings.value(QStringLiteral("graph/periodHours"), 72).toInt();

    m_stationId = m_settings.value(QStringLiteral("station/id")).toString();
    m_stationName = m_settings.value(QStringLiteral("station/name")).toString();
    m_water = m_settings.value(QStringLiteral("station/water")).toString();
    m_recentStations = m_settings.value(QStringLiteral("stations/recent")).toList();
    m_visibleRecentStations = m_recentStations;
    m_favoriteStations = sanitizedFavoriteList(
        m_settings.value(QStringLiteral("stations/favorites")));

    const bool catalogLoaded = loadCachedStationList();
    const bool catalogComplete = catalogLoaded && !stationCacheIsStale();

    if (!m_stationId.isEmpty()) {
        const QString state = migrateSelection(catalogLoaded, catalogComplete);
        if (state == QStringLiteral("pending")) {
            resetDisplayValues();
            emit stationChanged();
            emit graphSeriesChanged();
            emit characteristicValuesChanged();
            emit navigationStateChanged();
            emit chartWindowChanged();
            ensureStationListLoaded();
        } else if (state == QStringLiteral("unresolved")) {
            // migrateSelection already cleared selection and reset display values
        } else {
            loadCachedIntoView(m_stationId);
            refresh();
        }
    } else {
        migrateSelection(catalogLoaded, catalogComplete);
        resetDisplayValues();
        emit graphSeriesChanged();
        emit characteristicValuesChanged();
        emit navigationStateChanged();
        emit chartWindowChanged();
    }

    const bool favoritesPending = migrateFavorites(catalogLoaded, catalogComplete);
    if (favoritesPending)
        ensureStationListLoaded();

    if (!startupError.isEmpty())
        setError(startupError, startupKind);
    else
        setNeedsConfig(!m_clientReady);

    emit settingsChanged();
    emit stationChanged();
    rebuildQuickAccessStations();
}

bool AppController::createClientFor(const QString &apiBase,
                                    std::shared_ptr<ClientHolder> &out,
                                    QString &errorMessage,
                                    QString &errorKind)
{
    try {
        auto box = wasserspiegel::new_client(apiBase.toStdString(), cacheDir().toStdString());
        out = std::make_shared<ClientHolder>(ClientHolder{ std::move(box) });
        return true;
    } catch (const rust::Error &e) {
        errorMessage = rustErrorMessage(e);
        errorKind = rustErrorKind(e);
        return false;
    } catch (const std::exception &e) {
        errorMessage = QString::fromUtf8(e.what());
        errorKind = QStringLiteral("unknown");
        return false;
    }
}

bool AppController::createClient()
{
    if (m_apiBase.isEmpty()) {
        m_clientReady = false;
        setNeedsConfig(true);
        return false;
    }
    std::shared_ptr<ClientHolder> next;
    QString err;
    QString kind;
    if (!createClientFor(m_apiBase, next, err, kind)) {
        m_clientReady = false;
        setError(tr("API configuration invalid: %1").arg(err), kind);
        setNeedsConfig(true);
        return false;
    }
    m_client = next;
    m_clientReady = true;
    return true;
}

// ---- refresh / selection ----

quint64 AppController::refresh()
{
    if (m_stationId.isEmpty() || !m_clientReady || m_legacySelectionPending || m_loading)
        return 0;

    const quint64 token = ++m_requestGeneration;
    m_activeRefreshToken = token;
    m_loading = true;
    emit loadingChanged();

    const QString id = m_stationId;
    const auto clientHolder = m_client;

    const QPointer<AppController> guard(this);
    QtConcurrent::run([clientHolder, id, guard, token]() {
        auto *client = &*clientHolder->box;
        std::shared_ptr<wasserspiegel::FfiStationMetrics> metrics;
        QString error;
        QString kind;
        try {
            metrics = std::make_shared<wasserspiegel::FfiStationMetrics>(
                client->fetch_station(id.toStdString()));
        } catch (const rust::Error &e) {
            error = rustErrorMessage(e);
            kind = rustErrorKind(e);
        } catch (const std::exception &e) {
            error = QString::fromUtf8(e.what());
            kind = QStringLiteral("unknown");
        }

        if (guard.isNull())
            return;
        QTimer::singleShot(0, guard, [guard, metrics, error, kind, token, clientHolder, id]() {
            if (token != guard->m_requestGeneration
                || token != guard->m_activeRefreshToken
                || guard->m_stationId != id
                || guard->m_client != clientHolder)
                return;
            guard->m_activeRefreshToken = 0;
            bool ok = false;
            if (metrics) {
                guard->setError(QString());
                guard->setNeedsConfig(false);
                guard->setStationMissing(false);
                guard->populateFromMetrics(*metrics, true);
                clientHolder->box->store_cached_station(*metrics, token);
                ok = true;
            } else if (kind == QStringLiteral("station_not_found")) {
                guard->clearSelectionForMissingState();
            } else {
                guard->setError(error, kind);
                // fall back to cache if we have nothing on screen
                if (!guard->m_hasData && !guard->m_legacySelectionPending)
                    guard->loadCachedIntoView(id);
            }
            if (guard->m_loading) {
                guard->m_loading = false;
                emit guard->loadingChanged();
            }
            emit guard->refreshFinished(token, ok);
        });
    });
    return token;
}

bool AppController::coverRefreshDue() const
{
    return wasserspiegel::cover_refresh_due(
        m_lastUpdatedMs, QDateTime::currentMSecsSinceEpoch(), kCoverRefreshIntervalMs);
}

void AppController::cancelActiveRefresh()
{
    const quint64 token = m_activeRefreshToken;
    m_activeRefreshToken = 0;
    if (m_loading) {
        m_loading = false;
        emit loadingChanged();
    }
    if (token != 0)
        emit refreshFinished(token, false);
}

void AppController::resetDisplayValues()
{
    const double nan = std::numeric_limits<double>::quiet_NaN();
    m_km = nan;
    m_currentLevel = nan;
    m_unit = QStringLiteral("cm");
    m_datum.clear();
    m_change1Day = nan;
    m_change3Day = nan;
    m_change7Day = nan;
    m_fromCache = false;
    m_lastUpdatedMs = 0;
    m_measuredAtMs = 0;
    m_upstreamStationId.clear();
    m_downstreamStationId.clear();
    m_history.clear();
    m_seriesPoints.clear();
    m_seriesMin = 0.0;
    m_seriesMax = 1.0;
    m_seriesStartMs = 0;
    m_seriesEndMs = 0;
    m_characteristics.clear();
    m_characteristicValues.clear();
    m_navigationState = unknownNavigationStateMap();
    m_chartThresholds.clear();
    m_chartMin = 0.0;
    m_chartMax = 1.0;
    m_hasData = false;
}

void AppController::selectStation(const QString &id, const QString &name, const QString &water)
{
    if (id.isEmpty())
        return;

    ++m_requestGeneration;
    cancelActiveRefresh();
    setStationMissing(false);

    m_stationId = id;
    m_stationName = name;
    m_water = water;
    setLegacySelectionPending(false);
    resetDisplayValues();

    m_settings.setValue(QStringLiteral("station/id"), id);
    m_settings.setValue(QStringLiteral("station/name"), name);
    m_settings.setValue(QStringLiteral("station/water"), water);
    m_settings.sync();

    rememberRecentStation(id, name, water);

    emit stationChanged();
    emit graphSeriesChanged();
    emit characteristicValuesChanged();
    emit navigationStateChanged();
    emit chartWindowChanged();

    if (wasserspiegel::is_legacy_station_id(id.toStdString())) {
        setLegacySelectionPending(true);
        if (!m_stationList.empty()) {
            const QString state = migrateSelection(true, stationCatalogComplete());
            if (state == QStringLiteral("resolved") && !m_stationId.isEmpty()) {
                loadCachedIntoView(m_stationId);
                refresh();
            }
        } else {
            ensureStationListLoaded();
        }
        return;
    }

    loadCachedIntoView(id);
    refresh();
}

bool AppController::findStationMetadata(const QString &id, QString &canonicalId,
                                        QString &name, QString &water) const
{
    auto matches = [&id](const QString &candidateId) {
        return !candidateId.isEmpty()
            && candidateId.compare(id, Qt::CaseInsensitive) == 0;
    };
    rust::Vec<wasserspiegel::FfiRecentStation> authoritative;
    rust::Vec<wasserspiegel::FfiRecentStation> hints;
    auto pushRecord = [](rust::Vec<wasserspiegel::FfiRecentStation> &out,
                         const QString &recordId, const QString &recordName,
                         const QString &recordWater) {
        wasserspiegel::FfiRecentStation record;
        record.id = recordId.toStdString();
        record.name = recordName.toStdString();
        record.water = recordWater.toStdString();
        out.push_back(record);
    };
    for (const auto &s : m_stationList) {
        const QString candidateId = rustString(s.id);
        if (matches(candidateId))
            pushRecord(authoritative, candidateId, rustString(s.name), rustString(s.water));
    }
    for (const auto &s : m_mapStationData) {
        const QString candidateId = rustString(s.id);
        if (matches(candidateId))
            pushRecord(authoritative, candidateId, rustString(s.name), rustString(s.water));
    }
    for (const auto &s : m_bundledMapStationData) {
        const QString candidateId = rustString(s.id);
        if (matches(candidateId))
            pushRecord(authoritative, candidateId, rustString(s.name), rustString(s.water));
    }
    auto scanHints = [&](const QVariantList &list) {
        for (const QVariant &v : list) {
            const QVariantMap m = v.toMap();
            const QString candidateId = m.value(QStringLiteral("id")).toString();
            if (matches(candidateId)) {
                pushRecord(hints, candidateId,
                           m.value(QStringLiteral("name")).toString(),
                           m.value(QStringLiteral("water")).toString());
            }
        }
    };
    scanHints(m_recentStations);
    scanHints(m_favoriteStations);
    scanHints(m_visibleFavoriteRecords);

    const auto resolved = wasserspiegel::resolve_station_metadata(
        id.toStdString(),
        constSlice<wasserspiegel::FfiRecentStation>(authoritative),
        constSlice<wasserspiegel::FfiRecentStation>(hints));
    if (resolved.empty())
        return false;
    canonicalId = rustString(resolved[0].id);
    name = rustString(resolved[0].name);
    water = rustString(resolved[0].water);
    return true;
}

void AppController::reconcileStationMetadata(const QString &id, const QString &name,
                                             const QString &water, bool canonical)
{
    if (id.isEmpty() || (name.trimmed().isEmpty() && water.trimmed().isEmpty()))
        return;

    bool settingsChanged = false;
    const QString storedId = m_settings.value(QStringLiteral("station/id")).toString();
    if (!storedId.isEmpty() && storedId.compare(id, Qt::CaseInsensitive) == 0) {
        QString storedName = m_settings.value(QStringLiteral("station/name")).toString();
        QString storedWater = m_settings.value(QStringLiteral("station/water")).toString();
        if (storedId != id) {
            m_settings.setValue(QStringLiteral("station/id"), id);
            settingsChanged = true;
        }
        if (!name.trimmed().isEmpty()
            && (canonical || storedName.trimmed().isEmpty())
            && storedName != name) {
            m_settings.setValue(QStringLiteral("station/name"), name);
            settingsChanged = true;
        }
        if (!water.trimmed().isEmpty()
            && (canonical || storedWater.trimmed().isEmpty())
            && storedWater != water) {
            m_settings.setValue(QStringLiteral("station/water"), water);
            settingsChanged = true;
        }
    }

    bool recentsChanged = false;
    QVariantList updated;
    updated.reserve(m_recentStations.size());
    for (const QVariant &v : m_recentStations) {
        QVariantMap entry = v.toMap();
        const QString entryId = entry.value(QStringLiteral("id")).toString();
        if (entryId.compare(id, Qt::CaseInsensitive) == 0) {
            const QString entryName = entry.value(QStringLiteral("name")).toString();
            const QString entryWater = entry.value(QStringLiteral("water")).toString();
            if (entryId != id) {
                entry.insert(QStringLiteral("id"), id);
                recentsChanged = true;
            }
            if (!name.trimmed().isEmpty()
                && (canonical || entryName.trimmed().isEmpty())
                && entryName != name) {
                entry.insert(QStringLiteral("name"), name);
                recentsChanged = true;
            }
            if (!water.trimmed().isEmpty()
                && (canonical || entryWater.trimmed().isEmpty())
                && entryWater != water) {
                entry.insert(QStringLiteral("water"), water);
                recentsChanged = true;
            }
        }
        updated.append(entry);
    }

    if (settingsChanged)
        m_settings.sync();
    if (recentsChanged) {
        m_recentStations = updated;
        QVariantList visible;
        for (const QVariant &v : updated) {
            const QString entryId =
                v.toMap().value(QStringLiteral("id")).toString();
            if (!wasserspiegel::is_legacy_station_id(entryId.toStdString()))
                visible.append(v);
        }
        m_visibleRecentStations = visible;
        m_settings.setValue(QStringLiteral("stations/recent"), m_recentStations);
        m_settings.sync();
        emit recentStationsChanged();
        rebuildQuickAccessStations();
    }
}

void AppController::moveToAdjacentStation(const QString &id)
{
    if (id.isEmpty() || m_loading || m_legacySelectionPending)
        return;
    const QString target = id.trimmed();
    if (target.isEmpty()
        || target.compare(m_stationId, Qt::CaseInsensitive) == 0
        || wasserspiegel::is_legacy_station_id(target.toStdString())
        || !wasserspiegel::is_valid_station_id(target.toStdString()))
        return;

    const bool matchesUpstream = !m_upstreamStationId.isEmpty()
        && target.compare(m_upstreamStationId, Qt::CaseInsensitive) == 0;
    const bool matchesDownstream = !m_downstreamStationId.isEmpty()
        && target.compare(m_downstreamStationId, Qt::CaseInsensitive) == 0;
    if (!matchesUpstream && !matchesDownstream)
        return;

    QString canonicalId = target;
    QString name;
    QString water;
    findStationMetadata(target, canonicalId, name, water);
    selectStation(canonicalId, name, water);
}

void AppController::clearSelectionForMissing()
{
    ++m_requestGeneration;
    cancelActiveRefresh();
    clearSelectionForMissingState();
}

void AppController::clearSelectionForMissingState()
{
    m_settings.remove(QStringLiteral("station/id"));
    m_settings.remove(QStringLiteral("station/name"));
    m_settings.remove(QStringLiteral("station/water"));
    m_settings.sync();
    m_stationId.clear();
    m_stationName.clear();
    m_water.clear();
    setLegacySelectionPending(false);
    resetDisplayValues();
    rebuildQuickAccessStations();
    setStationMissing(true);
    setError(QString());
    emit stationChanged();
    emit graphSeriesChanged();
    emit characteristicValuesChanged();
    emit navigationStateChanged();
    emit chartWindowChanged();
}

void AppController::loadCachedIntoView(const QString &stationId)
{
    if (!m_clientReady || stationId.isEmpty() || m_legacySelectionPending)
        return;
    try {
        const auto metrics = m_client->box->load_cached_station(stationId.toStdString());
        populateFromMetrics(metrics, false);
    } catch (const rust::Error &) {
        // no cache yet - nothing to do
    }
}

void AppController::populateFromMetrics(const wasserspiegel::FfiStationMetrics &m, bool persist)
{
    m_stationId = rustString(m.station_id);
    m_stationName = rustString(m.station_name);
    m_water = rustString(m.water);
    m_km = m.km;
    m_currentLevel = m.current_level;
    m_unit = rustString(m.unit);
    m_datum = rustString(m.datum);
    m_change1Day = m.change_1day;
    m_change3Day = m.change_3day;
    m_change7Day = m.change_7day;
    m_fromCache = m.from_cache;
    m_lastUpdatedMs = m.fetched_at_ms;
    m_measuredAtMs = m.measured_at_ms;
    setStationMissing(false);

    m_history = m.history; // deep copy into our own rust::Vec
    m_characteristics.assign(m.characteristics.begin(), m.characteristics.end());
    m_characteristicValues = characteristicsToVariantList(m_characteristics);
    m_navigationState = unknownNavigationStateMap();
    m_navigationState.insert(QStringLiteral("stateMnwMhw"),
                             normalizedNavigationState(m.navigation_state.state_mnw_mhw));
    m_navigationState.insert(QStringLiteral("stateNswHsw"),
                             normalizedNavigationState(m.navigation_state.state_nsw_hsw));
    m_upstreamStationId = rustString(m.upstream_same_water_station_id).trimmed();
    m_downstreamStationId = rustString(m.downstream_same_water_station_id).trimmed();
    m_hasData = true;

    // Fresh network data is canonical and may rewrite saved/recents metadata;
    // cached data only fills missing labels without overwriting known values.
    reconcileStationMetadata(m_stationId, m_stationName, m_water, persist);

    recomputeSeries();
    emit characteristicValuesChanged();
    emit navigationStateChanged();
    emit chartWindowChanged();
    emit graphSeriesChanged();
    rebuildQuickAccessStations();
    emit stationChanged();
}

// ---- graph series ----

void AppController::setGraphPeriodHours(int hours)
{
    if (hours < 1)
        hours = 1;
    if (hours == m_graphPeriodHours)
        return;
    m_graphPeriodHours = hours;
    m_settings.setValue(QStringLiteral("graph/periodHours"), hours);
    recomputeSeries();
    emit chartWindowChanged();
    emit graphSeriesChanged();
}

void AppController::recomputeSeries()
{
    m_seriesPoints.clear();
    m_seriesMin = 0.0;
    m_seriesMax = 1.0;
    m_seriesStartMs = 0;
    m_seriesEndMs = 0;
    m_chartThresholds.clear();
    m_chartMin = 0.0;
    m_chartMax = 1.0;

    if (m_history.empty()) {
        return;
    }

    const auto sliced = wasserspiegel::slice_series(
        constSlice<wasserspiegel::FfiMeasurementPoint>(m_history),
        m_graphPeriodHours, 200);
    if (sliced.empty()) {
        return;
    }

    const auto range = wasserspiegel::series_range(
        constSlice<wasserspiegel::FfiMeasurementPoint>(sliced));
    m_seriesMin = range.min;
    m_seriesMax = range.max;

    const qint64 t0 = sliced.front().timestamp_ms;
    const qint64 t1 = sliced.back().timestamp_ms;
    const double span = qMax<qint64>(t1 - t0, 1);
    m_seriesStartMs = t0;
    m_seriesEndMs = t1;

    for (const auto &p : sliced) {
        QVariantMap point;
        point.insert(QStringLiteral("x"), (p.timestamp_ms - t0) / span);
        point.insert(QStringLiteral("y"), p.value);
        m_seriesPoints.append(point);
    }

    m_chartMin = m_seriesMin;
    m_chartMax = m_seriesMax;
    const auto chart = wasserspiegel::station_chart_window(
        constSlice<wasserspiegel::FfiMeasurementPoint>(sliced),
        m_seriesMin, m_seriesMax, m_unit.toStdString(),
        constSlice<wasserspiegel::FfiCharacteristic>(m_characteristics));
    if (chart.has_window) {
        m_chartMin = chart.min;
        m_chartMax = chart.max;
        for (const auto &threshold : chart.thresholds) {
            QVariantMap item;
            item.insert(QStringLiteral("shortname"), rustString(threshold.shortname));
            item.insert(QStringLiteral("value"), threshold.value);
            m_chartThresholds.append(item);
        }
    }
}

// ---- station list, search, and legacy selection migration ----

QString AppController::currentBaseKey() const
{
    if (!m_clientReady || !m_client)
        return QString();
    try {
        return rustString(m_client->box->api_base());
    } catch (const rust::Error &) {
        return QString();
    }
}

bool AppController::stationCacheIsStale() const
{
    if (m_stationListFetchedAtMs <= 0)
        return false;
    const qint64 now = QDateTime::currentMSecsSinceEpoch();
    return (now - m_stationListFetchedAtMs) > kStationCacheMaxAgeMs;
}

bool AppController::stationCatalogComplete() const
{
    return !m_stationList.empty()
        && (m_networkCatalogAuthoritative || !stationCacheIsStale());
}

void AppController::setWaterSearchOutcome(const QString &state, const QString &error)
{
    const bool changed = m_waterSearchCatalogState != state
        || m_waterSearchError != error;
    m_waterSearchCatalogState = state;
    m_waterSearchError = error;
    if (changed)
        emit waterSearchCatalogChanged();
}

void AppController::recomputeWaterSearchResults()
{
    QVariantList out;
    rust::Vec<wasserspiegel::FfiRecentStation> favorites;
    for (const QVariant &v : m_favoriteStations) {
        const QVariantMap m = v.toMap();
        wasserspiegel::FfiRecentStation favorite;
        favorite.id = m.value(QStringLiteral("id")).toString().toStdString();
        favorite.name = m.value(QStringLiteral("name")).toString().toStdString();
        favorite.water = m.value(QStringLiteral("water")).toString().toStdString();
        favorites.push_back(favorite);
    }
    const auto result = wasserspiegel::search_waters(
        constSlice<wasserspiegel::FfiStationSummary>(m_stationList),
        constSlice<wasserspiegel::FfiRecentStation>(favorites),
        m_waterSearchQuery.toStdString(),
        m_waterSearchSeed,
        5);
    out.reserve(static_cast<int>(result.results.size()));
    for (const auto &water : result.results)
        out.append(rustString(water));
    if (out != m_waterSearchResults
        || result.suggestions != m_waterSearchShowingSuggestions) {
        m_waterSearchResults = out;
        m_waterSearchShowingSuggestions = result.suggestions;
        emit waterSearchResultsChanged();
    }
}

void AppController::clearWaterSearchResults()
{
    if (!m_waterSearchResults.isEmpty()) {
        m_waterSearchResults.clear();
        emit waterSearchResultsChanged();
    }
}

void AppController::resetWaterSearchForClientChange()
{
    m_waterSearchCatalogBase.clear();
    setWaterSearchOutcome(QStringLiteral("loading"), QString());
    clearWaterSearchResults();
}

bool AppController::loadCachedStationList()
{
    if (!m_clientReady)
        return false;
    try {
        const auto meta = m_client->box->load_cached_stations_meta();
        m_stationList.assign(meta.stations.begin(), meta.stations.end());
        m_stationListFetchedAtMs = meta.fetched_at_ms;
        m_catalogStationsSettled = true;
        m_waterSearchCatalogBase = currentBaseKey();
        setWaterSearchOutcome(QStringLiteral("ready"), QString());
        recomputeWaterSearchResults();
        maybeResolvePendingLocation();
        return true;
    } catch (const rust::Error &) {
        return false;
    }
}

void AppController::applyAdoptedStationCatalog(const QString &catalogBase,
                                               bool catalogComplete)
{
    const bool wasPending = m_legacySelectionPending;
    const QString state = migrateSelection(true, catalogComplete);
    if (wasPending && state == QStringLiteral("resolved") && !m_stationId.isEmpty()) {
        loadCachedIntoView(m_stationId);
        refresh();
    }
    migrateFavorites(true, catalogComplete);
    maybeResolvePendingLocation();
    if (!m_mapHasOverview
        && (m_mapUsingCatalogFallback || m_mapRefreshFailed))
        rebuildFallbackMapStations();
    rerunSearch();
    m_waterSearchCatalogBase = catalogBase;
    setWaterSearchOutcome(QStringLiteral("ready"), QString());
    recomputeWaterSearchResults();
}

QVariantList AppController::recentStationsToVariantList(
    const rust::Vec<wasserspiegel::FfiRecentStation> &list)
{
    QVariantList out;
    out.reserve(static_cast<int>(list.size()));
    for (const auto &r : list) {
        QVariantMap item;
        item.insert(QStringLiteral("id"), rustString(r.id));
        item.insert(QStringLiteral("name"), rustString(r.name));
        item.insert(QStringLiteral("water"), rustString(r.water));
        out.append(item);
    }
    return out;
}

QString AppController::migrateSelection(bool catalogLoaded, bool catalogComplete)
{
    rust::Vec<wasserspiegel::FfiRecentStation> recents;
    for (const QVariant &v : m_recentStations) {
        const QVariantMap m = v.toMap();
        wasserspiegel::FfiRecentStation r;
        r.id = m.value(QStringLiteral("id")).toString().toStdString();
        r.name = m.value(QStringLiteral("name")).toString().toStdString();
        r.water = m.value(QStringLiteral("water")).toString().toStdString();
        recents.push_back(r);
    }

    const auto result = wasserspiegel::migrate_station_selection(
        m_stationId.toStdString(),
        constSlice<wasserspiegel::FfiRecentStation>(recents),
        constSlice<wasserspiegel::FfiStationSummary>(m_stationList),
        catalogLoaded,
        catalogComplete);

    const QString state = rustString(result.state);
    m_visibleRecentStations = recentStationsToVariantList(result.recents);
    const QVariantList persistedRecents =
        recentStationsToVariantList(result.persisted_recents);
    if (catalogLoaded && persistedRecents != m_recentStations) {
        m_recentStations = persistedRecents;
        m_settings.setValue(QStringLiteral("stations/recent"), m_recentStations);
        m_settings.sync();
    }
    emit recentStationsChanged();

    if (state == QStringLiteral("pending")) {
        setLegacySelectionPending(true);
    } else if (state == QStringLiteral("unresolved")) {
        clearSelectionForMissing();
    } else {
        setLegacySelectionPending(false);
        if (!result.resolved_station.empty()) {
            const auto &s = result.resolved_station.at(0);
            m_stationId = rustString(s.id);
            m_stationName = rustString(s.name);
            m_water = rustString(s.water);
            m_settings.setValue(QStringLiteral("station/id"), m_stationId);
            m_settings.setValue(QStringLiteral("station/name"), m_stationName);
            m_settings.setValue(QStringLiteral("station/water"), m_water);
            m_settings.sync();
            setStationMissing(false);
        }
    }

    rebuildQuickAccessStations();
    return state;
}

void AppController::setLegacySelectionPending(bool value)
{
    if (m_legacySelectionPending == value)
        return;
    m_legacySelectionPending = value;
    emit legacySelectionPendingChanged();
}

bool AppController::catalogContainsStation(const QString &id) const
{
    for (const auto &s : m_stationList) {
        if (rustString(s.id).compare(id, Qt::CaseInsensitive) == 0)
            return true;
    }
    return false;
}

bool AppController::favoriteAvailable(const QString &id) const
{
    if (!m_networkCatalogAuthoritative || m_stationList.empty())
        return true;
    return catalogContainsStation(id);
}

void AppController::persistFavorites()
{
    m_settings.setValue(QStringLiteral("stations/favorites"), m_favoriteStations);
    m_settings.sync();
}

void AppController::rebuildFavoriteView()
{
    QVariantList view;
    QVariantList ids;
    for (const QVariant &v : m_visibleFavoriteRecords) {
        const QVariantMap m = v.toMap();
        const QString id = m.value(QStringLiteral("id")).toString();
        if (id.isEmpty())
            continue;
        QVariantMap item = m;
        item.insert(QStringLiteral("available"), favoriteAvailable(id));
        view.append(item);
        ids.append(id.toLower());
    }
    const bool changed = view != m_visibleFavoriteStations || ids != m_favoriteIds;
    m_visibleFavoriteStations = view;
    m_favoriteIds = ids;
    if (changed)
        emit favoritesChanged();
    rebuildQuickAccessStations();
}

void AppController::setVisibleFavoriteRecords(const QVariantList &records)
{
    m_visibleFavoriteRecords = records;
    rebuildFavoriteView();
}

void AppController::refreshFavoriteAvailability()
{
    rebuildFavoriteView();
}

bool AppController::migrateFavorites(bool catalogLoaded, bool catalogComplete)
{
    rust::Vec<wasserspiegel::FfiRecentStation> favorites;
    for (const QVariant &v : m_favoriteStations) {
        const QVariantMap m = v.toMap();
        wasserspiegel::FfiRecentStation f;
        f.id = m.value(QStringLiteral("id")).toString().toStdString();
        f.name = m.value(QStringLiteral("name")).toString().toStdString();
        f.water = m.value(QStringLiteral("water")).toString().toStdString();
        favorites.push_back(f);
    }
    const auto result = wasserspiegel::migrate_favorites(
        constSlice<wasserspiegel::FfiRecentStation>(favorites),
        constSlice<wasserspiegel::FfiStationSummary>(m_stationList),
        catalogLoaded,
        catalogComplete);
    const QVariantList records = recentStationsToVariantList(result.favorites);
    const QVariantList persistedFavorites =
        recentStationsToVariantList(result.persisted_favorites);
    if (catalogLoaded && persistedFavorites != m_favoriteStations) {
        m_favoriteStations = persistedFavorites;
        persistFavorites();
    }
    setVisibleFavoriteRecords(records);
    return result.has_pending_legacy;
}

bool AppController::isFavorite(const QString &id) const
{
    if (id.isEmpty())
        return false;
    for (const QVariant &v : m_visibleFavoriteStations) {
        const QVariantMap m = v.toMap();
        if (m.value(QStringLiteral("id")).toString().compare(id, Qt::CaseInsensitive) == 0)
            return true;
    }
    return false;
}

void AppController::removeFavorite(const QString &id)
{
    if (id.isEmpty())
        return;
    auto removeFrom = [&id](QVariantList &list) {
        QVariantList kept;
        for (const QVariant &v : list) {
            const QString entryId = v.toMap().value(QStringLiteral("id")).toString();
            if (entryId.compare(id, Qt::CaseInsensitive) != 0)
                kept.append(v);
        }
        list = kept;
    };
    const QVariantList beforeStored = m_favoriteStations;
    const QVariantList beforeVisible = m_visibleFavoriteRecords;
    removeFrom(m_favoriteStations);
    removeFrom(m_visibleFavoriteRecords);
    if (m_favoriteStations == beforeStored && m_visibleFavoriteRecords == beforeVisible)
        return;
    persistFavorites();
    rebuildFavoriteView();
}

void AppController::toggleFavorite(const QString &id, const QString &name, const QString &water)
{
    if (id.isEmpty())
        return;
    QString targetId = id;
    QString targetName = name;
    QString targetWater = water;
    if (wasserspiegel::is_legacy_station_id(targetId.toStdString())) {
        if (m_stationList.empty())
            return;
        const auto resolved = wasserspiegel::resolve_legacy_station_id(
            targetId.toStdString(),
            constSlice<wasserspiegel::FfiStationSummary>(m_stationList),
            true);
        if (resolved.empty())
            return;
        const auto &station = resolved.at(0);
        targetId = rustString(station.id);
        targetName = rustString(station.name);
        targetWater = rustString(station.water);
    }
    if (isFavorite(targetId)) {
        removeFavorite(targetId);
        return;
    }
    QVariantMap entry;
    entry.insert(QStringLiteral("id"), targetId);
    entry.insert(QStringLiteral("name"), targetName);
    entry.insert(QStringLiteral("water"), targetWater);
    m_favoriteStations.prepend(entry);
    m_visibleFavoriteRecords.prepend(entry);
    persistFavorites();
    rebuildFavoriteView();
}

void AppController::rerunSearch()
{
    const QString q = m_lastSearchQuery.trimmed();
    if (q.size() < 2)
        return;
    if (m_stationList.empty())
        return;
    const auto filtered = wasserspiegel::filter_stations(
        constSlice<wasserspiegel::FfiStationSummary>(m_stationList),
        q.toStdString(), 50);
    m_searchResults = summariesToVariantList(filtered);
    emit searchResultsChanged();
}

void AppController::searchStations(const QString &query)
{
    const QString q = query.trimmed();
    m_lastSearchQuery = q;
    if (q.size() < 2) {
        m_searchResults.clear();
        emit searchResultsChanged();
        return;
    }

    if (!m_stationList.empty()) {
        rerunSearch();
        return;
    }

    ensureStationListLoaded();
}

void AppController::onStationPickerOpened()
{
    ensureStationListLoaded();
}

void AppController::reloadStations()
{
    ensureStationListLoaded(true);
}

void AppController::onWaterSearchOpened()
{
    std::random_device random;
    m_waterSearchSeed = (static_cast<quint64>(random()) << 32)
        ^ static_cast<quint64>(random())
        ^ static_cast<quint64>(QDateTime::currentMSecsSinceEpoch());
    m_waterSearchQuery.clear();
    if (!m_clientReady) {
        m_waterSearchCatalogBase.clear();
        setWaterSearchOutcome(QStringLiteral("failed"),
                              tr("API configuration is invalid or unavailable"));
        clearWaterSearchResults();
        return;
    }
    ensureStationListLoaded();
    recomputeWaterSearchResults();
}

void AppController::onWaterSearchActivated()
{
    if (!m_clientReady) {
        if (m_waterSearchCatalogState != QStringLiteral("failed")
            || m_waterSearchCatalogBase != currentBaseKey()) {
            m_waterSearchCatalogBase.clear();
            setWaterSearchOutcome(QStringLiteral("failed"),
                                  tr("API configuration is invalid or unavailable"));
            clearWaterSearchResults();
        }
        return;
    }
    if (m_waterSearchCatalogBase != currentBaseKey()) {
        ensureStationListLoaded();
        return;
    }
    recomputeWaterSearchResults();
}

void AppController::searchWaters(const QString &query)
{
    m_waterSearchQuery = query;
    recomputeWaterSearchResults();
}

void AppController::reloadWaterSearchCatalog()
{
    if (!m_clientReady) {
        m_waterSearchCatalogBase.clear();
        setWaterSearchOutcome(QStringLiteral("failed"),
                              tr("API configuration is invalid or unavailable"));
        clearWaterSearchResults();
        return;
    }
    ensureStationListLoaded(true);
}

void AppController::ensureStationListLoaded(bool force)
{
    if (!m_clientReady)
        return;

    bool adoptedCachedCatalog = false;
    if (m_stationList.empty()) {
        adoptedCachedCatalog = loadCachedStationList();
        if (adoptedCachedCatalog) {
            applyAdoptedStationCatalog(currentBaseKey(), !stationCacheIsStale());
        }
    }

    const bool hadList = !m_stationList.empty();
    if (!force && hadList) {
        m_catalogStationsSettled = true;
        if (!adoptedCachedCatalog) {
            m_waterSearchCatalogBase = currentBaseKey();
            setWaterSearchOutcome(QStringLiteral("ready"), m_waterSearchError);
            recomputeWaterSearchResults();
            maybeResolvePendingLocation();
        }
        emit stationListReady();

        const qint64 now = QDateTime::currentMSecsSinceEpoch();
        const bool stale = m_stationListFetchedAtMs > 0
            && (now - m_stationListFetchedAtMs) > kStationCacheMaxAgeMs;
        if (!stale || m_stationsLoading)
            return;
    }

    if (m_stationsLoading)
        return;

    if (m_stationList.empty()) {
        m_waterSearchCatalogBase.clear();
        setWaterSearchOutcome(QStringLiteral("loading"), QString());
        clearWaterSearchResults();
    }

    m_stationsLoading = true;
    emit stationsLoadingChanged();

    const quint64 generation = ++m_stationListGeneration;
    const QString requestBase = currentBaseKey();
    const auto clientHolder = m_client;
    const QPointer<AppController> guard(this);
    QtConcurrent::run([clientHolder, guard, generation, requestBase]() {
        auto *client = &*clientHolder->box;
        std::shared_ptr<std::vector<wasserspiegel::FfiStationSummary>> list;
        QString error;
        QString kind;
        try {
            auto v = std::make_shared<rust::Vec<wasserspiegel::FfiStationSummary>>(
                client->fetch_stations());
            list = std::make_shared<std::vector<wasserspiegel::FfiStationSummary>>(
                v->begin(), v->end());
        } catch (const rust::Error &e) {
            error = rustErrorMessage(e);
            kind = rustErrorKind(e);
        } catch (const std::exception &e) {
            error = QString::fromUtf8(e.what());
            kind = QStringLiteral("unknown");
        }

        if (guard.isNull())
            return;
        QTimer::singleShot(0, guard, [guard, list, error, kind, generation, requestBase, clientHolder]() {
            if (generation != guard->m_stationListGeneration
                || requestBase != guard->currentBaseKey())
                return;
            guard->m_stationsLoading = false;
            emit guard->stationsLoadingChanged();
            if (list && !list->empty()) {
                clientHolder->box->store_cached_stations(
                    constSlice<wasserspiegel::FfiStationSummary>(*list));
                guard->m_stationList = *list;
                guard->m_stationListFetchedAtMs = QDateTime::currentMSecsSinceEpoch();
                guard->m_catalogStationsSettled = true;
                guard->m_networkCatalogAuthoritative = true;
                guard->applyAdoptedStationCatalog(requestBase, true);
                emit guard->stationListReady();
            } else {
                guard->m_catalogStationsSettled = true;
                guard->m_networkCatalogAuthoritative = false;
                guard->refreshFavoriteAvailability();
                guard->maybeResolvePendingLocation();
                const QString detail = !error.isEmpty()
                    ? error
                    : tr("Station catalog was empty");
                if (!error.isEmpty())
                    guard->setError(error, kind);
                else if (list)
                    guard->setError(tr("Station catalog was empty"), QStringLiteral("parse"));
                guard->m_waterSearchCatalogBase = requestBase;
                if (!guard->m_stationList.empty()) {
                    guard->setWaterSearchOutcome(QStringLiteral("ready"), detail);
                    guard->recomputeWaterSearchResults();
                } else {
                    guard->setWaterSearchOutcome(QStringLiteral("failed"), detail);
                    guard->clearWaterSearchResults();
                }
            }
        });
    });
}

QVariantList AppController::summariesToVariantList(
    const rust::Vec<wasserspiegel::FfiStationSummary> &list)
{
    QVariantList out;
    out.reserve(static_cast<int>(list.size()));
    for (const auto &s : list) {
        QVariantMap item;
        item.insert(QStringLiteral("id"), rustString(s.id));
        item.insert(QStringLiteral("name"), rustString(s.name));
        item.insert(QStringLiteral("water"), rustString(s.water));
        item.insert(QStringLiteral("km"), s.km);
        out.append(item);
    }
    return out;
}

// ---- settings ----

void AppController::setApiBase(const QString &value)
{
    applySettings(value);
}

void AppController::applySettings(const QString &apiBase)
{
    m_pendingApiBase = apiBase.trimmed();
    m_hasPendingSettings = true;
}

void AppController::testConnection()
{
    const QString candidate = (m_hasPendingSettings ? m_pendingApiBase : m_apiBase).trimmed();
    const QString effective = candidate.isEmpty() ? defaultApiBase() : candidate;

    const QPointer<AppController> guard(this);
    QtConcurrent::run([effective, guard]() {
        std::shared_ptr<ClientHolder> probe;
        bool ok = false;
        QString message;
        QString kind;
        QString normalizedBase;
        try {
            auto box = wasserspiegel::new_client(effective.toStdString(), cacheDir().toStdString());
            probe = std::make_shared<ClientHolder>(ClientHolder{ std::move(box) });
            normalizedBase = rustString(probe->box->api_base());
            const qint64 count = probe->box->fetch_station_count();
            ok = true;
            message = AppController::tr("OK - %1 stations available").arg(count);
        } catch (const rust::Error &e) {
            message = rustErrorMessage(e);
            kind = rustErrorKind(e);
        } catch (const std::exception &e) {
            message = QString::fromUtf8(e.what());
            kind = QStringLiteral("unknown");
        }

        if (guard.isNull())
            return;
        QTimer::singleShot(0, guard, [guard, ok, message, kind, probe, effective, normalizedBase]() {
            if (ok && probe) {
                const QString previousBase = guard->m_clientReady && guard->m_client
                    ? rustString(guard->m_client->box->api_base())
                    : QString();
                const bool baseChanged = previousBase.isEmpty()
                    || previousBase != normalizedBase;

                guard->m_clientReady = true;
                guard->m_apiBase = effective;
                guard->m_hasPendingSettings = false;
                guard->m_pendingApiBase.clear();

                const QString defaultBase = defaultApiBase();
                if (effective == defaultBase)
                    guard->m_settings.remove(QStringLiteral("api/url"));
                else
                    guard->m_settings.setValue(QStringLiteral("api/url"), effective);
                guard->m_settings.sync();

                if (baseChanged) {
                    // Replace the client and invalidate any in-flight station
                    // response from the old server; same-base tests keep the
                    // existing holder so an in-flight request can complete.
                    guard->m_client = probe;
                    ++guard->m_requestGeneration;
                    guard->cancelActiveRefresh();
                    guard->resetMapStateForClientChange();
                    guard->resetDisplayValues();
                    emit guard->stationChanged();
                    emit guard->graphSeriesChanged();
                    emit guard->characteristicValuesChanged();
                    emit guard->navigationStateChanged();
                    emit guard->chartWindowChanged();
                }
                guard->setError(QString());
                guard->setNeedsConfig(false);
                emit guard->settingsChanged();
                guard->onMapOpened();
                if (!guard->m_stationId.isEmpty() && !guard->m_legacySelectionPending)
                    (void)guard->refresh();
            } else if (!guard->m_clientReady) {
                guard->setError(message, kind);
            }
            emit guard->connectionTested(ok, message);
        });
    });
}

void AppController::setError(const QString &message, const QString &kind)
{
    const bool changed = message != m_error;
    m_error = message;
    if (!message.isEmpty() && kind == QStringLiteral("config"))
        setNeedsConfig(true);
    if (changed)
        emit errorChanged();
}

void AppController::setNeedsConfig(bool value)
{
    if (value == m_needsConfig)
        return;
    m_needsConfig = value;
    emit needsConfigChanged();
}

void AppController::setStationMissing(bool value)
{
    if (value == m_stationMissing)
        return;
    m_stationMissing = value;
    emit stationMissingChanged();
}

// ---- map overview ----

QVariantList AppController::mapStationDataToVariantList(
    const std::vector<wasserspiegel::FfiMapStation> &data) const
{
    QVariantList out;
    out.reserve(static_cast<int>(data.size()));
    for (const auto &s : data) {
        QVariantMap item;
        item.insert(QStringLiteral("id"), rustString(s.id));
        item.insert(QStringLiteral("name"), rustString(s.name));
        item.insert(QStringLiteral("water"), rustString(s.water));
        item.insert(QStringLiteral("km"), s.km);
        item.insert(QStringLiteral("latitude"), s.latitude);
        item.insert(QStringLiteral("longitude"), s.longitude);
        item.insert(QStringLiteral("isActive"), s.is_active);
        item.insert(QStringLiteral("isCollectable"), s.is_collectable);
        item.insert(QStringLiteral("isStale"), s.is_stale);
        item.insert(QStringLiteral("datum"), rustString(s.datum));
        item.insert(QStringLiteral("hasLatest"), s.has_latest);
        item.insert(QStringLiteral("latestValue"), s.latest_value);
        item.insert(QStringLiteral("measuredAtMs"),
                    static_cast<qlonglong>(s.measured_at_ms));
        item.insert(QStringLiteral("unit"), rustString(s.unit));
        item.insert(QStringLiteral("change1Day"), s.change_1day);
        item.insert(QStringLiteral("change3Day"), s.change_3day);
        item.insert(QStringLiteral("change7Day"), s.change_7day);
        item.insert(QStringLiteral("hasStats"), s.has_stats);
        item.insert(QStringLiteral("statsMin"), s.stats_min);
        item.insert(QStringLiteral("statsMax"), s.stats_max);
        item.insert(QStringLiteral("statsStartMs"),
                    static_cast<qlonglong>(s.stats_start_ms));
        item.insert(QStringLiteral("statsEndMs"),
                    static_cast<qlonglong>(s.stats_end_ms));
        item.insert(QStringLiteral("statsObservationCount"),
                    static_cast<qlonglong>(s.stats_observation_count));
        item.insert(QStringLiteral("trendStatus"), rustString(s.trend_status));
        item.insert(QStringLiteral("levelStatus"), rustString(s.level_status));
        item.insert(QStringLiteral("rangeStatus"), rustString(s.range_status));
        item.insert(QStringLiteral("markerState"), rustString(s.marker_state));
        out.append(item);
    }
    return out;
}

bool AppController::refreshMapFreshnessState()
{
    const qint64 now = QDateTime::currentMSecsSinceEpoch();
    QString next;
    if (m_mapHasOverview) {
        next = rustString(wasserspiegel::map_freshness_state(
            m_mapFetchedAtMs, now, m_mapRefreshFailed));
    } else {
        next = m_mapRefreshFailed ? QStringLiteral("failed") : QStringLiteral("stale");
    }
    if (next == m_mapFreshnessState)
        return false;
    m_mapFreshnessState = next;
    return true;
}

void AppController::applyMapOverview(const wasserspiegel::FfiMapOverview &overview,
                                     bool fromCache)
{
    m_mapHasOverview = true;
    m_mapUsingCatalogFallback = false;
    m_mapFromCache = fromCache;
    m_mapRefreshFailed = false;
    m_mapGeneratedAtMs = overview.generated_at_ms;
    m_mapFetchedAtMs = overview.fetched_at_ms;
    m_mapStationData.assign(overview.stations.begin(), overview.stations.end());
    m_mapStations = mapStationDataToVariantList(m_mapStationData);
    if (m_mapError != QString() || m_mapErrorKind != QString()) {
        m_mapError.clear();
        m_mapErrorKind.clear();
        emit mapErrorChanged();
    }
    refreshMapFreshnessState();
    emit mapOverviewChanged();
    maybeResolvePendingLocation();
}

void AppController::loadCachedMapOverview()
{
    if (!m_clientReady || m_mapHasOverview)
        return;
    try {
        const auto overview = m_client->box->load_cached_map_overview();
        applyMapOverview(overview, true);
    } catch (const rust::Error &) {
        // Cache miss: a fresh fetch will populate the map.
    }
}

void AppController::rebuildFallbackMapStations()
{
    if (!m_stationList.empty()) {
        const auto neutral = wasserspiegel::catalog_to_map_stations(
            constSlice<wasserspiegel::FfiStationSummary>(m_stationList));
        m_mapStationData.assign(neutral.begin(), neutral.end());
    } else if (!m_bundledMapStationData.empty()) {
        m_mapStationData = m_bundledMapStationData;
    } else {
        m_mapStationData.clear();
        m_mapStations.clear();
        m_mapUsingCatalogFallback = false;
        m_mapHasOverview = false;
        m_mapFromCache = false;
        m_mapGeneratedAtMs = 0;
        m_mapFetchedAtMs = 0;
        refreshMapFreshnessState();
        emit mapOverviewChanged();
        return;
    }
    m_mapStations = mapStationDataToVariantList(m_mapStationData);
    m_mapUsingCatalogFallback = true;
    m_mapHasOverview = false;
    m_mapFromCache = false;
    m_mapGeneratedAtMs = 0;
    m_mapFetchedAtMs = 0;
    refreshMapFreshnessState();
    emit mapOverviewChanged();
}

void AppController::resetMapStateForClientChange()
{
    m_stationList.clear();
    m_stationListFetchedAtMs = 0;
    m_catalogStationsSettled = false;
    m_networkCatalogAuthoritative = false;
    ++m_stationListGeneration;
    if (m_stationsLoading) {
        m_stationsLoading = false;
        emit stationsLoadingChanged();
    }
    resetWaterSearchForClientChange();
    resetLocationState();
    ++m_mapRequestGeneration;
    if (m_mapLoading) {
        m_mapLoading = false;
        emit mapLoadingChanged();
    }
    m_mapHasOverview = false;
    m_mapUsingCatalogFallback = false;
    m_mapFromCache = false;
    m_mapRefreshFailed = false;
    m_mapGeneratedAtMs = 0;
    m_mapFetchedAtMs = 0;
    m_mapError.clear();
    m_mapErrorKind.clear();
    if (!m_bundledMapStationData.empty())
        m_mapStationData = m_bundledMapStationData;
    else
        m_mapStationData.clear();
    m_mapStations = mapStationDataToVariantList(m_mapStationData);
    refreshMapFreshnessState();
    emit mapErrorChanged();
    emit mapOverviewChanged();
    resetRiverStateForClientChange();
    refreshFavoriteAvailability();
}

bool AppController::isGaugeHeightCharacteristic(const QString &shortname,
                                                const QString &unit) const
{
    return wasserspiegel::is_gauge_height_characteristic(
        shortname.toStdString(), unit.toStdString(), m_unit.toStdString());
}

void AppController::setBundledMapStations(const QVariantList &stations)
{
    const double nan = std::numeric_limits<double>::quiet_NaN();
    std::vector<wasserspiegel::FfiMapStation> parsed;
    parsed.reserve(static_cast<size_t>(stations.size()));
    for (const QVariant &v : stations) {
        const QVariantMap m = v.toMap();
        const QString id = m.value(QStringLiteral("id")).toString();
        const QVariant latValue = m.value(QStringLiteral("latitude"));
        const QVariant lonValue = m.value(QStringLiteral("longitude"));
        if (id.isEmpty() || !latValue.isValid() || latValue.isNull()
            || !lonValue.isValid() || lonValue.isNull())
            continue;
        const double lat = latValue.toDouble();
        const double lon = lonValue.toDouble();
        if (!std::isfinite(lat) || !std::isfinite(lon))
            continue;
        const QVariant kmValue = m.value(QStringLiteral("km"));
        wasserspiegel::FfiMapStation s;
        s.id = id.toStdString();
        s.name = m.value(QStringLiteral("name")).toString().toStdString();
        s.water = m.value(QStringLiteral("water")).toString().toStdString();
        s.km = (kmValue.isValid() && !kmValue.isNull()) ? kmValue.toDouble() : nan;
        s.latitude = lat;
        s.longitude = lon;
        s.is_active = true;
        s.is_collectable = false;
        s.is_stale = false;
        s.datum = std::string();
        s.has_latest = false;
        s.latest_value = nan;
        s.measured_at_ms = 0;
        s.unit = std::string("cm");
        s.change_1day = nan;
        s.change_3day = nan;
        s.change_7day = nan;
        s.has_stats = false;
        s.stats_min = nan;
        s.stats_max = nan;
        s.stats_start_ms = 0;
        s.stats_end_ms = 0;
        s.stats_observation_count = 0;
        s.trend_status = std::string("unknown");
        s.level_status = std::string("unknown");
        s.range_status = std::string("unknown");
        s.marker_state = std::string("unknown");
        parsed.push_back(s);
    }
    m_bundledMapStationData = std::move(parsed);
    m_bundledStationsLoading = false;
    rebuildQuickAccessStations();
    if (!m_mapHasOverview && !m_mapUsingCatalogFallback
        && m_mapStationData.empty() && !m_bundledMapStationData.empty()) {
        m_mapStationData = m_bundledMapStationData;
        m_mapStations = mapStationDataToVariantList(m_mapStationData);
        refreshMapFreshnessState();
        emit mapOverviewChanged();
    }
    maybeResolvePendingLocation();
}

void AppController::setBundledStationsLoading()
{
    m_bundledStationsLoading = true;
}

void AppController::setBundledStationsUnavailable()
{
    m_bundledStationsLoading = false;
    maybeResolvePendingLocation();
}

void AppController::fetchMapOverview()
{
    if (!m_clientReady || m_mapLoading)
        return;

    m_mapLoading = true;
    emit mapLoadingChanged();

    const quint64 generation = ++m_mapRequestGeneration;
    const auto clientHolder = m_client;
    const QPointer<AppController> guard(this);

    QtConcurrent::run([clientHolder, guard, generation]() {
        auto *client = &*clientHolder->box;
        std::shared_ptr<wasserspiegel::FfiMapOverview> overview;
        QString error;
        QString kind;
        try {
            overview = std::make_shared<wasserspiegel::FfiMapOverview>(
                client->fetch_map_overview());
        } catch (const rust::Error &e) {
            error = rustErrorMessage(e);
            kind = rustErrorKind(e);
        } catch (const std::exception &e) {
            error = QString::fromUtf8(e.what());
            kind = QStringLiteral("unknown");
        }

        if (guard.isNull())
            return;
        QTimer::singleShot(0, guard, [guard, overview, error, kind, generation]() {
            if (generation != guard->m_mapRequestGeneration)
                return;
            guard->m_mapLoading = false;
            emit guard->mapLoadingChanged();

            if (overview) {
                guard->applyMapOverview(*overview, false);
                return;
            }

            guard->m_mapError = error;
            guard->m_mapErrorKind = kind;
            guard->m_mapRefreshFailed = true;
            if (kind == QStringLiteral("network") || kind == QStringLiteral("server")
                || kind == QStringLiteral("redirect")) {
                guard->m_networkCatalogAuthoritative = false;
                guard->refreshFavoriteAvailability();
            }
            emit guard->mapErrorChanged();
            if (guard->m_mapHasOverview) {
                guard->refreshMapFreshnessState();
                emit guard->mapOverviewChanged();
            } else {
                guard->rebuildFallbackMapStations();
            }
        });
    });
}

void AppController::maybeRefreshMapOverview()
{
    if (!m_clientReady)
        return;
    const qint64 now = QDateTime::currentMSecsSinceEpoch();
    const bool stale = !m_mapHasOverview
        || wasserspiegel::map_overview_needs_refresh(m_mapFetchedAtMs, now);
    if (refreshMapFreshnessState())
        emit mapOverviewChanged();
    if (stale && !m_mapLoading)
        fetchMapOverview();
}

void AppController::onMapOpened()
{
    if (!m_clientReady)
        return;
    loadCachedMapOverview();
    ensureStationListLoaded();
    maybeRefreshMapOverview();
}

void AppController::onMapActivated()
{
    maybeRefreshMapOverview();
}

void AppController::reloadMapOverview()
{
    if (!m_clientReady || m_mapLoading)
        return;
    ensureStationListLoaded(true);
    fetchMapOverview();
}

QVariantMap AppController::findNearestMapStation(double lat, double lon)
{
    QVariantMap out;
    out.insert(QStringLiteral("found"), false);
    if (m_mapStationData.empty())
        return out;
    const auto nearest = wasserspiegel::nearest_map_station(
        constSlice<wasserspiegel::FfiMapStation>(m_mapStationData), lat, lon);
    if (nearest.empty())
        return out;
    const auto &s = nearest.at(0);
    out.insert(QStringLiteral("found"), true);
    out.insert(QStringLiteral("id"), rustString(s.id));
    out.insert(QStringLiteral("name"), rustString(s.name));
    out.insert(QStringLiteral("water"), rustString(s.water));
    out.insert(QStringLiteral("distanceKm"), s.distance_km);
    return out;
}

// ---- river overview ----

void AppController::clearRiverState()
{
    m_riverStationData.clear();
    m_riverStations.clear();
    m_riverHasData = false;
    m_riverFromCache = false;
    m_riverRefreshFailed = false;
    m_riverGeneratedAtMs = 0;
    m_riverFetchedAtMs = 0;
    m_riverFreshnessState = QStringLiteral("stale");
    const bool errorChanged = !m_riverError.isEmpty() || !m_riverErrorKind.isEmpty();
    m_riverError.clear();
    m_riverErrorKind.clear();
    if (errorChanged)
        emit riverErrorChanged();
    emit riverChanged();
}

void AppController::resetRiverStateForClientChange()
{
    ++m_riverRequestGeneration;
    if (m_riverLoading) {
        m_riverLoading = false;
        emit riverLoadingChanged();
    }
    m_riverRequestedWater.clear();
    m_riverWater.clear();
    clearRiverState();
}

bool AppController::refreshRiverFreshnessState()
{
    const qint64 now = QDateTime::currentMSecsSinceEpoch();
    QString next;
    if (m_riverHasData) {
        next = rustString(wasserspiegel::map_freshness_state(
            m_riverFetchedAtMs, now, m_riverRefreshFailed));
    } else {
        next = m_riverRefreshFailed ? QStringLiteral("failed") : QStringLiteral("stale");
    }
    if (next == m_riverFreshnessState)
        return false;
    m_riverFreshnessState = next;
    return true;
}

void AppController::applyRiverOverview(
    const wasserspiegel::FfiWaterOverview &overview, bool fromCache)
{
    m_riverWater = rustString(overview.water);
    m_riverHasData = true;
    m_riverFromCache = fromCache;
    m_riverRefreshFailed = false;
    m_riverGeneratedAtMs = overview.generated_at_ms;
    m_riverFetchedAtMs = overview.fetched_at_ms;
    m_riverStationData.assign(overview.stations.begin(), overview.stations.end());
    m_riverStations = mapStationDataToVariantList(m_riverStationData);
    const bool errorChanged = !m_riverError.isEmpty() || !m_riverErrorKind.isEmpty();
    m_riverError.clear();
    m_riverErrorKind.clear();
    refreshRiverFreshnessState();
    if (errorChanged)
        emit riverErrorChanged();
    emit riverChanged();
}

void AppController::loadCachedRiverOverview()
{
    if (!m_clientReady || m_riverRequestedWater.isEmpty() || m_riverHasData)
        return;
    try {
        const auto overview = m_client->box->load_cached_water_overview(
            m_riverRequestedWater.toStdString());
        applyRiverOverview(overview, true);
    } catch (const rust::Error &) {
        // Cache miss: a fresh fetch will populate the river.
    }
}

void AppController::openRiverView(const QString &water)
{
    const QString key = water.trimmed();
    if (key.isEmpty())
        return;

    if (!m_clientReady) {
        if (key != m_riverRequestedWater) {
            clearRiverState();
            m_riverRequestedWater = key;
            m_riverWater = key;
        }
        m_riverError = tr("API configuration is invalid or unavailable");
        m_riverErrorKind = QStringLiteral("config");
        m_riverRefreshFailed = true;
        m_riverFreshnessState = QStringLiteral("failed");
        emit riverErrorChanged();
        emit riverChanged();
        return;
    }

    const bool waterChanged = key != m_riverRequestedWater;
    if (waterChanged) {
        ++m_riverRequestGeneration;
        if (m_riverLoading) {
            m_riverLoading = false;
            emit riverLoadingChanged();
        }
        clearRiverState();
        m_riverRequestedWater = key;
        m_riverWater = key;
        emit riverChanged();
    }

    loadCachedRiverOverview();
    maybeRefreshRiverOverview();
}

void AppController::refreshRiverView()
{
    if (!m_clientReady || m_riverLoading || m_riverRequestedWater.isEmpty())
        return;
    fetchRiverOverview();
}

void AppController::maybeRefreshRiverOverview()
{
    if (!m_clientReady || m_riverLoading || m_riverRequestedWater.isEmpty())
        return;
    const qint64 now = QDateTime::currentMSecsSinceEpoch();
    const bool stale = !m_riverHasData
        || wasserspiegel::map_overview_needs_refresh(m_riverFetchedAtMs, now);
    if (refreshRiverFreshnessState())
        emit riverChanged();
    if (stale)
        fetchRiverOverview();
}

void AppController::fetchRiverOverview()
{
    if (!m_clientReady || m_riverLoading || m_riverRequestedWater.isEmpty())
        return;

    m_riverLoading = true;
    emit riverLoadingChanged();

    const quint64 generation = ++m_riverRequestGeneration;
    const QString requested = m_riverRequestedWater;
    const auto clientHolder = m_client;
    const QString capturedBase = rustString(clientHolder->box->api_base());
    const QPointer<AppController> guard(this);

    QtConcurrent::run([clientHolder, guard, generation, requested, capturedBase]() {
        auto *client = &*clientHolder->box;
        std::shared_ptr<wasserspiegel::FfiWaterOverview> overview;
        QString error;
        QString kind;
        try {
            overview = std::make_shared<wasserspiegel::FfiWaterOverview>(
                client->fetch_water_overview(requested.toStdString()));
        } catch (const rust::Error &e) {
            error = rustErrorMessage(e);
            kind = rustErrorKind(e);
        } catch (const std::exception &e) {
            error = QString::fromUtf8(e.what());
            kind = QStringLiteral("unknown");
        }

        if (guard.isNull())
            return;
        QTimer::singleShot(0, guard, [guard, overview, error, kind, generation,
                                      requested, capturedBase, clientHolder]() {
            if (generation != guard->m_riverRequestGeneration)
                return;
            if (guard->m_riverRequestedWater != requested)
                return;
            if (!guard->m_clientReady || !guard->m_client)
                return;
            const QString currentBase = rustString(guard->m_client->box->api_base());
            if (currentBase != capturedBase)
                return;

            if (overview) {
                guard->applyRiverOverview(*overview, false);
                clientHolder->box->store_water_overview(
                    requested.toStdString(), *overview);
                if (guard->m_riverLoading) {
                    guard->m_riverLoading = false;
                    emit guard->riverLoadingChanged();
                }
                return;
            }

            guard->m_riverError = error;
            guard->m_riverErrorKind = kind;
            guard->m_riverRefreshFailed = true;
            if (guard->m_riverHasData)
                guard->refreshRiverFreshnessState();
            else
                guard->m_riverFreshnessState = QStringLiteral("failed");
            if (guard->m_riverLoading) {
                guard->m_riverLoading = false;
                emit guard->riverLoadingChanged();
            }
            emit guard->riverErrorChanged();
            emit guard->riverChanged();
        });
    });
}

QString AppController::logText() const
{
    QMutexLocker lock(&g_logMutex);
    return g_logLines.join(QLatin1Char('\n'));
}

void AppController::rememberRecentStation(const QString &id, const QString &name, const QString &water)
{
    QVariantList list;
    QString recentName = name;
    QString recentWater = water;
    // drop any existing entry with this id (case-insensitive), keep it most-recent
    for (const QVariant &v : m_recentStations) {
        const QVariantMap m = v.toMap();
        if (m.value(QStringLiteral("id")).toString().compare(id, Qt::CaseInsensitive) != 0) {
            list.append(m);
            continue;
        }
        if (recentName.trimmed().isEmpty())
            recentName = m.value(QStringLiteral("name")).toString();
        if (recentWater.trimmed().isEmpty())
            recentWater = m.value(QStringLiteral("water")).toString();
    }
    QVariantMap entry;
    entry.insert(QStringLiteral("id"), id);
    entry.insert(QStringLiteral("name"), recentName);
    entry.insert(QStringLiteral("water"), recentWater);
    list.prepend(entry);
    while (list.size() > 3)
        list.removeLast();

    m_recentStations = list;
    QVariantList visible;
    for (const QVariant &v : list) {
        const QVariantMap entryMap = v.toMap();
        const QString entryId = entryMap.value(QStringLiteral("id")).toString();
        if (!wasserspiegel::is_legacy_station_id(entryId.toStdString()))
            visible.append(v);
    }
    m_visibleRecentStations = visible;
    m_settings.setValue(QStringLiteral("stations/recent"), list);
    m_settings.sync();
    rebuildQuickAccessStations();
    emit recentStationsChanged();
}

void AppController::rebuildQuickAccessStations()
{
    auto toRust = [](const QVariantList &list) {
        rust::Vec<wasserspiegel::FfiRecentStation> out;
        for (const QVariant &v : list) {
            const QVariantMap m = v.toMap();
            wasserspiegel::FfiRecentStation item;
            item.id = m.value(QStringLiteral("id")).toString().toStdString();
            item.name = m.value(QStringLiteral("name")).toString().toStdString();
            item.water = m.value(QStringLiteral("water")).toString().toStdString();
            out.push_back(item);
        }
        return out;
    };

    rust::Vec<wasserspiegel::FfiRecentStation> last;
    if (!m_stationId.isEmpty() && !m_legacySelectionPending) {
        wasserspiegel::FfiRecentStation item;
        item.id = m_stationId.toStdString();
        item.name = m_stationName.toStdString();
        item.water = m_water.toStdString();
        last.push_back(item);
    }
    const auto recents = toRust(m_visibleRecentStations);
    const auto favorites = toRust(m_visibleFavoriteRecords);
    const auto merged = wasserspiegel::merge_quick_access(
        constSlice<wasserspiegel::FfiRecentStation>(last),
        constSlice<wasserspiegel::FfiRecentStation>(recents),
        constSlice<wasserspiegel::FfiRecentStation>(favorites),
        3);

    QVariantList out;
    out.reserve(static_cast<int>(merged.size()));
    QSet<QString> seen;
    auto appendItem = [&](const QString &id, const QString &name, const QString &water,
                          bool favorite) {
        if (id.isEmpty() || seen.contains(id.toLower()) || out.size() >= 3)
            return;
        if (wasserspiegel::is_legacy_station_id(id.toStdString()))
            return;
        seen.insert(id.toLower());
        QVariantMap item;
        item.insert(QStringLiteral("id"), id);
        item.insert(QStringLiteral("name"), name);
        item.insert(QStringLiteral("water"), water);
        item.insert(QStringLiteral("isFavorite"), favorite);
        item.insert(QStringLiteral("available"), favorite ? favoriteAvailable(id) : true);
        out.append(item);
    };

    for (const auto &item : merged) {
        const QString id = rustString(item.id);
        appendItem(id, rustString(item.name), rustString(item.water), isFavorite(id));
    }

    if (out.isEmpty()) {
        if (m_suggestedQuickAccess.isEmpty()) {
            QList<QVariantMap> candidates;
            if (!m_bundledMapStationData.empty()) {
                for (const auto &s : m_bundledMapStationData) {
                    if (!std::isfinite(s.latitude) || !std::isfinite(s.longitude))
                        continue;
                    QVariantMap item;
                    item.insert(QStringLiteral("id"), rustString(s.id));
                    item.insert(QStringLiteral("name"), rustString(s.name));
                    item.insert(QStringLiteral("water"), rustString(s.water));
                    candidates.append(item);
                }
            } else {
                for (const auto &s : m_stationList) {
                    if (!std::isfinite(s.latitude) || !std::isfinite(s.longitude))
                        continue;
                    QVariantMap item;
                    item.insert(QStringLiteral("id"), rustString(s.id));
                    item.insert(QStringLiteral("name"), rustString(s.name));
                    item.insert(QStringLiteral("water"), rustString(s.water));
                    candidates.append(item);
                }
            }
            if (!candidates.isEmpty()) {
                std::mt19937 rng(static_cast<unsigned>(
                    QDateTime::currentMSecsSinceEpoch() & 0xffffffffu));
                std::shuffle(candidates.begin(), candidates.end(), rng);
                m_suggestedQuickAccess.append(candidates.first());
                if (candidates.size() > 1)
                    m_suggestedQuickAccess.append(candidates.at(1));
            }
        }
        for (const QVariant &v : m_suggestedQuickAccess) {
            const QVariantMap m = v.toMap();
            appendItem(m.value(QStringLiteral("id")).toString(),
                       m.value(QStringLiteral("name")).toString(),
                       m.value(QStringLiteral("water")).toString(), false);
        }
    }

    if (out == m_quickAccessStations)
        return;
    m_quickAccessStations = out;
    emit quickAccessChanged();
}

// ---- one-shot GPS nearby lookup ----

void AppController::releasePositionSource()
{
    if (m_locationDeadlineTimer)
        m_locationDeadlineTimer->stop();
    m_locationDeadlineGeneration = 0;
    m_locationAttemptStartedMs = 0;
    m_locationProviderRetryPending = false;
    if (m_positionSource) {
        QGeoPositionInfoSource *source = m_positionSource;
        m_positionSource = nullptr;
        source->disconnect(this);
        source->deleteLater();
    }
}

void AppController::emitLocationChanged(const QString &owner)
{
    if (owner == QStringLiteral("map"))
        emit mapLocationChanged();
    else if (owner == QStringLiteral("picker"))
        emit pickerLocationChanged();
}

bool AppController::ownerUsingRecentHint(const QString &owner) const
{
    return owner == QStringLiteral("map") ? m_mapLocationUsingRecentHint
                                          : m_pickerLocationUsingRecentHint;
}

bool AppController::ownerHasResults(const QString &owner) const
{
    return owner == QStringLiteral("map") ? !m_mapNearbyStations.isEmpty()
                                          : !m_pickerNearbyStations.isEmpty();
}

bool AppController::ownerIsBusy(const QString &owner) const
{
    if (owner == QStringLiteral("map"))
        return m_mapLocationLocating || m_mapLocationRefining || m_mapLocationWaitingForMetadata;
    if (owner == QStringLiteral("picker"))
        return m_pickerLocationLocating || m_pickerLocationRefining
            || m_pickerLocationWaitingForMetadata;
    return false;
}

void AppController::setOwnerActiveFlags(const QString &owner, bool locating, bool refining,
                                        bool waiting, bool usingHint)
{
    if (owner == QStringLiteral("map")) {
        m_mapLocationLocating = locating;
        m_mapLocationRefining = refining;
        m_mapLocationWaitingForMetadata = waiting;
        m_mapLocationUsingRecentHint = usingHint;
    } else if (owner == QStringLiteral("picker")) {
        m_pickerLocationLocating = locating;
        m_pickerLocationRefining = refining;
        m_pickerLocationWaitingForMetadata = waiting;
        m_pickerLocationUsingRecentHint = usingHint;
    }
}

void AppController::setOwnerPosition(const QString &owner, double latitude, double longitude,
                                     double accuracyM, bool hasAccuracy)
{
    const double acc = (hasAccuracy && validAccuracy(accuracyM)) ? accuracyM : -1.0;
    if (owner == QStringLiteral("map")) {
        m_mapUserLatitude = latitude;
        m_mapUserLongitude = longitude;
        m_mapUserAccuracyM = acc;
        m_mapLocationHasFix = true;
    } else if (owner == QStringLiteral("picker")) {
        m_pickerLocationAccuracyM = acc;
        m_pickerLocationHasFix = true;
    }
}

void AppController::clearLocationError(const QString &owner)
{
    if (owner == QStringLiteral("map")) {
        m_mapLocationError.clear();
        m_mapLocationErrorKind.clear();
    } else if (owner == QStringLiteral("picker")) {
        m_pickerLocationError.clear();
        m_pickerLocationErrorKind.clear();
    }
}

void AppController::clearPendingLocationFix()
{
    m_locationPendingMetadata = false;
    m_locationPendingProviderError = false;
    m_locationPendingLatitude = std::numeric_limits<double>::quiet_NaN();
    m_locationPendingLongitude = std::numeric_limits<double>::quiet_NaN();
}

void AppController::setOwnerErrorFields(const QString &owner, const QString &kind,
                                        const QString &message)
{
    if (owner == QStringLiteral("map")) {
        m_mapLocationError = message;
        m_mapLocationErrorKind = kind;
    } else if (owner == QStringLiteral("picker")) {
        m_pickerLocationError = message;
        m_pickerLocationErrorKind = kind;
    }
}

void AppController::setLocationError(const QString &owner, const QString &kind,
                                     const QString &message)
{
    clearPendingLocationFix();
    setOwnerActiveFlags(owner, false, false, false, ownerUsingRecentHint(owner));
    if (owner != QStringLiteral("map") && owner != QStringLiteral("picker"))
        return;
    setOwnerErrorFields(owner, kind, message);
    emitLocationChanged(owner);
}

void AppController::clearOwnerLocationState(const QString &owner, bool clearResults)
{
    if (owner == QStringLiteral("map")) {
        m_mapLocationLocating = false;
        m_mapLocationRefining = false;
        m_mapLocationWaitingForMetadata = false;
        m_mapLocationUsingRecentHint = false;
        m_mapLocationHasFix = false;
        m_mapLocationError.clear();
        m_mapLocationErrorKind.clear();
        m_mapUserLatitude = std::numeric_limits<double>::quiet_NaN();
        m_mapUserLongitude = std::numeric_limits<double>::quiet_NaN();
        m_mapUserAccuracyM = -1.0;
        if (clearResults)
            m_mapNearbyStations.clear();
    } else if (owner == QStringLiteral("picker")) {
        m_pickerLocationLocating = false;
        m_pickerLocationRefining = false;
        m_pickerLocationWaitingForMetadata = false;
        m_pickerLocationUsingRecentHint = false;
        m_pickerLocationHasFix = false;
        m_pickerLocationError.clear();
        m_pickerLocationErrorKind.clear();
        m_pickerLocationAccuracyM = -1.0;
        if (clearResults)
            m_pickerNearbyStations.clear();
    }
}

void AppController::resetLocationState()
{
    ++m_locationRequestGeneration;
    releasePositionSource();
    clearPendingLocationFix();
    m_locationLastHintTimestampMs = 0;
    m_locationRequestStartedMs = 0;
    m_locationAttemptStartedMs = 0;
    const bool hadOwner = !m_locationOwner.isEmpty();
    m_locationOwner.clear();
    clearOwnerLocationState(QStringLiteral("map"), true);
    clearOwnerLocationState(QStringLiteral("picker"), true);
    if (hadOwner)
        emit locationOwnerChanged();
    emit mapLocationChanged();
    emit pickerLocationChanged();
}

std::vector<wasserspiegel::FfiStationSummary> AppController::locationCandidateStations() const
{
    std::vector<wasserspiegel::FfiStationSummary> out;
    out.reserve(m_stationList.size() + m_bundledMapStationData.size() + m_mapStationData.size());
    for (const auto &s : m_stationList)
        out.push_back(s);

    auto appendMapStation = [&out](const wasserspiegel::FfiMapStation &s) {
        wasserspiegel::FfiStationSummary summary;
        summary.id = rustString(s.id).toStdString();
        summary.name = rustString(s.name).toStdString();
        summary.water = rustString(s.water).toStdString();
        summary.km = s.km;
        summary.latitude = s.latitude;
        summary.longitude = s.longitude;
        out.push_back(std::move(summary));
    };
    for (const auto &s : m_bundledMapStationData)
        appendMapStation(s);
    for (const auto &s : m_mapStationData)
        appendMapStation(s);
    return out;
}

bool AppController::locationMetadataInFlight() const
{
    return !m_catalogStationsSettled || m_stationsLoading || m_bundledStationsLoading;
}

QVariantList AppController::nearbyStationsToVariantList(
    const rust::Vec<wasserspiegel::FfiNearbyStation> &stations) const
{
    QVariantList out;
    out.reserve(static_cast<int>(stations.size()));
    for (const auto &s : stations) {
        QVariantMap item;
        item.insert(QStringLiteral("id"), rustString(s.id));
        item.insert(QStringLiteral("name"), rustString(s.name));
        item.insert(QStringLiteral("water"), rustString(s.water));
        item.insert(QStringLiteral("latitude"), s.latitude);
        item.insert(QStringLiteral("longitude"), s.longitude);
        item.insert(QStringLiteral("distanceKm"), s.distance_km);
        out.append(item);
    }
    return out;
}

bool AppController::updateOwnerNearbyResults(const QString &owner, double latitude,
                                             double longitude)
{
    QVariantList results;
    if (validCoordinate(latitude, longitude)) {
        const auto pool = locationCandidateStations();
        if (!pool.empty()) {
            const auto ranked = wasserspiegel::nearest_stations(
                constSlice<wasserspiegel::FfiStationSummary>(pool), latitude, longitude, 3);
            results = nearbyStationsToVariantList(ranked);
        }
    }
    if (owner == QStringLiteral("map"))
        m_mapNearbyStations = results;
    else if (owner == QStringLiteral("picker"))
        m_pickerNearbyStations = results;
    return !results.isEmpty();
}

void AppController::maybeResolvePendingLocation()
{
    if (m_locationOwner.isEmpty())
        return;
    const QString owner = m_locationOwner;

    if (m_locationPendingMetadata && ownerIsBusy(owner)) {
        if (updateOwnerNearbyResults(owner, m_locationPendingLatitude,
                                     m_locationPendingLongitude)) {
            const bool keepHint = ownerUsingRecentHint(owner);
            const bool preserveError = m_locationPendingProviderError;
            clearPendingLocationFix();
            setOwnerActiveFlags(owner, false, false, false, keepHint);
            if (!preserveError)
                clearLocationError(owner);
            emitLocationChanged(owner);
            return;
        }
        if (!locationMetadataInFlight()) {
            clearPendingLocationFix();
            setLocationError(owner, QStringLiteral("catalog_unavailable"),
                             tr("No station locations are available. Check your connection and try again."));
        }
        return;
    }

    if (ownerIsBusy(owner) && ownerUsingRecentHint(owner) && !ownerHasResults(owner)
        && validCoordinate(m_locationPendingLatitude, m_locationPendingLongitude)) {
        if (updateOwnerNearbyResults(owner, m_locationPendingLatitude,
                                     m_locationPendingLongitude)) {
            m_locationPendingLatitude = std::numeric_limits<double>::quiet_NaN();
            m_locationPendingLongitude = std::numeric_limits<double>::quiet_NaN();
            clearLocationError(owner);
            emitLocationChanged(owner);
        } else if (!locationMetadataInFlight()) {
            releasePositionSource();
            setLocationError(owner, QStringLiteral("catalog_unavailable"),
                             tr("No station locations are available. Check your connection and try again."));
        }
    }
}

bool AppController::locationHintMetadataFallbackAvailable(const QString &owner) const
{
    return m_locationAutoRetryUsed && !owner.isEmpty()
        && ownerUsingRecentHint(owner) && !ownerHasResults(owner)
        && locationMetadataInFlight()
        && validCoordinate(m_locationPendingLatitude, m_locationPendingLongitude);
}

bool AppController::startLocationSource(const QString &owner)
{
    QGeoPositionInfoSource *source = QGeoPositionInfoSource::createDefaultSource(this);
    if (!source) {
        if (locationHintMetadataFallbackAvailable(owner)) {
            m_locationPendingMetadata = true;
            setOwnerActiveFlags(owner, false, false, true, true);
            clearLocationError(owner);
            emitLocationChanged(owner);
            maybeResolvePendingLocation();
            return false;
        }
        if (m_locationAutoRetryUsed && ownerUsingRecentHint(owner) && ownerHasResults(owner)) {
            clearPendingLocationFix();
            setOwnerActiveFlags(owner, false, false, false, true);
            clearLocationError(owner);
            emitLocationChanged(owner);
            return false;
        }
        setLocationError(owner, QStringLiteral("unavailable"),
                         tr("Location is unavailable. Check that Positioning is enabled for Wasserspiegel in Sailfish Settings and try again."));
        return false;
    }
    m_positionSource = source;
    const quint64 generation = m_locationRequestGeneration;

    connect(source, &QGeoPositionInfoSource::positionUpdated, this,
            [this, generation](const QGeoPositionInfo &info) {
        if (generation != m_locationRequestGeneration)
            return;
        const QGeoCoordinate coord = info.coordinate();
        const bool hasAccuracy = info.hasAttribute(QGeoPositionInfo::HorizontalAccuracy);
        const double accuracyM = hasAccuracy
            ? info.attribute(QGeoPositionInfo::HorizontalAccuracy)
            : -1.0;
        const qint64 timestampMs = info.timestamp().isValid()
            ? info.timestamp().toUTC().toMSecsSinceEpoch()
            : 0;
        onPositionUpdated(generation, coord.latitude(), coord.longitude(),
                          accuracyM, timestampMs, hasAccuracy);
    });
    // GeoClue may report updateTimeout or a stale hint well before the app-owned
    // deadline; only the app timer is terminal, and we re-request remaining time.
    connect(source, &QGeoPositionInfoSource::updateTimeout, this,
            [this, generation]() { onProviderTimeout(generation); });
    connect(source,
            static_cast<void (QGeoPositionInfoSource::*)(QGeoPositionInfoSource::Error)>(
                &QGeoPositionInfoSource::error),
            this,
            [this, generation](QGeoPositionInfoSource::Error errorCode) {
        onPositionError(generation, static_cast<int>(errorCode));
    });

    const QGeoPositionInfo lastKnown = source->lastKnownPosition(false);
    if (lastKnown.isValid()) {
        const QGeoCoordinate coord = lastKnown.coordinate();
        const qint64 timestampMs = lastKnown.timestamp().isValid()
            ? lastKnown.timestamp().toUTC().toMSecsSinceEpoch()
            : 0;
        const qint64 now = QDateTime::currentMSecsSinceEpoch();
        if (validCoordinate(coord.latitude(), coord.longitude())
            && wasserspiegel::last_known_hint_allowed(timestampMs, now)
            && wasserspiegel::hint_is_newer(timestampMs, m_locationLastHintTimestampMs)) {
            const bool hasAccuracy =
                lastKnown.hasAttribute(QGeoPositionInfo::HorizontalAccuracy);
            const double accuracyM = hasAccuracy
                ? lastKnown.attribute(QGeoPositionInfo::HorizontalAccuracy)
                : -1.0;
            applyHintOrStaleFix(coord.latitude(), coord.longitude(), accuracyM,
                                timestampMs, hasAccuracy);
        }
    }

    m_locationAttemptStartedMs = QDateTime::currentMSecsSinceEpoch();
    emitLocationChanged(owner);
    m_locationDeadlineGeneration = generation;
    m_locationDeadlineTimer->start(kLocationTimeoutMs);
    source->requestUpdate(kLocationTimeoutMs);
    return true;
}

void AppController::requestNearestStations(const QString &requester)
{
    if (requester != QStringLiteral("map") && requester != QStringLiteral("picker"))
        return;

    // Only one lookup is active globally; a new request supersedes the old one
    // while preserving whatever the old owner already published.
    const QString previousOwner = m_locationOwner;
    const bool hadActiveLookup = !previousOwner.isEmpty()
        && (m_positionSource || m_locationPendingMetadata || ownerIsBusy(previousOwner));
    const bool hadPendingMetadata = m_locationPendingMetadata;
    releasePositionSource();
    ++m_locationRequestGeneration;
    clearPendingLocationFix();
    m_locationAutoRetryUsed = false;
    m_locationLastHintTimestampMs = 0;
    if (hadActiveLookup || hadPendingMetadata) {
        if (!previousOwner.isEmpty())
            setOwnerActiveFlags(previousOwner, false, false, false,
                                ownerUsingRecentHint(previousOwner));
        if (previousOwner != requester && !previousOwner.isEmpty())
            emitLocationChanged(previousOwner);
    }

    if (m_locationOwner != requester) {
        m_locationOwner = requester;
        emit locationOwnerChanged();
    }
    clearOwnerLocationState(requester, true);
    setOwnerActiveFlags(requester, true, false, false, false);
    m_locationRequestStartedMs = QDateTime::currentMSecsSinceEpoch();

    if (!m_clientReady) {
        m_catalogStationsSettled = true;
    } else if (!m_stationList.empty()) {
        m_catalogStationsSettled = true;
    } else {
        m_catalogStationsSettled = false;
        ensureStationListLoaded();
        if (!m_stationList.empty())
            m_catalogStationsSettled = true;
    }

    startLocationSource(requester);
}

void AppController::cancelLocationLookup(const QString &requester)
{
    if (requester.isEmpty() || requester != m_locationOwner)
        return;
    if (!m_positionSource && !m_locationPendingMetadata && !ownerIsBusy(requester))
        return;
    ++m_locationRequestGeneration;
    releasePositionSource();
    clearPendingLocationFix();
    setOwnerActiveFlags(requester, false, false, false, ownerUsingRecentHint(requester));
    emitLocationChanged(requester);
}

void AppController::clearNearbyStations(const QString &requester)
{
    if (requester != QStringLiteral("map") && requester != QStringLiteral("picker"))
        return;
    if (requester == m_locationOwner) {
        if (m_positionSource || m_locationPendingMetadata || ownerIsBusy(requester))
            cancelLocationLookup(requester);
        clearPendingLocationFix();
    }
    clearOwnerLocationState(requester, true);
    emitLocationChanged(requester);
}

void AppController::handleLocationDeadline(quint64 generation)
{
    if (generation != m_locationRequestGeneration)
        return;
    onPositionTimeout(generation);
}

void AppController::onPositionUpdated(quint64 generation, double latitude, double longitude,
                                      double accuracyM, qint64 timestampMs, bool hasAccuracy)
{
    if (generation != m_locationRequestGeneration || !m_positionSource)
        return;
    if (m_locationOwner.isEmpty())
        return;
    if (!validCoordinate(latitude, longitude) || timestampMs <= 0) {
        scheduleLocationProviderRetry(generation);
        return;
    }
    const qint64 now = QDateTime::currentMSecsSinceEpoch();
    const QString state = rustString(wasserspiegel::classify_location_fix(
        timestampMs, m_locationRequestStartedMs, now));
    if (state == QStringLiteral("fresh")) {
        releasePositionSource();
        applyFreshFix(latitude, longitude, accuracyM, hasAccuracy);
    } else {
        if (state == QStringLiteral("hint")
            && wasserspiegel::hint_is_newer(timestampMs, m_locationLastHintTimestampMs)) {
            applyHintOrStaleFix(latitude, longitude, accuracyM, timestampMs, hasAccuracy);
        }
        // A one-shot provider reply ends its request timer even if this update
        // is duplicate/stale/invalid; re-request the remaining attempt budget.
        scheduleLocationProviderRetry(generation);
    }
}

void AppController::onProviderTimeout(quint64 generation)
{
    if (generation != m_locationRequestGeneration || !m_positionSource)
        return;
    scheduleLocationProviderRetry(generation);
}

void AppController::scheduleLocationProviderRetry(quint64 generation)
{
    if (generation != m_locationRequestGeneration || !m_positionSource
        || m_locationProviderRetryPending)
        return;
    const qint64 elapsed = QDateTime::currentMSecsSinceEpoch() - m_locationAttemptStartedMs;
    const qint64 remaining = kLocationTimeoutMs - elapsed;
    if (remaining <= 0)
        return;
    m_locationProviderRetryPending = true;
    QTimer::singleShot(kLocationProviderRetryDelayMs, this, [this, generation]() {
        if (generation != m_locationRequestGeneration || !m_positionSource)
            return;
        m_locationProviderRetryPending = false;
        const qint64 elapsedNow = QDateTime::currentMSecsSinceEpoch() - m_locationAttemptStartedMs;
        const qint64 remainingNow = kLocationTimeoutMs - elapsedNow;
        if (remainingNow <= 0)
            return;
        m_positionSource->requestUpdate(static_cast<int>(remainingNow));
    });
}

void AppController::applyHintOrStaleFix(double latitude, double longitude, double accuracyM,
                                        qint64 timestampMs, bool hasAccuracy)
{
    const QString owner = m_locationOwner;
    if (owner.isEmpty())
        return;
    m_locationLastHintTimestampMs = timestampMs;
    m_locationPendingLatitude = latitude;
    m_locationPendingLongitude = longitude;
    setOwnerPosition(owner, latitude, longitude, accuracyM, hasAccuracy);
    setOwnerActiveFlags(owner, false, true, false, true);
    clearLocationError(owner);
    if (updateOwnerNearbyResults(owner, latitude, longitude)) {
        m_locationPendingLatitude = std::numeric_limits<double>::quiet_NaN();
        m_locationPendingLongitude = std::numeric_limits<double>::quiet_NaN();
    }
    emitLocationChanged(owner);
}

void AppController::applyFreshFix(double latitude, double longitude, double accuracyM,
                                  bool hasAccuracy)
{
    const QString owner = m_locationOwner;
    if (owner.isEmpty())
        return;
    m_locationPendingLatitude = latitude;
    m_locationPendingLongitude = longitude;
    setOwnerPosition(owner, latitude, longitude, accuracyM, hasAccuracy);

    if (updateOwnerNearbyResults(owner, latitude, longitude)) {
        clearPendingLocationFix();
        setOwnerActiveFlags(owner, false, false, false, false);
        clearLocationError(owner);
        emitLocationChanged(owner);
        return;
    }
    if (locationMetadataInFlight()) {
        m_locationPendingMetadata = true;
        setOwnerActiveFlags(owner, false, false, true, false);
        clearLocationError(owner);
        emitLocationChanged(owner);
        return;
    }
    setLocationError(owner, QStringLiteral("catalog_unavailable"),
                     tr("No station locations are available. Check your connection and try again."));
}

void AppController::onPositionTimeout(quint64 generation)
{
    if (generation != m_locationRequestGeneration || !m_positionSource)
        return;
    const QString owner = m_locationOwner;
    if (owner.isEmpty()) {
        releasePositionSource();
        return;
    }
    const bool hasHint = ownerUsingRecentHint(owner);
    const bool canAutoRetry = !m_locationAutoRetryUsed
        && (!hasHint || ownerHasResults(owner) || locationMetadataInFlight());
    if (canAutoRetry) {
        // The first Sailfish GeoClue request can miss the provider cold start;
        // retry once with a fresh source while preserving any hint/results.
        qDebug() << "Location lookup timed out; retrying once";
        m_locationAutoRetryUsed = true;
        releasePositionSource();
        ++m_locationRequestGeneration;
        startLocationSource(owner);
        return;
    }
    releasePositionSource();
    if (hasHint) {
        if (ownerHasResults(owner)) {
            clearPendingLocationFix();
            setOwnerActiveFlags(owner, false, false, false, true);
            clearLocationError(owner);
            emitLocationChanged(owner);
        } else if (locationMetadataInFlight()) {
            m_locationPendingMetadata = true;
            setOwnerActiveFlags(owner, false, false, true, true);
            emitLocationChanged(owner);
            maybeResolvePendingLocation();
        } else {
            setLocationError(owner, QStringLiteral("catalog_unavailable"),
                             tr("No station locations are available. Check your connection and try again."));
        }
    } else {
        setLocationError(owner, QStringLiteral("timeout"),
                         tr("Location request timed out. Check that Positioning is enabled for Wasserspiegel in Sailfish Settings and try again."));
    }
}

void AppController::onPositionError(quint64 generation, int errorCode)
{
    if (generation != m_locationRequestGeneration || !m_positionSource)
        return;
    if (errorCode == static_cast<int>(QGeoPositionInfoSource::NoError))
        return;
    const QString owner = m_locationOwner;
    const bool preserveHintMetadata = locationHintMetadataFallbackAvailable(owner);
    const bool preserveHintResults = m_locationAutoRetryUsed && !owner.isEmpty()
        && ownerUsingRecentHint(owner) && ownerHasResults(owner);
    releasePositionSource();
    if (owner.isEmpty()) {
        clearPendingLocationFix();
        return;
    }

    QString kind;
    QString message;
    if (errorCode == static_cast<int>(QGeoPositionInfoSource::AccessError)) {
        kind = QStringLiteral("permission");
        message = tr("Location permission was denied. Allow Positioning for Wasserspiegel in Sailfish Settings and try again.");
    } else if (errorCode == static_cast<int>(QGeoPositionInfoSource::ClosedError)) {
        kind = QStringLiteral("disabled");
        message = tr("Positioning is disabled. Enable Positioning for Wasserspiegel in Sailfish Settings and try again.");
    } else {
        kind = QStringLiteral("unavailable");
        message = tr("Location is unavailable. Check that Positioning is enabled for Wasserspiegel in Sailfish Settings and try again.");
    }

    if (preserveHintResults) {
        clearPendingLocationFix();
        setOwnerActiveFlags(owner, false, false, false, true);
        clearLocationError(owner);
        emitLocationChanged(owner);
        return;
    }
    if (preserveHintMetadata) {
        setOwnerErrorFields(owner, kind, message);
        m_locationPendingProviderError = true;
        m_locationPendingMetadata = true;
        setOwnerActiveFlags(owner, false, false, true, true);
        emitLocationChanged(owner);
        maybeResolvePendingLocation();
        return;
    }
    clearPendingLocationFix();
    setLocationError(owner, kind, message);
}
