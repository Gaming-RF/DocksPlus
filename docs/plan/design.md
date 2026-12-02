# Design system

Tokens: `design/tokens.json` → generated Swift + CSS + TS (`just gen`). Never hand-edit `gen/`.

## Material
| Context | macOS 26 | macOS 14–15 | GNOME |
|---|---|---|---|
| Panels, cards, dock | `.glassEffect()` | NSVisualEffectView (.hudWindow/.popover) | Shell.BlurEffect + translucent theme fill |
| Island | solid black (matches notch) | solid black | solid black pill |
| Snap preview, size grid | glass | frosted | blur + 1px accent border |

## Motion
- One spring: response 0.35 s, damping 0.86 (no overshoot). SwiftUI `.spring(response:dampingFraction:)`;
  GNOME Clutter timeline with matching critically damped curve.
- Glide/Jump switch turns animation off everywhere; respects Reduce Motion.
- Signature moves: Downloads hop (one 6pt bounce), press-and-hold tile→card growth, island expanding from notch width.

## Type and size
- System fonts only (SF Pro/Mono; Cantarell or Inter + mono on GNOME).
- Tabular figures, fixed-width slots: menu items and timers never change width.
- Widget sizes (pt): S 170×170, M 364×170, L 364×382, XL 760×382; GNOME scales by display factor.
- Radii: cards 22, tiles 14, controls 8.

## Appearance and icons
- Light, Dark; on Tahoe also Clear and Tinted for widgets. GNOME follows system scheme + accent.
- One accent colour from the system unless overridden.
- SF Symbols on Mac, Adwaita symbolic on GNOME, mapped in `catalog/icons.toml`.
- App icon: original simple black-and-white glyph (open decision).
