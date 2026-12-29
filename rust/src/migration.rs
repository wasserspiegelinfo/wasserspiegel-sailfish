//! Pure legacy station-selection migration state machine.
//!
//! The old Spin API used PegelOnline UUIDs as station IDs; the new API uses
//! slugs and publishes the old UUIDs in `external_ids`. This module decides
//! how a persisted selection and recent list should be handled without I/O.

use crate::domain::StationSummary;

#[derive(Debug, Clone, PartialEq)]
pub struct RecentStation {
    pub id: String,
    pub name: String,
    pub water: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrationState {
    Resolved,
    Unresolved,
    Pending,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationResult {
    pub state: MigrationState,
    /// Some when a legacy UUID was resolved to a catalog station.
    pub resolved: Option<StationSummary>,
    /// Recent list suitable for display/persisting; unresolved legacy UUIDs
    /// are removed. When `catalog_applied` is false the caller must not
    /// overwrite persisted recents (legacy entries are only hidden).
    pub recents: Vec<RecentStation>,
    /// Stored recent list including positive UUID-to-slug rewrites while
    /// retaining unmatched legacy entries pending a complete refresh.
    pub persisted_recents: Vec<RecentStation>,
    /// True when a complete catalog was available and full cleanup may be persisted.
    pub catalog_applied: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FavoriteMigrationResult {
    /// Favorite records suitable for display/persisting; unresolved legacy
    /// UUIDs are hidden or removed as defined by `migrate_favorites`.
    pub favorites: Vec<RecentStation>,
    /// Stored favorite list including positive UUID-to-slug rewrites while
    /// retaining unmatched legacy entries pending a complete refresh.
    pub persisted_favorites: Vec<RecentStation>,
    /// True when a complete non-empty catalog was available and legacy
    /// cleanup may be persisted.
    pub catalog_applied: bool,
    /// True when legacy UUID favorites are still hidden pending a catalog.
    pub has_pending_legacy: bool,
}

/// Legacy station IDs are UUID-shaped: 8-4-4-4-12 hex characters.
pub fn is_legacy_uuid(id: &str) -> bool {
    let bytes = id.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    for (index, byte) in bytes.iter().enumerate() {
        match index {
            8 | 13 | 18 | 23 => {
                if *byte != b'-' {
                    return false;
                }
            }
            _ => {
                if !byte.is_ascii_hexdigit() {
                    return false;
                }
            }
        }
    }
    true
}

fn find_by_station_id(catalog: &[StationSummary], id: &str) -> Option<StationSummary> {
    catalog
        .iter()
        .find(|station| station.id.eq_ignore_ascii_case(id))
        .cloned()
}

fn find_by_external_id(catalog: &[StationSummary], external_id: &str) -> Option<StationSummary> {
    catalog
        .iter()
        .find(|station| {
            station.external_ids.iter().any(|mapping| {
                mapping.name.eq_ignore_ascii_case("pegelonline")
                    && mapping.id.eq_ignore_ascii_case(external_id)
            })
        })
        .or_else(|| {
            catalog.iter().find(|station| {
                station
                    .external_ids
                    .iter()
                    .any(|mapping| mapping.id.eq_ignore_ascii_case(external_id))
            })
        })
        .cloned()
}

fn migrate_recents(
    recents: &[RecentStation],
    catalog: Option<&[StationSummary]>,
    catalog_complete: bool,
) -> (Vec<RecentStation>, Vec<RecentStation>) {
    let mut display = Vec::with_capacity(recents.len());
    let mut persisted = Vec::with_capacity(recents.len());
    for recent in recents {
        if is_legacy_uuid(&recent.id) {
            if let Some(catalog) = catalog {
                if let Some(station) = find_by_external_id(catalog, &recent.id) {
                    let resolved = RecentStation {
                        id: station.id,
                        name: station.name,
                        water: station.water,
                    };
                    display.push(resolved.clone());
                    persisted.push(resolved);
                } else if catalog_complete {
                    // unresolved legacy recents are dropped once complete catalog is known
                } else {
                    // hide for display but retain for a complete refresh
                    persisted.push(recent.clone());
                }
            } else {
                persisted.push(recent.clone());
            }
            // while catalog is unknown, hide unresolved legacy recents for display
        } else {
            display.push(recent.clone());
            persisted.push(recent.clone());
        }
    }
    // Preserve order while deduplicating case-insensitively by resolved ID.
    (
        dedupe_recent_case_insensitive(display),
        dedupe_recent_case_insensitive(persisted),
    )
}

fn dedupe_recent_case_insensitive(items: Vec<RecentStation>) -> Vec<RecentStation> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        if seen.insert(item.id.to_ascii_lowercase()) {
            out.push(item);
        }
    }
    out
}

/// Resolve navigation metadata for a wire neighbor ID. Only authoritative
/// catalog/map metadata may change the request ID spelling; recent/favorite
/// hints may only fill missing display labels.
pub fn resolve_station_metadata(
    id: &str,
    authoritative: &[RecentStation],
    hints: &[RecentStation],
) -> Option<RecentStation> {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut found = false;
    let mut canonical_id = trimmed.to_string();
    let mut name = String::new();
    let mut water = String::new();

    let exact_auth = authoritative
        .iter()
        .find(|station| station.id.trim() == trimmed);
    let case_auth = authoritative.iter().find(|station| {
        !station.id.trim().is_empty() && station.id.trim().eq_ignore_ascii_case(trimmed)
    });
    if let Some(station) = exact_auth.or(case_auth) {
        found = true;
        canonical_id = station.id.trim().to_string();
        if !station.name.trim().is_empty() {
            name = station.name.clone();
        }
        if !station.water.trim().is_empty() {
            water = station.water.clone();
        }
    }

    for hint in hints {
        if !hint.id.trim().eq_ignore_ascii_case(trimmed) {
            continue;
        }
        found = true;
        if name.trim().is_empty() && !hint.name.trim().is_empty() {
            name = hint.name.clone();
        }
        if water.trim().is_empty() && !hint.water.trim().is_empty() {
            water = hint.water.clone();
        }
    }

    if found {
        Some(RecentStation {
            id: canonical_id,
            name,
            water,
        })
    } else {
        None
    }
}

/// Migrate favorite records. While no complete non-empty catalog is available,
/// legacy UUID entries are hidden without being dropped; once one is available
/// they resolve to slug IDs or are dropped, while non-legacy slug favorites are
/// kept even when absent from the catalog.
pub fn migrate_favorites(
    favorites: &[RecentStation],
    catalog: Option<&[StationSummary]>,
) -> FavoriteMigrationResult {
    migrate_favorites_with_completeness(favorites, catalog, true)
}

pub fn migrate_favorites_with_completeness(
    favorites: &[RecentStation],
    catalog: Option<&[StationSummary]>,
    catalog_complete: bool,
) -> FavoriteMigrationResult {
    let favorites: Vec<RecentStation> = favorites
        .iter()
        .filter(|f| crate::client::is_valid_station_id(&f.id))
        .cloned()
        .collect();
    let has_pending_legacy = favorites.iter().any(|f| is_legacy_uuid(&f.id));
    let Some(catalog) = catalog.filter(|catalog| !catalog.is_empty()) else {
        let visible = favorites
            .iter()
            .filter(|f| !is_legacy_uuid(&f.id))
            .cloned()
            .collect();
        return FavoriteMigrationResult {
            favorites: dedupe_recent_case_insensitive(visible),
            persisted_favorites: dedupe_recent_case_insensitive(favorites),
            catalog_applied: false,
            has_pending_legacy,
        };
    };

    let mut resolved = Vec::with_capacity(favorites.len());
    let mut persisted = Vec::with_capacity(favorites.len());
    let mut unresolved_legacy = false;
    for favorite in favorites {
        if is_legacy_uuid(&favorite.id) {
            if let Some(station) = find_by_external_id(catalog, &favorite.id) {
                let record = RecentStation {
                    id: station.id,
                    name: station.name,
                    water: station.water,
                };
                resolved.push(record.clone());
                persisted.push(record);
            } else if catalog_complete {
                // unresolved legacy favorites are dropped with a complete catalog
            } else {
                // Hide for display; keep persisted legacy favorites for the refresh.
                unresolved_legacy = true;
                persisted.push(favorite.clone());
            }
        } else if let Some(station) = find_by_station_id(catalog, &favorite.id) {
            let record = RecentStation {
                id: station.id,
                name: station.name,
                water: station.water,
            };
            resolved.push(record.clone());
            persisted.push(record);
        } else {
            resolved.push(favorite.clone());
            persisted.push(favorite.clone());
        }
    }
    FavoriteMigrationResult {
        favorites: dedupe_recent_case_insensitive(resolved),
        persisted_favorites: dedupe_recent_case_insensitive(persisted),
        catalog_applied: catalog_complete,
        has_pending_legacy: if catalog_complete {
            false
        } else {
            unresolved_legacy
        },
    }
}

/// Resolve a legacy station ID through the catalog. Returns None when no
/// complete non-empty catalog is available, when the ID is not legacy, or
/// when the catalog has no matching external ID.
pub fn resolve_legacy_station_id(
    id: &str,
    catalog: Option<&[StationSummary]>,
) -> Option<StationSummary> {
    if !is_legacy_uuid(id) {
        return None;
    }
    let catalog = catalog.filter(|catalog| !catalog.is_empty())?;
    find_by_external_id(catalog, id)
}

/// Merge last, recent, and favorite entries preserving source order, skipping
/// empty/legacy IDs, deduplicating case-insensitively, and capping at `limit`.
pub fn merge_quick_access(
    last: &[RecentStation],
    recents: &[RecentStation],
    favorites: &[RecentStation],
    limit: usize,
) -> Vec<RecentStation> {
    let mut out = Vec::with_capacity(limit.min(last.len() + recents.len() + favorites.len()));
    let mut seen = std::collections::HashSet::new();
    for item in last.iter().chain(recents.iter()).chain(favorites.iter()) {
        if out.len() >= limit {
            break;
        }
        if item.id.is_empty() || is_legacy_uuid(&item.id) {
            continue;
        }
        if seen.insert(item.id.to_ascii_lowercase()) {
            out.push(item.clone());
        }
    }
    out
}

pub fn migrate_selection(
    saved_id: &str,
    recents: &[RecentStation],
    catalog: Option<&[StationSummary]>,
) -> MigrationResult {
    migrate_selection_with_completeness(saved_id, recents, catalog, true)
}

pub fn migrate_selection_with_completeness(
    saved_id: &str,
    recents: &[RecentStation],
    catalog: Option<&[StationSummary]>,
    catalog_complete: bool,
) -> MigrationResult {
    if saved_id.is_empty() || !is_legacy_uuid(saved_id) {
        let catalog_applied = catalog.is_some() && catalog_complete;
        let (recents, persisted_recents) = migrate_recents(recents, catalog, catalog_complete);
        return MigrationResult {
            state: MigrationState::Resolved,
            resolved: None,
            recents,
            persisted_recents,
            catalog_applied,
        };
    }

    let Some(catalog) = catalog else {
        let (recents, persisted_recents) = migrate_recents(recents, None, false);
        return MigrationResult {
            state: MigrationState::Pending,
            resolved: None,
            recents,
            persisted_recents,
            catalog_applied: false,
        };
    };

    let resolved = find_by_external_id(catalog, saved_id);
    let (recents, persisted_recents) = migrate_recents(recents, Some(catalog), catalog_complete);
    MigrationResult {
        state: if resolved.is_some() {
            MigrationState::Resolved
        } else if catalog_complete {
            MigrationState::Unresolved
        } else {
            MigrationState::Pending
        },
        resolved,
        recents,
        persisted_recents,
        catalog_applied: catalog_complete,
    }
}

#[cfg(test)]
mod metadata_tests {
    use super::*;

