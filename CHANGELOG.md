# Changelog

All notable changes are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added
- `--check-permissions` reports CoreGraphics access for the current process
  without requesting permissions.

### Changed
- Guide macOS 27.3 users to System & App Protection Override for remapping.
  Check event posting for the remapper and listening for `--watch` separately.
- Skip writes to idle scroll axes when reversing wheel direction. Preserve
  fractional deltas directly during direction changes and Shift + wheel.

## [0.1.1] - 2026-12-08

### Changed
- While waiting for permissions under launchd, the agent attempts to create
  the tap once per launch. Launchd retries about every 10 seconds.
- Skip extra-button events when no buttons are mapped. Pass continuous
  scrolling through immediately and normalize direction during the Shift +
  wheel rewrite.

### Fixed
- The log file (`~/Library/Logs/m720ctl.log`) no longer grows without limit:
  at startup, a log over 1 MB is trimmed to its newest 256 KB.

## [0.1.0] - 2026-11-09

### Added
- Shift + scroll wheel scrolls horizontally.
- Wheel tilt left/right switches to the desktop on the left/right (once per
  tilt); other sideways mouse scrolling is blocked by default.
- Mouse-wheel scroll direction independent of the system natural scrolling
  setting (`natural_scroll`, off by default).
- Optional remapping of extra mouse buttons to Mission Control, App Exposé,
  or desktop switching.
- `--watch` mode to inspect mouse events, `--print-config`.
- launchd login agent install/uninstall scripts.
