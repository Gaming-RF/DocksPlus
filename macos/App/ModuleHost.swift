// Starts and stops the macOS modules as the core's module switches change (ids from catalog/modules.toml).

import AppKit
import Combine

@MainActor
protocol MacModule: AnyObject {
    func start()
    func stop()
    /// After the user switches it on from the menu (not at launch): Files opens its window here.
    func switchedOn()
}

extension MacModule {
    func switchedOn() {}
}

@MainActor
final class ModuleHost: ObservableObject {
    static let shared = ModuleHost()

    @Published private(set) var on: [String: Bool] = [:]
    /// Name per module id, in catalog order; unlock has no macOS shell yet (docs/plan/unlock.md spike).
    let modules: [(id: String, name: String)] = Catalog.entries("modules.toml", array: "module")
        .compactMap { e in e["id"].map { ($0, e["name"] ?? $0) } }
        .filter { ModuleHost.factories[$0.0] != nil }

    private var running: [String: MacModule] = [:]
    private var switching: String?
    private var bag: AnyCancellable?

    private static let factories: [String: @MainActor () -> MacModule] = [
        "menubar": { StatsMenu() },
        "clipboard": { ClipModule() },
        "island": { IslandModule() },
        "dock": { DockModule() },
        "tiles": { TilesModule() },
        "widgets": { WidgetsModule() },
        "files": { FilesModule() },
    ]

    func boot() {
        let core = CoreStore.shared
        bag = core.events.sink { [weak self] e in
            if case .moduleChanged(let m) = e { self?.apply(m) }
        }
        core.call { try $0.moduleList() }?.forEach(apply)
    }

    func set(_ id: String, _ value: Bool) {
        if value { switching = id }
        CoreStore.shared.call { try $0.moduleSet(id: id, on: value) }
    }

    func module<T: MacModule>(_ id: String, as _: T.Type) -> T? { running[id] as? T }

    func stopAll() {
        running.values.forEach { $0.stop() }
        running.removeAll()
    }

    private func apply(_ m: DPModuleState) {
        on[m.id] = m.on
        if m.on, running[m.id] == nil, let make = ModuleHost.factories[m.id] {
            let mod = make()
            running[m.id] = mod
            mod.start()
            if switching == m.id { switching = nil; mod.switchedOn() }
        } else if !m.on, let mod = running.removeValue(forKey: m.id) {
            mod.stop()
        }
    }
}

final class AppDelegate: NSObject, NSApplicationDelegate {
    func applicationDidFinishLaunching(_: Notification) {
        MainActor.assumeIsolated {
            SystemDock.repairIfNeeded() // a crash while our dock was up left the system Dock hidden
            ModuleHost.shared.boot()
            KeepAwake.shared.boot()
            // First run: the welcome is the General pane with its presets.
            if CoreStore.shared.call({ try $0.presetState() })?.firstRun == true { SettingsWindow.open() }
        }
    }

    func applicationWillTerminate(_: Notification) {
        MainActor.assumeIsolated { ModuleHost.shared.stopAll() }
    }
}
