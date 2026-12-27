## ADDED Requirements

### Requirement: Map station preview offers River view without committing selection

The map station preview card SHALL show only the station name in its title and label its River view action with the previewed station's non-empty river name. Activating it SHALL open River view for that water without committing selection or changing map viewport/preview, with the action unavailable/hidden when water is unknown and accessible/localized.

#### Scenario: River view from a map preview
- **WHEN** the user previews a station (for example `BESIGHEIM WEHR UP` on `NECKAR`) and activates the river-name button (`NECKAR`)
- **THEN** the card title shows only the station name, River view opens for `NECKAR`, saved/recent stations are unchanged, and Back returns to the map with the same viewport and preview station

#### Scenario: Preview without river name omits/disables River view
- **WHEN** a previewed station has no usable water name
- **THEN** the River view action is disabled or absent and no river request is started from it

#### Scenario: Map legend/menu and touch targets remain intact
- **WHEN** the preview card is shown in portrait/German or with assistive controls
- **THEN** the new action has an accessible name, meets touch-target sizing, has a real German translation, and does not break the existing preview card actions or map gestures
