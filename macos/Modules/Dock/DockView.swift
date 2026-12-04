// Dock drawing: app / folder / widget tiles, magnify on hover, running dots, drag to reorder, folder stacks, menus.

import SwiftUI

struct DockView: View {
    @ObservedObject var model: DockModel
    /// Shared state for tool tiles (shelf, clipboard, colours); the same model the island uses.
    let tools: IslandModel
    @State private var hovered: String?
    @State private var stack: String?

    private var size: CGFloat { CGFloat(model.settings?.size ?? 48) }
    private var magnify: CGFloat { CGFloat(model.settings?.magnify ?? 1.0) }
    private var vertical: Bool { model.settings?.position != nil && model.settings?.position != "bottom" }

    var body: some View {
        let layout = vertical ? AnyLayout(VStackLayout(spacing: 6)) : AnyLayout(HStackLayout(alignment: .bottom, spacing: 6))
        layout {
            ForEach(model.entries) { e in tile(e) }
        }
        .padding(8)
        .background(RoundedRectangle(cornerRadius: 18).fill(.ultraThinMaterial))
        .overlay(RoundedRectangle(cornerRadius: 18).strokeBorder(.white.opacity(0.15)))
        // Room for the magnified tile so it never clips at the panel edge.
        .padding(vertical ? .horizontal : .top, size * (magnify - 1))
        .fixedSize()
        .animation(.spring(response: 0.25, dampingFraction: 0.8), value: hovered)
    }

    @ViewBuilder
    private func tile(_ e: DockEntry) -> some View {
        if case .separator = e.kind {
            Rectangle().fill(.white.opacity(0.3))
                .frame(width: vertical ? size * 0.8 : 1, height: vertical ? 1 : size * 0.8)
        } else {
            let scale = hovered == e.id ? magnify : 1
            VStack(spacing: 2) {
                face(e)
                    .frame(width: size, height: size)
                    .scaleEffect(scale, anchor: vertical ? .center : .bottom)
                Circle().fill(.white.opacity(e.running && model.settings?.indicators != false ? 0.9 : 0))
                    .frame(width: 4, height: 4)
            }
            .help(DockModel.name(e))
            .onHover { hovered = $0 ? e.id : (hovered == e.id ? nil : hovered) }
            .onTapGesture {
                if case .folder = e.kind { stack = e.id } else { model.open(e) }
            }
            .popover(isPresented: Binding(get: { stack == e.id }, set: { if !$0 { stack = nil } })) {
                if case .folder(let p) = e.kind { FolderStack(id: p) }
            }
            .onDrag { NSItemProvider(object: e.id as NSString) }
            .onDrop(of: [.text], isTargeted: nil) { providers in
                _ = providers.first?.loadObject(ofClass: NSString.self) { s, _ in
                    guard let id = s as? String else { return }
                    DispatchQueue.main.async { model.move(id, before: e) }
                }
                return true
            }
            .contextMenu { menu(e) }
        }
    }

    @ViewBuilder
    private func face(_ e: DockEntry) -> some View {
        if case .widget(let w) = e.kind, DockTools.icons[w] != nil {
            DockToolTile(id: w, tools: tools)
        } else if case .widget(let w) = e.kind {
            DockWidgetTile(widget: w)
        } else {
            Image(nsImage: DockModel.icon(e)).resizable().interpolation(.high)
        }
    }

    @ViewBuilder
    private func menu(_ e: DockEntry) -> some View {
        Text(DockModel.name(e))
        if case .app = e.kind {
            Button(e.pinned ? "Remove from Dock" : "Keep in Dock") { model.setPinned(e, !e.pinned) }
            if e.running { Button("Quit") { model.quit(e) } }
        } else {
            Button("Remove from Dock") { model.remove(e) }
        }
    }
}

/// Folder tile click: the newest files in it (folder.recent), click opens, plus Open in Finder.
private struct FolderStack: View {
    let id: String
    @State private var files: [DPFileEntry] = []

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            ForEach(files, id: \.path) { f in
                Button { NSWorkspace.shared.open(URL(fileURLWithPath: f.path)) } label: {
                    HStack {
                        Image(nsImage: NSWorkspace.shared.icon(forFile: f.path)).resizable().frame(width: 20, height: 20)
                        Text(f.name).lineLimit(1)
                        Spacer()
                        if f.partial { Text("downloading…").font(.caption).foregroundStyle(.secondary) }
                    }
                }
                .buttonStyle(.plain)
                .onDrag { NSItemProvider(contentsOf: URL(fileURLWithPath: f.path)) ?? NSItemProvider() }
            }
            if files.isEmpty { Text("Empty").foregroundStyle(.secondary) }
            Divider()
            Button("Open in Finder") { NSWorkspace.shared.open(DockModel.folderURL(id)) }.buttonStyle(.link)
        }
        .padding(DPTokens.Space.m)
        .frame(width: 280)
        .onAppear { files = CoreStore.shared.call { try $0.folderRecent(path: DockModel.folderURL(id).path, query: "", limit: 12) } ?? [] }
    }
}

/// A dock widget tile: the core's widget face (size S) redrawn every 2 s when live, else every minute.
private struct DockWidgetTile: View {
    let widget: String
    @State private var face: DPWidgetFace?

    var body: some View {
        ZStack {
            RoundedRectangle(cornerRadius: 12).fill(.black.opacity(0.55))
            if let face { WidgetFaceView(face: face, compact: true) } else { ProgressView().controlSize(.small) }
        }
        .task {
            while !Task.isCancelled {
                face = CoreStore.shared.call {
                    try $0.widgetsFace(widget: widget, size: "S", dark: true, utcOffsetMin: Int64(TimeZone.current.secondsFromGMT() / 60))
                } ?? nil
                try? await Task.sleep(for: .seconds(face?.live == true ? 2 : 60))
            }
        }
    }
}
