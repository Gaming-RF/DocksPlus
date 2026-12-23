# DockPlus

One app for a dock, a dynamic island, desktop widgets, menu bar items, window tiling, a clipboard history,
a file manager and face unlock, on GNOME, COSMIC and macOS. All of it shares one Rust core.

Every part can be switched on or off. Dock, Island and MenuBar are on by default.

| | GNOME 46–48 | COSMIC | macOS 14+ |
|---|---|---|---|
| Status | ready to try | ready to try | in development, no download yet |
| Install | [.deb](#ubuntu-2404-or-newer) or [from source](#other-linux-from-source) | [from source](#other-linux-from-source) | [build it yourself](#macos-developers) |

## Install

### Ubuntu 24.04 or newer
For GNOME on a 64-bit Intel/AMD PC. On anything else, install [from source](#other-linux-from-source).

1. Download `dockplus_<version>_amd64.deb` from the [latest release](https://github.com/Gaming-RF/DocksPlus/releases/latest).
2. Install it:
   ```sh
   cd ~/Downloads
   sudo apt install ./dockplus_*_amd64.deb
   ```
3. Log out and back in, so GNOME finds the extension. Then turn it on:
   ```sh
   gnome-extensions enable dockplus@gaming-rf.github.io
   ```
4. Pick a starting setup in the welcome window.

To check the download first, put `SHA256SUMS` from the same release next to it and run
`sha256sum -c --ignore-missing SHA256SUMS`.

### Other Linux, from source
Works on Ubuntu, Fedora and Arch based systems, with GNOME or COSMIC. It installs into your home folder.

1. Install Rust 1.88 or newer from [rustup.rs](https://rustup.rs), then open a new terminal.
2. Build and install (the first build takes a while, longest on COSMIC):
   ```sh
   git clone https://github.com/Gaming-RF/DocksPlus.git
   cd DocksPlus
   ./install.sh --deps
   ```
   `--deps` installs the build packages with sudo (apt, dnf or pacman). The rest runs without root.
3. Log out and back in.
   - **GNOME:** DockPlus starts by itself. Pick a starting setup in the welcome window.
   - **COSMIC:** add the DockPlus applets in Settings → Desktop → Panel → Applets. For the dock, island and widgets
     too, run `./install.sh --cosmic-shell`.

`./install.sh --help` lists every option.

### macOS (developers)
There is no signed app yet. With Rust and the Xcode Command Line Tools, `just mac-dev` builds and opens an unsigned one.

## After installing
- Change everything in **DockPlus Settings** (app menu, or `dockplus-settings`).
- Switch parts on and off in Settings, or in a terminal: `dockplus module list`, `dockplus module on clipboard`.
- Choose another starting setup: `dockplus preset`.
- Face unlock is off, and no installer sets it up: read [its guide](packaging/linux/pam/README.md) first.

## Update
- **.deb:** install the newer `.deb` the same way, then log out and back in. It does not update by itself.
- **From source:** `git pull && ./install.sh`, then log out and back in.

## Uninstall
- **.deb:** `sudo apt remove dockplus`
- **From source:** `./install.sh --uninstall`

Both keep your settings and data in `~/.local/share/dockplus`. Delete that folder to remove them too
(`./install.sh --uninstall --purge` does it for you).

## If something does not work
- **Nothing shows on GNOME:** log out and back in once more, then run `gnome-extensions info dockplus@gaming-rf.github.io`.
  It should say it is enabled. Also check that extensions are switched on in the Extensions app.
- **The core does not answer:** `dockplus module list` should print the list of parts. If not, see
  `journalctl --user -u dockplusd`.
- **Installed both ways?** The copy in `~/.local` wins over the `.deb`. Remove one of them.

Still stuck? [Open an issue](https://github.com/Gaming-RF/DocksPlus/issues) with your distribution and GNOME or COSMIC version.

## Develop
```sh
just build && just ext
just e2e                      # headless test, leaves your session alone
just daemon                   # terminal 1
just cli timer start 5m Tea   # terminal 2
just install                  # real install; log out and in, then enable the extension
```
Read `AGENTS.md` first. What is done and what is next: `docs/STATUS.md`. How releases work: `docs/release.md`.

## License
DockPlus is free software under the [GNU General Public License, version 3 or later](LICENSE). You may use, change and
share it; if you share a changed version, share its source under the same license.
