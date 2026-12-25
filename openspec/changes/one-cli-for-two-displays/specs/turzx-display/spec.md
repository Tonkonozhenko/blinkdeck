# Spec Delta

## MODIFIED Requirements

### Requirement: Panel colour correction
The system SHALL boost the saturation of the pixels it sends to the screen, so colours such as the Claude accent look on the panel as saturated as in the rendered screenshots. The correction SHALL apply only to the pixels sent to the device; rendered images and screenshots SHALL stay unchanged. A neutral setting SHALL send the rendered values unchanged.

#### Scenario: Accent colour on the panel
- **WHEN** the dashboard is shown with `turzx.saturation` set to the factor picked for this panel
- **THEN** the mascot and "CLAUDE" wordmark on the panel look as saturated as in `claude-external-display render turzx --demo` output viewed on a monitor

#### Scenario: Greys are preserved
- **WHEN** a pixel is grey, black or white
- **THEN** the value sent to the screen is the same as without correction

#### Scenario: Neutral setting
- **WHEN** `[turzx]` sets `saturation = 1.0`
- **THEN** every pixel is sent as the plain RGB565 truncation of the rendered colour

#### Scenario: Screenshots unaffected
- **WHEN** a screenshot is rendered with any `turzx.saturation`
- **THEN** it is identical to the one rendered with the neutral setting

## REMOVED Requirements

### Requirement: Configurable behavior
**Reason**: One file now holds the settings of all displays, see the capability `configuration`.
**Migration**: Move port, flip and brightness keys to the table `[turzx]`; `panel_saturation` is `saturation` there.
