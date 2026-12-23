# ADR 0003: license

Status: accepted (2026-12-23)

## Decision
All of DockPlus is GPL-3.0-or-later (`LICENSE`).

## Why
- GNOME extensions must be under GPL-compatible terms (extensions.gnome.org review guidelines).
- libcosmic pulls `cosmic-panel-config` and `cosmic-settings-config` into the COSMIC apps: both are GPL-3.0, so a built
  COSMIC app is GPL-3.0 whatever our own code says. One license for everything is simpler than one per shell.
- A changed copy that is shared must stay open.

## Consequences
- New dependencies must be compatible with GPL-3.0 (MIT, BSD, Apache-2.0, MPL-2.0, LGPL are; GPL-2.0-only is not).
- A paid or differently licensed build (Mac) stays possible for the copyright holder's own code; code from contributors
  would need their permission. Pricing is still open.
