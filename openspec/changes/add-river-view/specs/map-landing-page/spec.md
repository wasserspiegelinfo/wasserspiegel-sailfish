## ADDED Requirements

### Requirement: Map station preview offers River view without committing selection

The map station preview card SHALL offer a River view action for a previewed station whose water is non-empty, opening the River view for that water without committing the station as saved last/recent or changing map viewport/preview, so Back returns to the preserved map state. The action SHALL be unavailable/hidden when no river name is known, SHALL meet touch-target/accessibility requirements, and SHALL have German translations.

#### Scenario: River view from a map preview
- **WHEN** the user has a station previewed on the map and activates River view
- **THEN** River view opens for the previewed station's water, saved/recent stations are unchanged, and Back returns to the map with the same viewport and preview station

#### Scenario: Preview without river name omits/disables River view
- **WHEN** a previewed station has no usable water name
- **THEN** the River view action is disabled or absent and no river request is started from it

#### Scenario: Map legend/menu and touch targets remain intact
- **WHEN** the preview card is shown in portrait/German or with assistive controls
- **THEN** the new action has an accessible name, meets touch-target sizing, has a real German translation, and does not break the existing preview card actions or map gestures
