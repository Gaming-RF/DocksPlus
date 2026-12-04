// Files window layout: places sidebar, toolbar (back, up, path, search), sortable table, rename / new folder sheets.

import SwiftUI

struct FilesView: View {
    @ObservedObject var model: FilesModel
    @State private var selection = Set<URL>()
    @State private var naming: FileRow?
    @State private var newFolder = false

    var body: some View {
        NavigationSplitView {
            List(FilesModel.places, id: \.2) { p in
                Button { model.go(p.2) } label: { Label(p.0, systemImage: p.1) }
                    .buttonStyle(.plain)
                    .fontWeight(model.folder == p.2 ? .semibold : .regular)
            }
            .navigationSplitViewColumnWidth(160)
        } detail: {
            VStack(spacing: 0) {
                table
                if let e = model.error { Text(e).font(.caption).foregroundStyle(.red).padding(6) }
                Text("\(model.rows.count) items").font(.caption).foregroundStyle(.secondary).padding(6)
            }
            .toolbar { toolbar }
            .navigationTitle(model.folder.lastPathComponent)
        }
        .sheet(item: $naming) { r in nameSheet("Rename", initial: r.name) { model.rename(r, to: $0) } }
        .sheet(isPresented: $newFolder) { nameSheet("New Folder", initial: "untitled folder") { model.newFolder($0) } }
    }

    private var table: some View {
        Table(model.rows, selection: $selection) {
            TableColumn("Name") { r in
                Label { Text(r.name) } icon: { Image(nsImage: NSWorkspace.shared.icon(forFile: r.url.path)).resizable().frame(width: 16, height: 16) }
            }
            TableColumn("Size") { r in Text(r.isDir ? "—" : ByteCountFormatter.string(fromByteCount: r.bytes, countStyle: .file)) }
                .width(80)
            TableColumn("Modified") { r in Text(r.modified, format: .dateTime.day().month().year().hour().minute()) }
                .width(150)
        }
        .contextMenu(forSelectionType: URL.self) { urls in
            let rows = model.rows.filter { urls.contains($0.url) }
            if let r = rows.first {
                Button("Open") { model.open(r) }
                Button("Rename…") { naming = r }.disabled(rows.count != 1)
                Button("Show in Finder") { NSWorkspace.shared.activateFileViewerSelecting(rows.map(\.url)) }
                Divider()
                Button("Move to Trash") { model.trash(rows) }
            }
        } primaryAction: { urls in
            model.rows.filter { urls.contains($0.url) }.forEach(model.open)
        }
        .onDeleteCommand { model.trash(model.rows.filter { selection.contains($0.url) }) }
    }

    @ToolbarContentBuilder
    private var toolbar: some ToolbarContent {
        ToolbarItemGroup(placement: .navigation) {
            Button { model.back() } label: { Image(systemName: "chevron.left") }.disabled(!model.canBack).help("Back")
            Button { model.up() } label: { Image(systemName: "chevron.up") }.help("Enclosing folder")
        }
        ToolbarItemGroup {
            Button { newFolder = true } label: { Image(systemName: "folder.badge.plus") }.help("New Folder")
            Button { model.undoTrash() } label: { Image(systemName: "arrow.uturn.backward") }.disabled(!model.canUndo).help("Undo Move to Trash")
            Toggle(isOn: $model.showHidden) { Image(systemName: "eye") }.help("Show hidden files")
            TextField("Search", text: $model.query).frame(width: 160).textFieldStyle(.roundedBorder)
        }
    }

    /// Name field with the stem pre-selected is AppKit-only; here the whole name is editable and Return confirms.
    private func nameSheet(_ title: String, initial: String, done: @escaping (String) -> Void) -> some View {
        NameSheet(title: title, initial: initial, done: done)
    }
}

private struct NameSheet: View {
    let title: String
    let initial: String
    let done: (String) -> Void
    @State private var text = ""
    @FocusState private var focused: Bool
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(alignment: .leading, spacing: DPTokens.Space.m) {
            Text(title).font(.headline)
            TextField("Name", text: $text).focused($focused).onSubmit(confirm).frame(width: 280)
            HStack { Spacer(); Button("Cancel") { dismiss() }; Button(title, action: confirm).keyboardShortcut(.defaultAction) }
        }
        .padding(DPTokens.Space.l)
        .onAppear { text = initial; focused = true }
    }

    private func confirm() { done(text); dismiss() }
}
