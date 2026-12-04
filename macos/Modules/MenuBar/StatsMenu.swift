// Menu Bar module: one NSStatusItem per stats item the core lists (cpu, memory) from the core's providers; ToolItems does the rest.

import AppKit
import Combine

@MainActor
final class StatsMenu: MacModule {
    /// Items this shell can draw; the rest of catalog/menubar.toml has no macOS drawing yet.
    static let drawnIds = ["cpu", "memory"]
    private static var drawn: [String] { drawnIds }
    private var items: [String: NSStatusItem] = [:]
    private var watched: Set<String> = []
    private var bag: AnyCancellable?
    private var cpu: DPCpuSample?
    private var mem: DPMemorySample?
    private let tools = ToolItems()

    func start() {
        let core = CoreStore.shared
        bag = core.events.sink { [weak self] e in self?.on(e) }
        tools.start()
        show(core.call { try $0.menubarItems() } ?? [])
    }

    func stop() {
        bag = nil
        show([])
        tools.stop()
    }

    private func on(_ e: DPEvent) {
        switch e {
        case .menubarItems(let p): show(p.items)
        case .providerCpu(let s): cpu = s; draw("cpu")
        case .providerMemory(let s): mem = s; draw("memory")
        default: break
        }
    }

    /// Adds / removes status items and provider watches to match `ids`.
    private func show(_ ids: [String]) {
        tools.show(ids)
        let want = Set(ids.filter(StatsMenu.drawn.contains))
        for id in watched.subtracting(want) {
            if let item = items.removeValue(forKey: id) { NSStatusBar.system.removeStatusItem(item) }
            CoreStore.shared.call { try $0.providerWatch(provider: id, surface: "menubar", on: false) }
        }
        for id in want.subtracting(watched) {
            let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
            item.button?.font = .monospacedDigitSystemFont(ofSize: NSFont.smallSystemFontSize, weight: .medium)
            item.menu = NSMenu()
            items[id] = item
            CoreStore.shared.call { try $0.providerWatch(provider: id, surface: "menubar", on: true) }
            draw(id)
        }
        watched = want
    }

    private func draw(_ id: String) {
        guard let item = items[id] else { return }
        let lines: [String]
        switch id {
        case "cpu":
            item.button?.title = cpu.map { "CPU \(Int($0.usage.rounded()))%" } ?? "CPU –"
            lines = cpu.map { s in
                ["Load (1 min) \(String(format: "%.2f", s.load1))"]
                    + s.cores.enumerated().map { "Core \($0.offset + 1)  \(Int($0.element.rounded()))%" }
            } ?? []
        default:
            item.button?.title = mem.map { "MEM \(Int((Double($0.usedBytes) / Double(max($0.totalBytes, 1)) * 100).rounded()))%" } ?? "MEM –"
            lines = mem.map { s in
                ["Used \(gb(s.usedBytes)) of \(gb(s.totalBytes))", "Available \(gb(s.availableBytes))",
                 "Swap \(gb(s.swapUsedBytes)) of \(gb(s.swapTotalBytes))"]
            } ?? []
        }
        let menu = item.menu ?? NSMenu()
        menu.removeAllItems()
        for l in lines { menu.addItem(NSMenuItem(title: l, action: nil, keyEquivalent: "")) }
    }

    private func gb(_ b: UInt64) -> String { String(format: "%.1f GB", Double(b) / 1_073_741_824) }
}
