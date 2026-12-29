## ADDED Requirements

### Requirement: Map pull-down menu offers Search water

The map pull-down menu SHALL include a **Search water** item that opens water search without changing the selected station, recents, favorite/cover state, or map viewport/preview, so Back returns to the preserved map.

#### Scenario: Open Search water from the map menu
- **WHEN** the user pulls down the map menu and taps Search water
- **THEN** the water search page opens with its favorite/cold-start suggested waters or catalog loading, the map's selected station/recents/preview are unchanged, and Back returns to the same map state

#### Scenario: Search water menu item is accessible/localized
- **WHEN** the map menu is shown in German or with assistive controls
- **THEN** the Search water item has a real German translation, is reachable from the native pull-down menu, and does not interrupt map pan/pinch or other menu actions
