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

## Automatic (GitHub releases)
`.github/workflows/release.yml` runs after CI passes on a push to `main`. It looks at the commits since the last `vX.Y.Z` tag:

| Commits | Next version |
|---|---|
| `feat:` | minor (0.1.0 → 0.2.0) |
| only `fix:` / `perf:` | patch (0.1.0 → 0.1.1) |
| `type!:` or a `BREAKING CHANGE:` footer | major (minor while at 0.x) |
| only `docs:`, `chore:`, `ci:`, `test:`… | no release |

It builds the .deb and the extension zip with that version, runs the clean-install gate, then tags the commit and publishes
both with notes from the commit subjects and `SHA256SUMS`. The first release takes the version in `Cargo.toml`.
- See what is next: `just release-plan` (needs the tags: `git fetch --tags`).
- The version in the files is not bumped in git: the tag is what counts, `scripts/set-version.sh` writes it when building.
- Going to 1.0.0 is a decision, so it is by hand: create that release on GitHub with the tag `v1.0.0`; later ones count from it.
- If publishing fails, re-run the workflow's failed jobs on GitHub.

## By hand
1. rpm, Flathub and macOS: check out the tag, `scripts/set-version.sh X.Y.Z`, then build as in the table above; attach the
   `.rpm` and DMG to the release and publish the appcast.
2. extensions.gnome.org: upload the zip from the release.
3. Translations: `just pot`; translators send `po/<lang>.po`, listed in `po/LINGUAS`; `node build.mjs` compiles them.

## One-time setup
- Sparkle: `generate_keys` on the release Mac; put the public key in `macos/project.yml` (`SUPublicEDKey`).
- Notary: `xcrun notarytool store-credentials dockplus`.
- Flathub: submit the manifest to flathub/flathub as a new-app PR.
- Face unlock is never set up by a package: users follow `packaging/linux/pam/README.md` (ADR 0006).
