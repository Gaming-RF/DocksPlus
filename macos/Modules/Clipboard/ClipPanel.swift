// Clipboard history panel: floating search field + list; Return or click pastes, Esc closes.

import AppKit
import SwiftUI

@MainActor
final class ClipPanel: NSPanel {
    private let model: ClipListModel

    init(module: ClipModule) {
        model = ClipListModel(module: module)
        super.init(contentRect: NSRect(x: 0, y: 0, width: 460, height: 420),
                   styleMask: [.titled, .fullSizeContentView, .nonactivatingPanel],
                   backing: .buffered, defer: true)
        titleVisibility = .hidden
        titlebarAppearsTransparent = true
        isMovableByWindowBackground = true
        level = .floating
        hidesOnDeactivate = false
        isReleasedWhenClosed = false
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]
        contentView = NSHostingView(rootView: ClipListView(model: model, close: { [weak self] in self?.close() }))
    }

    override var canBecomeKey: Bool { true }

    func present(previous: NSRunningApplication?) {
        model.target = previous
        model.query = ""
        model.reload()
        center()
        makeKeyAndOrderFront(nil)
    }

    override func cancelOperation(_: Any?) { close() }
    override func resignKey() { super.resignKey(); close() }
}

@MainActor
final class ClipListModel: ObservableObject {
    @Published var query = "" { didSet { reload() } }
    @Published private(set) var items: [DPClipItem] = []
    @Published var selected = 0
    var target: NSRunningApplication?
    private weak var module: ClipModule?

    init(module: ClipModule) { self.module = module }

    func reload() {
        items = CoreStore.shared.call { try $0.clipboardList(query: query, filter: "all", limit: 50) } ?? []
        selected = 0
    }

    func pick(_ i: Int) {
        guard items.indices.contains(i) else { return }
        module?.use(items[i], into: target)
    }
}

struct ClipListView: View {
    @ObservedObject var model: ClipListModel
    let close: () -> Void
    @FocusState private var focused: Bool

    var body: some View {
        VStack(spacing: DPTokens.Space.s) {
            TextField("Search the clipboard", text: $model.query)
                .textFieldStyle(.roundedBorder)
                .focused($focused)
                .onSubmit { model.pick(model.selected); close() }
                .onKeyPress(.downArrow) { model.selected = min(model.selected + 1, model.items.count - 1); return .handled }
                .onKeyPress(.upArrow) { model.selected = max(model.selected - 1, 0); return .handled }
            ScrollViewReader { proxy in
                List(Array(model.items.enumerated()), id: \.element.id) { i, item in
                    row(item)
                        .listRowBackground(i == model.selected ? Color.accentColor.opacity(0.25) : Color.clear)
                        .contentShape(Rectangle())
                        .onTapGesture { model.pick(i); close() }
                        .id(i)
                }
                .listStyle(.plain)
                .scrollContentBackground(.hidden)
                .onChange(of: model.selected) { _, i in proxy.scrollTo(i) }
            }
            Text(model.items.isEmpty ? "Nothing copied yet" : "Return paste · ↑↓ choose · Esc close")
                .font(.caption).foregroundStyle(.secondary)
        }
        .padding(DPTokens.Space.m)
        .background(.regularMaterial)
        .onAppear { focused = true }
    }

    private func row(_ item: DPClipItem) -> some View {
        HStack(spacing: DPTokens.Space.s) {
            Image(systemName: icon(item.kind)).frame(width: 16).foregroundStyle(.secondary)
            VStack(alignment: .leading, spacing: 1) {
                Text(item.secret != nil ? "•••••• (\(item.secret ?? ""))" : item.title).lineLimit(1)
                Text(Self.appName(item.sourceApp)).font(.caption2).foregroundStyle(.secondary).lineLimit(1)
            }
            Spacer()
            if item.pinboard != nil { Image(systemName: "pin.fill").font(.caption) }
        }
    }

    /// source_app is the bundle id (the core matches password managers on it); show the app's name.
    static func appName(_ bundle: String) -> String {
        guard let url = NSWorkspace.shared.urlForApplication(withBundleIdentifier: bundle) else { return bundle }
        return FileManager.default.displayName(atPath: url.path).replacingOccurrences(of: ".app", with: "")
    }

    private func icon(_ kind: String) -> String {
        switch kind {
        case "link": "link"
        case "image": "photo"
        case "file": "doc"
        case "colour": "paintpalette"
        case "code": "chevron.left.forwardslash.chevron.right"
        default: "doc.plaintext"
        }
    }
}
