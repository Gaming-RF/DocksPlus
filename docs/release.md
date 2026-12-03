# Release checklist

What ships where, and the commands. Every step except macOS runs on Linux; CI (`release` job) builds the
packages and runs the clean-install gate on every push.

| Channel | Build | Check before upload |
|---|---|---|
| extensions.gnome.org | `just package-ego` → `dist-pkg/<uuid>.shell-extension.zip` | `just e2e`; EGO review rules: no compiled schemas, disable() undoes all, `unlock-dialog` justified (status pill only) |
| .deb (Ubuntu 24.04+) | `just package-deb` | `just clean-install` (gate: < 2 min to a working setup) |
| .rpm (Fedora 41+) | `rpmbuild -bb packaging/linux/dockplus.spec` (source tarball = `git archive`) | install in a Fedora VM, `dockplus preset` |
| Flathub (Files only) | `packaging/flatpak/io.github.gaming_rf.DockPlus.Files.yml` + cargo-sources.json | `flatpak-builder --user --install`, `appstreamcli validate` |
| macOS | `scripts/release-mac.sh <version>` on the release Mac | Gatekeeper `spctl`, Sparkle update from the previous version |

## Every release
1. Bump `version` in `Cargo.toml`, `gnome/files-app/Cargo.toml`, `packaging/linux/dockplus.spec`, the metainfo `<release>`,
   and `metadata.json` "version-name" if set.
2. `just lint && just test && just e2e && just files-smoke && just cosmic-smoke && just clean-install`.
3. Translations: `just pot`; translators send `po/<lang>.po`, listed in `po/LINGUAS`; `node build.mjs` compiles them.
4. Tag `vX.Y.Z`, attach `.deb`, `.rpm`, DMG, EGO zip; publish the appcast.

## One-time setup
- Sparkle: `generate_keys` on the release Mac; put the public key in `macos/project.yml` (`SUPublicEDKey`).
- Notary: `xcrun notarytool store-credentials dockplus`.
- Flathub: submit the manifest to flathub/flathub as a new-app PR.
- Face unlock is never set up by a package: users follow `packaging/linux/pam/README.md` (ADR 0006).
