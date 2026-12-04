// Island state for SwiftUI: tabs, activities, notes, clipboard, stats, shelf, downloads, colours; hover open / close.

import AppKit
import Combine

@MainActor
final class IslandModel: ObservableObject {
    /// Tabs this shell draws, in catalog/island-tabs.toml order; others in island.state wait for macOS views.
    static let drawn = ["home", "timer", "shelf", "clipboard", "notes", "color_picker", "keep_awake", "downloads", "stats"]

    @Published var open = false
    @Published var tab = "home"
    @Published private(set) var tabs: [String] = ["home"]
    @Published private(set) var activities: [DPActivity] = []
    @Published private(set) var clips: [DPClipItem] = []
    @Published var note: DPNote?
    @Published private(set) var cpu: DPCpuSample?
    @Published private(set) var mem: DPMemorySample?
    @Published private(set) var shelf: [DPShelfItem] = []
    @Published private(set) var downloads: [DPFileEntry] = []
    @Published private(set) var colours: [String] = []
    private var closeWork: DispatchWorkItem?
    private var watching = false

    func load() {
        let core = CoreStore.shared
        if let s = core.call({ try $0.islandState() }) { setTabs(s.tabs) }
        activities = core.call { try $0.islandActivities() } ?? []
        note = core.call { try $0.noteList() }?.first
        clips = core.call { try $0.clipboardList(query: "", filter: "all", limit: 6) } ?? []
        shelf = core.call { try $0.shelfList() } ?? []
        colours = core.call { try $0.colourRecent() } ?? []
    }

    func unload() { watchStats(false) }

    /// Downloads are read when the island opens; nothing watches the folder while it is closed.
    func refreshDownloads() {
        let dir = FileManager.default.urls(for: .downloadsDirectory, in: .userDomainMask)[0].path
        downloads = CoreStore.shared.call { try $0.folderRecent(path: dir, query: "", limit: 6) } ?? []
    }

    func on(_ e: DPEvent) {
        switch e {
        case .islandState(let s): setTabs(s.tabs)
        case .islandActivities(let p): activities = p.activities
        case .noteChanged(let n) where note == nil || note?.id == n.id: note = n
        case .providerCpu(let s): cpu = s
        case .providerMemory(let s): mem = s
        case .shelfChanged(let p): shelf = p.items
        case .colourRecent(let p): colours = p.colours
        case .clipboardAdded, .clipboardChanged, .clipboardRemoved, .clipboardCleared:
            clips = CoreStore.shared.call { try $0.clipboardList(query: "", filter: "all", limit: 6) } ?? []
        default: break
        }
    }

    private func setTabs(_ shown: [String]) {
        tabs = ["home"] + shown.filter { $0 != "home" && IslandModel.drawn.contains($0) }
        if !tabs.contains(tab) { tab = "home" }
        watchStats(tabs.contains("stats"))
    }

    private func watchStats(_ on: Bool) {
        guard on != watching else { return }
        watching = on
        for p in ["cpu", "memory"] { CoreStore.shared.call { try $0.providerWatch(provider: p, surface: "island", on: on) } }
    }

    /// Hover in opens at once; hover out closes after a short grace so a diagonal exit does not flicker.
    func hover(_ inside: Bool) {
        closeWork?.cancel()
        if inside {
            if !open { refreshDownloads() }
            open = true
            return
        }
        let work = DispatchWorkItem { [weak self] in self?.open = false }
        closeWork = work
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.35, execute: work)
    }

    func saveNote(_ body: String) {
        let core = CoreStore.shared
        if let n = note {
            note = core.call { try $0.noteUpdate(id: n.id, body: body) } ?? n
        } else if !body.isEmpty {
            note = core.call { try $0.noteCreate(body: body) }
        }
    }
}
