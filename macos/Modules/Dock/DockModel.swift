// Dock state for SwiftUI: pinned items from dock.state, running apps from NSWorkspace, open / quit / pin actions.

import AppKit
import Combine

struct DockEntry: Identifiable, Equatable {
    enum Kind: Equatable { case app(String), folder(String), widget(String), separator(Int) }
    let kind: Kind
    var running = false
    var pinned = true
    var id: String {
        switch kind {
        case .app(let b): "app:\(b)"
        case .folder(let p): "folder:\(p)"
        case .widget(let w): "widget:\(w)"
        case .separator(let i): "sep:\(i)"
        }
    }
}

@MainActor
final class DockModel: ObservableObject {
    @Published private(set) var entries: [DockEntry] = []
    @Published private(set) var settings: DPDockSettings?
    private var state: DPDockState?
    private var bag: Set<AnyCancellable> = []

    func start() {
        let core = CoreStore.shared
        if let s = core.call({ try $0.dockState() }) {
            state = s
            if !s.appsSeeded { seed() }
        }
        core.events.sink { [weak self] e in
            if case .dockState(let s) = e { self?.state = s; self?.rebuild() }
        }.store(in: &bag)
        let ws = NSWorkspace.shared.notificationCenter
        for name in [NSWorkspace.didLaunchApplicationNotification, NSWorkspace.didTerminateApplicationNotification] {
            ws.publisher(for: name).sink { [weak self] _ in self?.rebuild() }.store(in: &bag)
        }
        rebuild()
    }

    func stop() { bag.removeAll() }

    /// First run: the macOS Dock's own apps, then Downloads, like the GNOME shell seeds from favourites.
    private func seed() {
        // Finder is always first in the macOS Dock but not listed in its persistent-apps.
        let apps = ["com.apple.finder"] + SystemDock.pinnedApps().filter { $0 != "com.apple.finder" }
        var items = apps.map { DPDockItem(kind: "app", id: $0) }
        items.append(DPDockItem(kind: "separator", id: ""))
        items.append(DPDockItem(kind: "folder", id: "downloads"))
        state = CoreStore.shared.call { try $0.dockSetItems(items: items) } ?? state
    }

    private func rebuild() {
        guard let state else { return }
        settings = state.settings
        let running = NSWorkspace.shared.runningApplications
            .filter { $0.activationPolicy == .regular }
            .compactMap(\.bundleIdentifier)
        var out: [DockEntry] = []
        for (i, item) in state.items.enumerated() {
            switch item.kind {
            case "app": out.append(DockEntry(kind: .app(item.id), running: running.contains(item.id)))
            case "folder": out.append(DockEntry(kind: .folder(item.id)))
            case "widget": out.append(DockEntry(kind: .widget(item.id)))
            default: out.append(DockEntry(kind: .separator(i)))
            }
        }
        let pinned = Set(state.items.filter { $0.kind == "app" }.map(\.id))
        let extra = running.filter { !pinned.contains($0) && $0 != Bundle.main.bundleIdentifier }
        if !extra.isEmpty {
            out.append(DockEntry(kind: .separator(-1)))
            out += extra.map { DockEntry(kind: .app($0), running: true, pinned: false) }
        }
        entries = out
    }

    // MARK: actions

    func open(_ e: DockEntry) {
        switch e.kind {
        case .app(let bundle):
            if let app = NSRunningApplication.runningApplications(withBundleIdentifier: bundle).first {
                app.unhide()
                app.activate()
            } else if let url = NSWorkspace.shared.urlForApplication(withBundleIdentifier: bundle) {
                NSWorkspace.shared.openApplication(at: url, configuration: .init())
            }
            CoreStore.shared.call { try $0.dockAppOpened(app: bundle) }
        case .folder(let p):
            NSWorkspace.shared.open(Self.folderURL(p))
        default: break
        }
    }

    func quit(_ e: DockEntry) {
        if case .app(let b) = e.kind { NSRunningApplication.runningApplications(withBundleIdentifier: b).forEach { $0.terminate() } }
    }

    func setPinned(_ e: DockEntry, _ pin: Bool) {
        guard var items = state?.items, case .app(let b) = e.kind else { return }
        items.removeAll { $0.kind == "app" && $0.id == b }
        if pin {
            let at = items.firstIndex { $0.kind == "separator" } ?? items.endIndex
            items.insert(DPDockItem(kind: "app", id: b), at: at)
        }
        CoreStore.shared.call { try $0.dockSetItems(items: items) }
    }

    func remove(_ e: DockEntry) {
        guard var items = state?.items else { return }
        switch e.kind {
        case .folder(let p): items.removeAll { $0.kind == "folder" && $0.id == p }
        case .widget(let w): items.removeAll { $0.kind == "widget" && $0.id == w }
        default: return
        }
        CoreStore.shared.call { try $0.dockSetItems(items: items) }
    }

    static func folderURL(_ id: String) -> URL {
        id == "downloads" ? FileManager.default.urls(for: .downloadsDirectory, in: .userDomainMask)[0] : URL(fileURLWithPath: id)
    }

    static func icon(_ e: DockEntry) -> NSImage {
        switch e.kind {
        case .app(let b):
            if let url = NSWorkspace.shared.urlForApplication(withBundleIdentifier: b) { return NSWorkspace.shared.icon(forFile: url.path) }
        case .folder(let p):
            return NSWorkspace.shared.icon(forFile: folderURL(p).path)
        default: break
        }
        return NSImage(systemSymbolName: "app.dashed", accessibilityDescription: nil) ?? NSImage()
    }

    static func name(_ e: DockEntry) -> String {
        switch e.kind {
        case .app(let b):
            if let url = NSWorkspace.shared.urlForApplication(withBundleIdentifier: b) {
                return FileManager.default.displayName(atPath: url.path).replacingOccurrences(of: ".app", with: "")
            }
            return b
        case .folder(let p): return FileManager.default.displayName(atPath: folderURL(p).path)
        case .widget(let w): return w
        case .separator: return ""
        }
    }
}
