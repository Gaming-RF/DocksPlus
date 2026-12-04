// Menu bar tool items next to the stats: Keep Awake (cup), Stopwatch, To-Dos (open count) and Uptime.

import AppKit
import Combine

@MainActor
final class ToolItems: NSObject {
    static let drawn = ["uptime", "keep_awake", "todos", "stopwatch"]
    private var items: [String: NSStatusItem] = [:]
    private var bag: Set<AnyCancellable> = []
    private var stopwatch: DPStopwatch?
    private var todos: [DPTodoItem] = []
    private var holdsTick = false
    private var minute: Timer?

    func start() {
        let core = CoreStore.shared
        core.events.sink { [weak self] e in
            switch e {
            case .awakeState: self?.draw("keep_awake")
            case .stopwatchState(let s): self?.stopwatch = s; self?.draw("stopwatch")
            case .todoList(let p): self?.todos = p.items; self?.draw("todos")
            default: break
            }
        }.store(in: &bag)
        // Uptime and the stopwatch figure follow CoreStore.now.
        core.$now.sink { [weak self] _ in self?.draw("stopwatch"); self?.draw("uptime") }.store(in: &bag)
        minute = Timer.scheduledTimer(withTimeInterval: 60, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.draw("uptime") }
        }
        stopwatch = core.call { try $0.stopwatchState() }
        todos = core.call { try $0.todoList() } ?? []
    }

    func stop() {
        minute?.invalidate()
        bag.removeAll()
        show([])
        hold(false)
    }

    func show(_ ids: [String]) {
        let want = Set(ids.filter(ToolItems.drawn.contains))
        for (id, item) in items where !want.contains(id) {
            NSStatusBar.system.removeStatusItem(item)
            items[id] = nil
        }
        for id in want where items[id] == nil {
            let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
            item.button?.font = .monospacedDigitSystemFont(ofSize: NSFont.smallSystemFontSize, weight: .medium)
            if id == "keep_awake" {
                item.button?.target = self
                item.button?.action = #selector(toggleAwake)
            } else {
                item.menu = NSMenu()
            }
            items[id] = item
            draw(id)
        }
    }

    @objc private func toggleAwake() { KeepAwake.shared.toggle() }

    private func draw(_ id: String) {
        guard let item = items[id], let button = item.button else { return }
        switch id {
        case "keep_awake":
            let on = CoreStore.shared.call { try $0.awakeState() }?.on ?? false
            button.image = NSImage(systemSymbolName: on ? "cup.and.saucer.fill" : "cup.and.saucer", accessibilityDescription: "Keep Awake")
            button.toolTip = on ? "Keep Awake is on" : "Keep Awake is off"
        case "uptime":
            button.title = Self.uptime()
        case "todos":
            let open = todos.filter { !$0.done }
            button.title = "☐ \(open.count)"
            menu(item, todos.map { t in (t.text, t.done, { CoreStore.shared.call { try $0.todoSetDone(id: t.id, done: !t.done) } }) }
                 + [("Clear done", false, { CoreStore.shared.call { try $0.todoClearDone() } })])
        default: // stopwatch
            let s = stopwatch
            let running = s?.state == "running"
            hold(running)
            var ms = Double(s?.elapsedMs ?? 0)
            if running, let start = s?.startedAtMs { ms += CoreStore.shared.now.timeIntervalSince1970 * 1000 - Double(start) }
            let secs = Int(ms / 1000)
            button.title = String(format: "⏱ %d:%02d", secs / 60, secs % 60)
            menu(item, [(running ? "Pause" : "Start", false, { CoreStore.shared.call { try running ? $0.stopwatchPause() : $0.stopwatchStart() } }),
                        ("Lap", false, { CoreStore.shared.call { try $0.stopwatchLap() } }),
                        ("Reset", false, { CoreStore.shared.call { try $0.stopwatchReset() } })])
        }
    }

    /// A running stopwatch keeps CoreStore.now ticking.
    private func hold(_ on: Bool) {
        guard on != holdsTick else { return }
        holdsTick = on
        CoreStore.shared.tickHolds += on ? 1 : -1
    }

    private func menu(_ item: NSStatusItem, _ rows: [(String, Bool, () -> Void)]) {
        let m = item.menu ?? NSMenu()
        m.removeAllItems()
        for (title, checked, run) in rows {
            let mi = NSMenuItem(title: title, action: #selector(MenuAction.fire), keyEquivalent: "")
            let action = MenuAction(run)
            mi.target = action
            mi.representedObject = action // keeps the target alive with the item
            mi.state = checked ? .on : .off
            m.addItem(mi)
        }
    }

    private static func uptime() -> String {
        var tv = timeval()
        var size = MemoryLayout<timeval>.size
        guard sysctlbyname("kern.boottime", &tv, &size, nil, 0) == 0 else { return "up –" }
        let s = Int(Date().timeIntervalSince1970) - tv.tv_sec
        return s >= 86400 ? "up \(s / 86400)d \(s % 86400 / 3600)h" : "up \(s / 3600)h \(s % 3600 / 60)m"
    }
}

/// NSMenuItem target that runs a closure.
final class MenuAction: NSObject {
    private let run: () -> Void
    init(_ run: @escaping () -> Void) { self.run = run }
    @objc func fire() { run() }
}
