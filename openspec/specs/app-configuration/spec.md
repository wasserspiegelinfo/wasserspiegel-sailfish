# app-configuration Specification

## Purpose
Defines application API configuration after the backend migration: working defaults for `https://api.wasserspiegel.info`, removal of bearer-token requirements, migration of legacy persisted settings, and connection testing.

## Requirements

### Requirement: App defaults to the new public API without configuration

A fresh install SHALL default its API base URL to `https://api.wasserspiegel.info` and SHALL be considered configured on first launch without requiring a URL or token entry.

#### Scenario: Fresh install opens ready to use
- **WHEN** the app launches with no persisted settings
- **THEN** the active API base is `https://api.wasserspiegel.info`, configuration is marked complete, and no setup banner blocks the map landing screen or dashboard

#### Scenario: Build-time default override
- **WHEN** the build supplies a custom default API URL such as a self-hosted deployment
- **THEN** that URL is used as the default while still allowing runtime override in Settings

### Requirement: Public reads require no API token in app configuration
The app SHALL NOT require, send, or expose an API token for public station and summary reads; the token field, token build default, token setting, and bearer header SHALL be removed from the user-facing configuration and network code.

#### Scenario: Settings shows URL only
- **WHEN** the user opens the Settings page
- **THEN** only the API URL field and its save/test action are shown and no API token field is present

#### Scenario: Requests succeed without token settings
- **WHEN** the app fetches stations or a station summary with no token stored
- **THEN** the requests are sent unauthenticated and succeed against the public API

### Requirement: Legacy persisted API settings are migrated
On startup the app SHALL ignore and clear legacy persisted API settings from the Spin backend, including the old Fermyon URL and API token, and SHALL use the new default URL under a new settings key unless the user has saved a new-format URL override.

#### Scenario: Upgrade from Spin-era settings
- **WHEN** the app starts with persisted `api/base` pointing to the legacy Fermyon URL and a persisted `api/token`
- **THEN** the legacy values are cleared, the new default URL is active, and no bearer token is loaded or sent

#### Scenario: Only real URL overrides are persisted
- **WHEN** the user saves an empty URL or the same URL as the compiled default
- **THEN** any stored `api/url` override is removed and the default URL is used rather than freezing the current default in settings

#### Scenario: New-format URL override persists
- **WHEN** the user saves a custom API URL different from the default and restarts the app
- **THEN** the custom URL override is loaded as the active API base instead of the default

#### Scenario: Invalid persisted override falls back safely
- **WHEN** a stored `api/url` override is not a valid HTTPS URL at startup
- **THEN** the app falls back to the default URL, clears or ignores the invalid override, and surfaces a visible configuration notice

### Requirement: Connection test validates the configured URL

The Settings action SHALL test the configured API URL against the public station endpoint without requiring a token, report success with the number of available stations on HTTP 200, and report the error message on invalid URL, network failure, rate limiting, or server failure while preserving the previously working client on failure; on success it SHALL refresh the current dashboard and reload the map overview with the new client.

#### Scenario: Successful connection test
- **WHEN** the user saves a reachable API URL and runs the connection test
- **THEN** the app reports success including the total number of stations from the response, refreshes the current dashboard if a station is selected, and starts a fresh map overview load with the new client

#### Scenario: Client swap during in-flight map fetch
- **WHEN** a connection test succeeds while the previous client's map overview fetch is still in flight
- **THEN** the stale overview result is discarded, the map loading state is reset, and a new overview fetch starts with the new client instead of leaving old-server data stuck

#### Scenario: Invalid URL or unreachable server
- **WHEN** the configured URL is not HTTPS or the network request fails
- **THEN** the connection test reports the failure message, the previous valid client configuration remains active, and the invalid override is not persisted

### Requirement: Configuration errors are surfaced without token-related prompts

The app SHALL show a configuration banner or settings guidance only when the configured API URL is invalid or no working client can be created; ordinary network/request failures on a valid URL SHALL be shown as scoped request errors, and the app SHALL NOT request an API token or treat a missing token as a configuration error.

#### Scenario: Invalid API URL saved
- **WHEN** the user saves an invalid API base URL
- **THEN** the app shows a configuration error pointing to Settings and does not crash or send requests to the invalid URL

#### Scenario: Public read error is not reported as missing credentials
- **WHEN** a public station request fails with a non-authentication error
- **THEN** the app displays the relevant network/server/not-found/rate-limit error using the stable error category without prompting for a token

#### Scenario: Valid URL request failure is not global misconfiguration
- **WHEN** a public request fails with a network, server, rate-limit, or non-configuration not-found error on a valid configured URL
- **THEN** the app displays the relevant error in the affected screen using the stable error category without toggling the global configuration banner or prompting for a token

#### Scenario: Unavailable overview endpoint on an older server stays scoped
- **WHEN** the map overview request returns route-not-found on a valid API base whose station endpoint works
- **THEN** the map shows the scoped unavailable-overview notice and catalog fallback without setting global configuration mode or creating a Settings-banner loop

### Requirement: UI copy and documentation reference the new API
User-facing Settings placeholder/help text, Dashboard configuration-banner text, About/data-source copy where applicable, German translations, README, environment examples, Taskfile descriptions/preconditions, and build-engine credential forwarding SHALL reference the new `https://api.wasserspiegel.info` API and omit removed token configuration.

#### Scenario: Documentation and examples match new configuration
- **WHEN** a contributor follows README or `env.example` to configure a build
- **THEN** the documented API URL is the new service, no token variable is required, and the README notes re-running engine setup after removing forwarded variables

#### Scenario: Live tests and smoke test use token-free configuration
- **WHEN** `task test:live` or `task smoke` runs
- **THEN** it requires only `WASSERSPIEGEL_API` (defaulting to the new API when applicable) and never reads or requires `WASSERSPIEGEL_TOKEN`

#### Scenario: German translations are updated
- **WHEN** new or changed user-facing strings are added
- **THEN** `translations/harbour-wasserspiegel-de.ts` contains German translations for them rather than leaving untranslated placeholders
