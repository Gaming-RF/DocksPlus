// DockPlus Settings window: General (presets, modules), Dock, Island, Menu Bar, Widgets, Clipboard panes.

import AppKit
import SwiftUI

@MainActor
enum SettingsWindow {
    private static var window: NSWindow?

    static func open() {
        let w = window ?? NSWindow(contentRect: NSRect(x: 0, y: 0, width: 640, height: 460),
                                   styleMask: [.titled, .closable, .miniaturizable], backing: .buffered, defer: false)
        if window == nil {
            w.title = "DockPlus Settings"
            w.isReleasedWhenClosed = false
            w.contentView = NSHostingView(rootView: SettingsView())
            w.center()
            window = w
        }
        w.makeKeyAndOrderFront(nil)
        NSApp.activate()
    }
}

private struct SettingsView: View {
    @State private var pane = "general"
    private let panes = [("general", "General", "gearshape"), ("dock", "Dock", "dock.rectangle"),
                         ("island", "Island", "capsule"), ("menubar", "Menu Bar", "menubar.rectangle"),
                         ("widgets", "Widgets", "square.grid.2x2"), ("clipboard", "Clipboard", "doc.on.clipboard")]

    var body: some View {
        NavigationSplitView {
            List(panes, id: \.0, selection: $pane) { p in Label(p.1, systemImage: p.2).tag(p.0) }
                .navigationSplitViewColumnWidth(170)
        } detail: {
            Form {
                switch pane {
                case "dock": DockPane()
                case "island": ListPane(file: "island-tabs.toml", array: "tab", drawn: IslandModel.drawn.filter { $0 != "home" },
                                        current: { CoreStore.shared.call { try $0.islandState() }?.tabs ?? [] },
                                        save: { tabs in CoreStore.shared.call { try $0.islandSetTabs(tabs: tabs) } })
                case "menubar": ListPane(file: "menubar.toml", array: "item", drawn: StatsMenu.drawnIds + ToolItems.drawn,
                                         current: { CoreStore.shared.call { try $0.menubarItems() } ?? [] },
                                         save: { items in CoreStore.shared.call { try $0.menubarSetItems(items: items) } })
                case "widgets": WidgetsPane()
                case "clipboard": ClipboardPane()
                default: GeneralPane()
                }
            }
            .formStyle(.grouped)
        }
    }
}

private struct GeneralPane: View {
    @ObservedObject private var host = ModuleHost.shared
    @State private var presets: DPPresetState?

    var body: some View {
        Section("Start from a preset") {
            ForEach(presets?.presets ?? []) { p in
                HStack {
                    VStack(alignment: .leading) { Text(p.name); Text(p.blurb).font(.caption).foregroundStyle(.secondary) }
                    Spacer()
                    if presets?.current == p.id { Image(systemName: "checkmark") }
                    Button("Use") { presets = CoreStore.shared.call { try $0.presetApply(id: p.id) } ?? presets }
                }
            }
        }
        Section("Modules") {
            ForEach(host.modules, id: \.id) { m in
                Toggle(m.name, isOn: Binding(get: { host.on[m.id] ?? false }, set: { host.set(m.id, $0) }))
            }
        }
        .onAppear { presets = CoreStore.shared.call { try $0.presetState() } }
    }
}

private struct DockPane: View {
    @State private var s: DPDockSettings?
    @State private var starters: [DPPresetInfo] = []

    var body: some View {
        if let s {
            Section("Dock") {
                Picker("Position", selection: bind(\.position, s.position)) {
                    Text("Bottom").tag("bottom"); Text("Left").tag("left"); Text("Right").tag("right")
                }
                Slider(value: Binding(get: { Double(s.size) }, set: { v in save(s.with(size: UInt32(v))) }), in: 32...96, step: 4) {
                    Text("Icon size \(s.size) px")
                }
                Slider(value: Binding(get: { s.magnify }, set: { v in save(s.with(magnify: v)) }), in: 1...2) {
                    Text(s.magnify <= 1.01 ? "Magnify off" : String(format: "Magnify %.1f×", s.magnify))
                }
                Toggle("Hide automatically", isOn: Binding(get: { s.autohide }, set: { save(s.with(autohide: $0)) }))
                Toggle("Dots under open apps", isOn: Binding(get: { s.indicators }, set: { save(s.with(indicators: $0)) }))
            }
            Section("Starter tiles") {
                ForEach(starters) { p in
                    HStack { Text(p.name); Spacer(); Button("Add tiles") { CoreStore.shared.call { try $0.dockApplyStarter(starter: p.id) } } }
                }
            }
        } else {
            ProgressView().onAppear {
                s = CoreStore.shared.call { try $0.dockState() }?.settings
                starters = CoreStore.shared.call { try $0.presetState() }?.presets ?? []
            }
        }
    }