    fn record(id: &str, name: &str, water: &str) -> RecentStation {
        RecentStation {
            id: id.into(),
            name: name.into(),
            water: water.into(),
        }
    }

    #[test]
    fn metadata_hint_never_changes_wire_id_spelling() {
        let hints = vec![record("RHEIN-MANNHEIM", "Old name", "Old water")];
        let resolved = resolve_station_metadata("rhein-mannheim", &[], &hints).unwrap();
        assert_eq!(resolved.id, "rhein-mannheim");
        assert_eq!(resolved.name, "Old name");
        assert_eq!(resolved.water, "Old water");
    }

    #[test]
    fn authoritative_metadata_canonicalizes_id_and_prefers_labels() {
        let authoritative = vec![record("rhein-speyer", "SPEYER", "RHEIN")];
        let hints = vec![record("RHEIN-SPEYER", "Hint name", "Hint water")];
        let resolved = resolve_station_metadata("Rhein-Speyer", &authoritative, &hints).unwrap();
        assert_eq!(resolved.id, "rhein-speyer");
        assert_eq!(resolved.name, "SPEYER");
        assert_eq!(resolved.water, "RHEIN");

        let exact = vec![
            record("RHEIN-MANNHEIM", "Upper", "RHEIN"),
            record("rhein-mannheim", "Lower", "RHEIN"),
        ];
        let resolved = resolve_station_metadata("rhein-mannheim", &exact, &[]).unwrap();
        assert_eq!(resolved.name, "Lower");
    }

