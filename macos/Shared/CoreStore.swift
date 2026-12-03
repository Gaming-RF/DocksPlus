// CoreStore: owns the in-process Rust core (UniFFI), exposes DPApi and publishes timers to SwiftUI.

import Foundation

@MainActor
final class CoreStore: ObservableObject {
    static let shared = CoreStore()

    @Published private(set) var timers: [DPTimer] = []
    @Published private(set) var lastError: String?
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
        } catch {
            self.core = nil
            self.api = nil
            self.lastError = "\(error)"
        }
    }

    /// App Group container so the WidgetKit extension can read the same SQLite file.
    static func databaseURL() -> URL {
        let group = "io.github.gaming-rf.dockplus"
        let base = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: group)
            ?? FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
                .appendingPathComponent("DockPlus")
        return base.appendingPathComponent("core.sqlite")
    }

    func perform(_ body: (DPApi) throws -> Void) {
        guard let api else { return }
        do { try body(api) } catch { lastError = "\(error)" }
    }

    fileprivate func apply(_ event: DPEvent) {
        switch event {
        case .timerChanged(let t), .timerFinished(let t):
            if let i = timers.firstIndex(where: { $0.id == t.id }) { timers[i] = t } else { timers.append(t) }
            if case .timerFinished(let t) = event, t.ringOwner == "menubar" { Ring.play(t) }
        case .timerRemoved(let p):
            timers.removeAll { $0.id == p.id }
        default:
            // Other topics belong to modules not built on macOS yet.
            break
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
