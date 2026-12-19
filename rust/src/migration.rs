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
    /// True when the catalog was available and recent cleanup may be persisted.
    pub catalog_applied: bool,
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
) -> Vec<RecentStation> {
    let mut out = Vec::with_capacity(recents.len());
    for recent in recents {
        if is_legacy_uuid(&recent.id) {
            if let Some(catalog) = catalog {
                if let Some(station) = find_by_external_id(catalog, &recent.id) {
                    out.push(RecentStation {
                        id: station.id,
                        name: station.name,
                        water: station.water,
                    });
                }
                // unresolved legacy recents are dropped once catalog is known
            }
            // while catalog is unknown, hide unresolved legacy recents for display
        } else {
            out.push(recent.clone());
        }
    }
    // Preserve order while deduplicating by resolved ID.
    let mut seen = std::collections::HashSet::new();
    out.retain(|recent| seen.insert(recent.id.clone()));
    out
}

pub fn migrate_selection(
    saved_id: &str,
    recents: &[RecentStation],
    catalog: Option<&[StationSummary]>,
) -> MigrationResult {
    if saved_id.is_empty() || !is_legacy_uuid(saved_id) {
        let catalog_applied = catalog.is_some();
        let recents = migrate_recents(recents, catalog);
        return MigrationResult {
            state: MigrationState::Resolved,
            resolved: None,
            recents,
            catalog_applied,
        };
    }

    let Some(catalog) = catalog else {
        return MigrationResult {
            state: MigrationState::Pending,
            resolved: None,
            recents: migrate_recents(recents, None),
            catalog_applied: false,
        };
    };

    let resolved = find_by_external_id(catalog, saved_id);
    let recents = migrate_recents(recents, Some(catalog));
    MigrationResult {
        state: if resolved.is_some() {
            MigrationState::Resolved
        } else {
            MigrationState::Unresolved
        },
        resolved,
        recents,
        catalog_applied: true,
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
    fn empty_selection_is_resolved() {
        let result = migrate_selection("", &[], None);
        assert_eq!(result.state, MigrationState::Resolved);
        assert!(result.resolved.is_none());
        assert!(!result.catalog_applied);
    }
}
