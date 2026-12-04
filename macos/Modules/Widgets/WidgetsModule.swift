// Widgets module: one desktop-level card window per widgets.state instance; drag to move, right-click to resize/remove.

import AppKit
import Combine
import SwiftUI

@MainActor
final class WidgetsModule: MacModule {
    private var cards: [String: WidgetCard] = [:]
    private var faces: [String: DPWidgetFace] = [:]
    private var instances: [DPWidgetInstance] = []
    private var watched: Set<String> = []
    private var bag: AnyCancellable?
    private var refresh: Timer?
    private var gallery: NSWindow?

    func start() {
        bag = CoreStore.shared.events.sink { [weak self] e in
            switch e {
            case .widgetsState(let s): self?.sync(s)
            case .widgetsData, .providerCpu, .providerMemory, .providerBattery, .timerChanged: self?.redraw()
            default: break
            }
        }
        if let s = CoreStore.shared.call({ try $0.widgetsState() }) { sync(s) }
    }

    func stop() {
        bag = nil
        refresh?.invalidate()
        cards.values.forEach { $0.close() }
        cards.removeAll()
        watch([])
        gallery?.close()
    }

    func openGallery() {
        let w = gallery ?? NSWindow(contentRect: NSRect(x: 0, y: 0, width: 360, height: 480),
                                    styleMask: [.titled, .closable], backing: .buffered, defer: false)
        w.title = "Add Widget"
        w.isReleasedWhenClosed = false
        w.contentView = NSHostingView(rootView: WidgetGallery { [weak self] def in self?.add(def) })
        gallery = w
        w.center()
        w.makeKeyAndOrderFront(nil)
        NSApp.activate()
    }

    private func add(_ def: DPWidgetDef) {
        let n = Int64(instances.count)
        CoreStore.shared.call {
            try $0.widgetsAdd(widget: def.id, size: def.sizes.first ?? "S", monitor: 0, x: 40 + n % 4 * 190, y: 60 + n / 4 * 190)
        }
    }

    private func sync(_ s: DPWidgetsState) {
        instances = s.instances
        let ids = Set(s.instances.map(\.id))
        for (id, card) in cards where !ids.contains(id) { card.close(); cards[id] = nil }
        for inst in s.instances {
            let card = cards[inst.id] ?? WidgetCard(module: self, id: inst.id)
            cards[inst.id] = card
            card.place(inst)
        }
        redraw()
    }

    private func redraw() {
        let dark = NSApp.effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
        let list = CoreStore.shared.call {
            try $0.widgetsFaces(dark: dark, utcOffsetMin: Int64(TimeZone.current.secondsFromGMT() / 60))
        } ?? []
        faces = Dictionary(list.map { ($0.id, $0) }, uniquingKeysWith: { a, _ in a })
        for (id, card) in cards { card.show(faces[id]) }
        watch(Set(list.flatMap(\.needs)))
        refresh?.invalidate()
        refresh = Timer.scheduledTimer(withTimeInterval: list.contains(where: \.live) ? 2 : 60, repeats: false) { [weak self] _ in
            MainActor.assumeIsolated { self?.redraw() }
        }
    }

    private func watch(_ want: Set<String>) {
        for p in watched.symmetricDifference(want) {
            let on = want.contains(p)
            CoreStore.shared.call { try $0.providerWatch(provider: p, surface: "widgets", on: on) }
        }
        watched = want
    }

    // MARK: card callbacks

    func moved(_ id: String, to topLeft: CGPoint) {
        guard let i = instances.first(where: { $0.id == id }) else { return }
        update(i, size: i.size, x: Int64(topLeft.x), y: Int64(topLeft.y))
    }

    func resize(_ id: String, _ size: String) {
        guard let i = instances.first(where: { $0.id == id }) else { return }
        update(i, size: size, x: i.x, y: i.y)
    }

    func remove(_ id: String) { CoreStore.shared.call { try $0.widgetsRemove(id: id) } }

    func sizes(_ id: String) -> [String] {
        guard let w = instances.first(where: { $0.id == id })?.widget else { return [] }
        return (CoreStore.shared.call { try $0.widgetsGallery() } ?? []).first { $0.id == w }?.sizes ?? []
    }

    func run(_ id: String) { CoreStore.shared.call { try $0.widgetsRunCommand(id: id, index: 0) } }

    private func update(_ i: DPWidgetInstance, size: String, x: Int64, y: Int64) {
        let n = DPWidgetInstance(id: i.id, widget: i.widget, size: size, monitor: i.monitor, x: x, y: y, options: i.options)
        CoreStore.shared.call { try $0.widgetsUpdate(instance: n) }
    }
}

/// Gallery of desk widgets from widgets.gallery, grouped; a click adds one at its first size.
private struct WidgetGallery: View {
    let add: (DPWidgetDef) -> Void
    @State private var defs: [DPWidgetDef] = []

    var body: some View {
        List {
            ForEach(Array(Dictionary(grouping: defs, by: \.group).keys.sorted()), id: \.self) { g in
                Section(g.capitalized) {
                    ForEach(defs.filter { $0.group == g }) { d in
                        Button { add(d) } label: {
                            HStack { Text(d.name); Spacer(); Text(d.sizes.joined(separator: " ")).foregroundStyle(.secondary) }
                        }
                        .buttonStyle(.plain)
                    }
                }
            }
        }
        .onAppear { defs = CoreStore.shared.call { try $0.widgetsGallery() } ?? [] }
    }
}