    private func bind(_ key: WritableKeyPath<DockSettingsDraft, String>, _ v: String) -> Binding<String> {
        Binding(get: { v }, set: { n in
            guard let cur = s else { return }
            var d = DockSettingsDraft(cur)
            d[keyPath: key] = n
            save(d.settings)
        })
    }

    private func save(_ n: DPDockSettings) { s = CoreStore.shared.call { try $0.dockSet(settings: n) }?.settings ?? s }
}

/// Toggles over one catalog list (island tabs, menu bar items), limited to what this shell draws; keeps catalog order.
private struct ListPane: View {
    let file: String
    let array: String
    let drawn: [String]
    let current: () -> [String]
    let save: ([String]) -> Void
    @State private var on: [String] = []

    var body: some View {
        let entries = Catalog.entries(file, array: array).compactMap { e in e["id"].map { ($0, e["name"] ?? $0, e["does"] ?? e["bar"] ?? "") } }
            .filter { drawn.contains($0.0) }
        Section {
            ForEach(entries, id: \.0) { e in
                Toggle(isOn: Binding(get: { on.contains(e.0) }, set: { v in
                    let next = entries.map(\.0).filter { v ? (on.contains($0) || $0 == e.0) : (on.contains($0) && $0 != e.0) }
                    let others = on.filter { !drawn.contains($0) } // items other shells draw stay as they were
                    save(others + next)
                    on = current()
                })) {
                    VStack(alignment: .leading) { Text(e.1); Text(e.2).font(.caption).foregroundStyle(.secondary) }
                }
            }
        }
        .onAppear { on = current() }
    }
}

private struct WidgetsPane: View {
    @State private var appearance = "auto"

    var body: some View {
        Section("Widgets") {
            Picker("Look", selection: Binding(get: { appearance }, set: { v in
                appearance = CoreStore.shared.call { try $0.widgetsSetAppearance(appearance: v) }?.appearance ?? appearance
            })) {
                ForEach(["auto", "light", "dark", "clear", "tinted"], id: \.self) { Text($0.capitalized).tag($0) }
            }
            Button("Add Widget…") { ModuleHost.shared.module("widgets", as: WidgetsModule.self)?.openGallery() }
                .disabled(ModuleHost.shared.on["widgets"] != true)
        }
        .onAppear { appearance = CoreStore.shared.call { try $0.widgetsState() }?.appearance ?? "auto" }
    }
}

private struct ClipboardPane: View {
    @State private var state: DPClipState?

    var body: some View {
        Section("Clipboard history") {
            LabeledContent("Items kept", value: "\(state?.count ?? 0)")
            if let until = state?.pausedUntilMs {
                LabeledContent("Paused until", value: Date(timeIntervalSince1970: Double(until) / 1000).formatted(date: .omitted, time: .shortened))
                Button("Resume now") { state = CoreStore.shared.call { try $0.clipboardPause(untilMs: nil) } }
            } else {
                Button("Pause for an hour") {
                    state = CoreStore.shared.call { try $0.clipboardPause(untilMs: Int64(Date().timeIntervalSince1970 * 1000) + 3_600_000) }
                }
            }
            HStack {
                ForEach([("Clear last hour", "hour"), ("Clear today", "today"), ("Clear all but pins", "all")], id: \.1) { label, range in
                    Button(label) {
                        CoreStore.shared.call { try $0.clipboardClear(range: range) }
                        state = CoreStore.shared.call { try $0.clipboardState() }
                    }
                }
            }
            Text("⌥⌘V opens the history. Password managers and concealed copies are never kept.").font(.caption).foregroundStyle(.secondary)
        }
        .onAppear { state = CoreStore.shared.call { try $0.clipboardState() } }
    }
}