    #[test]
    fn metadata_resolution_returns_none_when_nothing_matches() {
        let hints = vec![record("rhein-worms", "WORMS", "RHEIN")];
        assert!(resolve_station_metadata("rhein-speyer", &[], &hints).is_none());
        assert!(resolve_station_metadata("  ", &[], &hints).is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ExternalId;

    fn station(id: &str, provider: &str, ext: &str) -> StationSummary {
        StationSummary {
            id: id.into(),
            name: id.to_uppercase(),
            water: "RIVER".into(),
            km: f64::NAN,
            latitude: f64::NAN,
            longitude: f64::NAN,
            external_ids: vec![ExternalId {
                name: provider.into(),
                id: ext.into(),
            }],
        }
    }

    fn recent(id: &str) -> RecentStation {
        RecentStation {
            id: id.into(),
            name: "OLD".into(),
            water: "RIVER".into(),
        }
    }

    const UUID: &str = "57090802-c51a-4d09-8340-b4453cd0e1f5";

    #[test]
    fn uuid_pattern_detection() {
        assert!(is_legacy_uuid(UUID));
        assert!(is_legacy_uuid("57090802-C51A-4D09-8340-B4453CD0E1F5"));
        assert!(!is_legacy_uuid("rhein-mannheim"));
        assert!(!is_legacy_uuid("57090802-c51a-4d09-8340-b4453cd0e1f"));
        assert!(!is_legacy_uuid("57090802-c51a-4d09-8340-b4453cd0e1f5x"));
        assert!(!is_legacy_uuid("57090802c51a4d098340b4453cd0e1f5"));
    }

    #[test]
    fn resolves_legacy_selection_and_recents() {
        let catalog = vec![
            station("rhein-mannheim", "pegelonline", UUID),
            station("rhein-other", "other", "other-uuid"),
        ];
        let recents = vec![
            recent(UUID),
            recent("rhein-other"),
            recent("00000000-0000-0000-0000-000000000000"),
        ];
        let result = migrate_selection(UUID, &recents, Some(catalog.as_slice()));
        assert_eq!(result.state, MigrationState::Resolved);
        assert_eq!(result.resolved.as_ref().unwrap().id, "rhein-mannheim");
        assert!(result.catalog_applied);
        assert_eq!(result.recents.len(), 2);
        assert_eq!(result.recents[0].id, "rhein-mannheim");
        assert_eq!(result.recents[1].id, "rhein-other");
    }

    #[test]
    fn prefers_pegelonline_mapping() {
        let catalog = vec![
            station("other-match", "other", UUID),
            station("rhein-mannheim", "pegelonline", UUID),
        ];
        let result = migrate_selection(UUID, &[], Some(catalog.as_slice()));
        assert_eq!(result.resolved.unwrap().id, "rhein-mannheim");
    }

    #[test]
    fn resolves_legacy_uuid_case_insensitively() {
        let catalog = vec![station("rhein-mannheim", "pegelonline", UUID)];
        let upper = UUID.to_ascii_uppercase();
        let result = migrate_selection(&upper, &[recent(&upper)], Some(catalog.as_slice()));
        assert_eq!(result.state, MigrationState::Resolved);
        assert_eq!(result.resolved.unwrap().id, "rhein-mannheim");
        assert_eq!(result.recents[0].id, "rhein-mannheim");
        assert!(result.catalog_applied);
    }

    #[test]
    fn unresolved_legacy_selection_when_catalog_loaded() {
        let catalog = vec![station("rhein-mannheim", "pegelonline", "different")];
        let result = migrate_selection(UUID, &[recent(UUID)], Some(catalog.as_slice()));
        assert_eq!(result.state, MigrationState::Unresolved);
        assert!(result.resolved.is_none());
        assert!(result.recents.is_empty());
        assert!(result.catalog_applied);
    }

    #[test]
    fn pending_when_catalog_not_loaded() {
        let result = migrate_selection(UUID, &[recent(UUID), recent("rhein-mannheim")], None);
        assert_eq!(result.state, MigrationState::Pending);
        assert!(result.resolved.is_none());
        assert!(!result.catalog_applied);
        // legacy recents are hidden for display while catalog is unavailable
        assert_eq!(result.recents.len(), 1);
        assert_eq!(result.recents[0].id, "rhein-mannheim");
    }

    #[test]
    fn non_legacy_selection_is_already_resolved_and_cleans_recents() {
        let catalog = vec![station("rhein-mannheim", "pegelonline", UUID)];
        let result = migrate_selection(
            "rhein-mannheim",
            &[recent(UUID), recent("bonn")],
            Some(catalog.as_slice()),
        );
        assert_eq!(result.state, MigrationState::Resolved);
        assert!(result.resolved.is_none());
        assert!(result.catalog_applied);
        assert_eq!(result.recents[0].id, "rhein-mannheim");
        assert_eq!(result.recents[1].id, "bonn");
    }

    #[test]
    fn stale_catalog_keeps_unresolved_legacy_pending_but_resolves_positive_matches() {
        let stale_catalog = vec![station("bonn", "pegelonline", "other-uuid")];
        let recents = [recent(UUID), recent("bonn")];
        let pending = migrate_selection_with_completeness(
            UUID,
            &recents,
            Some(stale_catalog.as_slice()),
            false,
        );
        assert_eq!(pending.state, MigrationState::Pending);
        assert!(pending.resolved.is_none());
        assert!(!pending.catalog_applied);
        assert_eq!(pending.recents.len(), 1);
        assert_eq!(pending.recents[0].id, "bonn");
        assert_eq!(
            pending
                .persisted_recents
                .iter()
                .map(|r| r.id.as_str())
                .collect::<Vec<_>>(),
            vec![UUID, "bonn"]
        );

        let fresh_catalog = vec![station("rhein-mannheim", "pegelonline", UUID)];
        let resolved = migrate_selection_with_completeness(
            UUID,
            &recents,
            Some(fresh_catalog.as_slice()),
            true,
        );
        assert_eq!(resolved.state, MigrationState::Resolved);
        assert!(resolved.catalog_applied);
        assert_eq!(resolved.resolved.unwrap().id, "rhein-mannheim");

        let positive_cache = migrate_selection_with_completeness(
            UUID,
            &recents,
            Some(fresh_catalog.as_slice()),
            false,
        );
        assert_eq!(positive_cache.state, MigrationState::Resolved);
        assert!(!positive_cache.catalog_applied);
        assert_eq!(positive_cache.resolved.unwrap().id, "rhein-mannheim");
        assert_eq!(positive_cache.recents[0].id, "rhein-mannheim");
        assert_eq!(positive_cache.persisted_recents[0].id, "rhein-mannheim");

        let favorites = [favorite(UUID, "OLD"), favorite("bonn", "BONN")];
        let stale_favorites =
            migrate_favorites_with_completeness(&favorites, Some(stale_catalog.as_slice()), false);
        assert!(!stale_favorites.catalog_applied);
        assert!(stale_favorites.has_pending_legacy);
        assert_eq!(stale_favorites.favorites.len(), 1);
        assert_eq!(stale_favorites.favorites[0].id, "bonn");
        assert_eq!(
            stale_favorites
                .persisted_favorites
                .iter()
                .map(|f| f.id.as_str())
                .collect::<Vec<_>>(),
            vec![UUID, "bonn"]
        );

        let matched_favorites = migrate_favorites_with_completeness(
            &[favorite(UUID, "OLD")],
            Some(fresh_catalog.as_slice()),
            false,
        );
        assert!(!matched_favorites.catalog_applied);
        assert!(!matched_favorites.has_pending_legacy);
        assert_eq!(matched_favorites.favorites[0].id, "rhein-mannheim");
        assert_eq!(
            matched_favorites.persisted_favorites[0].id,
            "rhein-mannheim"
        );
    }

    #[test]
    fn empty_selection_is_resolved() {
        let result = migrate_selection("", &[], None);
        assert_eq!(result.state, MigrationState::Resolved);
        assert!(result.resolved.is_none());
        assert!(!result.catalog_applied);
    }

    fn favorite(id: &str, name: &str) -> RecentStation {
        RecentStation {
            id: id.into(),
            name: name.into(),
            water: "RIVER".into(),
        }
    }

    #[test]
    fn favorites_migrate_legacy_ids_case_insensitively_and_dedupe() {
        let catalog = vec![
            station("other-match", "other", UUID),
            station("rhein-mannheim", "pegelonline", UUID),
            station("bonn", "pegelonline", "other-uuid"),
        ];
        let favorites = vec![
            favorite(&UUID.to_ascii_uppercase(), "OLD"),
            favorite("Rhein-Mannheim", "DUP"),
            favorite("BONN", "DUP"),
            favorite("bonn", "BONN"),
            favorite("kept-slug", "KEPT"),
        ];
        let result = migrate_favorites(&favorites, Some(catalog.as_slice()));
        assert!(result.catalog_applied);
        assert!(!result.has_pending_legacy);
        assert_eq!(
            result
                .favorites
                .iter()
                .map(|f| f.id.as_str())
                .collect::<Vec<_>>(),
            vec!["rhein-mannheim", "bonn", "kept-slug"]
        );
        // pegelonline mapping wins and slug case is canonicalized.
        assert_eq!(result.favorites[0].name, "RHEIN-MANNHEIM");
        // Non-legacy slug absent from catalog is retained.
        assert!(result.favorites.iter().any(|f| f.id == "kept-slug"));
    }

    #[test]
    fn favorites_drop_malformed_ids() {
        let catalog = vec![station("bonn", "pegelonline", "other-uuid")];
        let favorites = vec![
            favorite("bad/id", "BAD"),
            favorite("a b", "BAD"),
            favorite("missing-slug", "MISSING"),
        ];
        let result = migrate_favorites(&favorites, Some(catalog.as_slice()));
        assert_eq!(
            result
                .favorites
                .iter()
                .map(|f| f.id.as_str())
                .collect::<Vec<_>>(),
            vec!["missing-slug"]
        );
    }

    #[test]
    fn favorites_pending_hides_legacy_without_rewriting() {
        let favorites = vec![favorite(UUID, "OLD"), favorite("bonn", "BONN")];
        let pending = migrate_favorites(&favorites, None);
        assert!(!pending.catalog_applied);
        assert!(pending.has_pending_legacy);
        assert_eq!(pending.favorites.len(), 1);
        assert_eq!(pending.favorites[0].id, "bonn");

        let empty_catalog = migrate_favorites(&favorites, Some(&[]));
        assert_eq!(empty_catalog, pending);
    }

    #[test]
    fn favorites_drop_unresolved_legacy_only_with_usable_catalog() {
        let catalog = vec![station("bonn", "pegelonline", "different")];
        let favorites = vec![favorite(UUID, "OLD"), favorite("missing-slug", "MISSING")];
        let result = migrate_favorites(&favorites, Some(catalog.as_slice()));
        assert!(result.catalog_applied);
        assert!(!result.has_pending_legacy);
        assert_eq!(result.favorites.len(), 1);
        assert_eq!(result.favorites[0].id, "missing-slug");
    }

    #[test]
    fn resolve_legacy_station_id_handles_pending_and_uppercase() {
        let catalog = vec![station("rhein-mannheim", "pegelonline", UUID)];
        let resolved =
            resolve_legacy_station_id(&UUID.to_ascii_uppercase(), Some(catalog.as_slice()))
                .unwrap();
        assert_eq!(resolved.id, "rhein-mannheim");
        assert!(resolve_legacy_station_id(UUID, None).is_none());
        assert!(resolve_legacy_station_id(UUID, Some(&[])).is_none());
        assert!(resolve_legacy_station_id("rhein-mannheim", Some(catalog.as_slice())).is_none());
    }

    #[test]
    fn merge_quick_access_orders_dedupes_and_caps_case_insensitively() {
        let last = vec![favorite("last", "LAST")];
        let recents = vec![
            favorite("LAST", "DUP"),
            favorite("recent-a", "A"),
            favorite("recent-b", "B"),
        ];
        let favorites = vec![
            favorite("RECENT-A", "DUP"),
            favorite("fav-a", "FAV"),
            favorite("fav-b", "FAV2"),
        ];
        let merged = merge_quick_access(&last, &recents, &favorites, 3);
        assert_eq!(
            merged.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(),
            vec!["last", "recent-a", "recent-b"]
        );
        let merged = merge_quick_access(&[], &[], &favorites, 3);
        assert_eq!(merged.len(), 3);
        assert_eq!(merged[0].id, "RECENT-A");
        assert_eq!(merged[1].id, "fav-a");
        assert_eq!(merged[2].id, "fav-b");
        assert!(merge_quick_access(&[], &[], &[], 3).is_empty());
        assert!(merge_quick_access(&last, &recents, &favorites, 0).is_empty());
    }
}
