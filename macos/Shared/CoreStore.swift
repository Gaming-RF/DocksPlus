// CoreStore: owns the in-process Rust core (UniFFI), exposes DPApi and publishes timers to SwiftUI.

import Combine
import Foundation

@MainActor
final class CoreStore: ObservableObject {
    static let shared = CoreStore()

    @Published private(set) var timers: [DPTimer] = []
    @Published private(set) var lastError: String?
    /// Every core event, after the store's own bookkeeping: module models subscribe to what they draw.
    let events = PassthroughSubject<DPEvent, Never>()
    /// Ticks once a second while a timer runs: the menu bar label is a plain string because
    /// MenuBarExtra cannot draw a self-updating Text(timerInterval:) and collapses to nothing.
    @Published private(set) var now = Date()
    private var ticker: Timer?
    /// Views that show the time (the island pill) keep `now` ticking while they are up.
    var tickHolds = 0 { didSet { updateTicker() } }
    let api: DPApi?
    private let core: DockPlusCore?

    private init() {
        do {
            let core = try DockPlusCore.open(path: CoreStore.databaseURL().path)
            self.core = core
            self.api = DPApi(core)
            _ = core.subscribe(listener: Listener(store: self))
            _ = try? api?.surfaceVisible(surface: "menubar", visible: true)
            timers = (try? api?.timerList()) ?? []
            updateTicker()
        } catch {
            self.core = nil
            self.api = nil
            self.lastError = "\(error)"
        }
    }

    /// App Group container so the WidgetKit extension can read the same SQLite file.
    /// The group id comes from Info.plist (DPAppGroup, team-prefixed like the entitlement): asking for a
    /// group the app is not entitled to makes macOS 15 block on an "access data from other apps" prompt.
    /// Unsigned dev builds (scripts/build-mac-dev.sh) have no DPAppGroup and use Application Support.
    static func databaseURL() -> URL {
        let fm = FileManager.default
        let group = Bundle.main.object(forInfoDictionaryKey: "DPAppGroup") as? String
        let base = group.flatMap { $0.isEmpty ? nil : fm.containerURL(forSecurityApplicationGroupIdentifier: $0) }
            ?? fm.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("DockPlus")
        try? fm.createDirectory(at: base, withIntermediateDirectories: true)
        return base.appendingPathComponent("core.sqlite")
    }

    func perform(_ body: (DPApi) throws -> Void) {
        guard let api else { return }
        do { try body(api) } catch { lastError = "\(error)" }
    }

    /// Runs one API call; errors land in lastError (shown in the Timers menu) and give nil.
    @discardableResult
    func call<T>(_ body: (DPApi) throws -> T) -> T? {
        guard let api else { return nil }
        do { return try body(api) } catch { lastError = "\(error)"; return nil }
    }

    fileprivate func apply(_ event: DPEvent) {
        defer { events.send(event) }
        switch event {
        case .timerChanged(let t), .timerFinished(let t):
            if let i = timers.firstIndex(where: { $0.id == t.id }) { timers[i] = t } else { timers.append(t) }
            if case .timerFinished(let t) = event, t.ringOwner == "menubar" { Ring.play(t) }
        case .timerRemoved(let p):
            timers.removeAll { $0.id == p.id }
        default:
            // Other topics belong to modules not built on macOS yet.
            return
        }
        updateTicker()
    }

    func updateTicker() {
        now = Date()
        let running = tickHolds > 0 || timers.contains { $0.state == "running" }
        if running, ticker == nil {
            ticker = Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { _ in
                Task { @MainActor in CoreStore.shared.now = Date() }
            }
        } else if !running {
            ticker?.invalidate()
            ticker = nil
        }
    }
}

extension DockPlusCore: DPTransport {}

/// Core events arrive on a Rust thread; hop to the main actor.
private final class Listener: EventListener {
    weak var store: CoreStore?
    init(store: CoreStore) { self.store = store }

    func onEvent(topic: String, payload: String) {
        guard let event = DPEvent.decode(topic: topic, payload: payload) else { return }
        Task { @MainActor [weak store] in store?.apply(event) }
    }
}
