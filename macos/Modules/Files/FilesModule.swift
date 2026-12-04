// Files module: the DockPlus file manager window (places, list, back/up, search, new folder, rename, trash with undo).

import AppKit
import SwiftUI

@MainActor
final class FilesModule: MacModule {
    private var window: NSWindow?

    func start() {}

    func switchedOn() { open() }

    func stop() {
        window?.close()
        window = nil
    }

    func open() {
        let w = window ?? NSWindow(contentRect: NSRect(x: 0, y: 0, width: 820, height: 520),
                                   styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
        if window == nil {
            w.title = "Files"
            w.isReleasedWhenClosed = false
            w.contentView = NSHostingView(rootView: FilesView(model: FilesModel()))
            w.center()
            window = w
        }
        w.makeKeyAndOrderFront(nil)
        NSApp.activate()
    }
}

struct FileRow: Identifiable, Hashable {
    let url: URL
    let isDir: Bool
    let bytes: Int64
    let modified: Date
    var id: URL { url }
    var name: String { url.lastPathComponent }
}

@MainActor
final class FilesModel: ObservableObject {
    @Published private(set) var folder = FileManager.default.homeDirectoryForCurrentUser
    @Published private(set) var rows: [FileRow] = []
    @Published var query = "" { didSet { load() } }
    @Published var showHidden = false { didSet { load() } }
    @Published var error: String?
    private var history: [URL] = []
    /// Last trash: (where it went, where it was), for Undo.
    private var trashed: [(URL, URL)] = []

    static let places: [(String, String, URL)] = {
        let fm = FileManager.default
        let dir = { (d: FileManager.SearchPathDirectory) in fm.urls(for: d, in: .userDomainMask)[0] }
        return [("Home", "house", fm.homeDirectoryForCurrentUser), ("Desktop", "menubar.dock.rectangle", dir(.desktopDirectory)),
                ("Documents", "doc", dir(.documentDirectory)), ("Downloads", "arrow.down.circle", dir(.downloadsDirectory)),
                ("Applications", "square.grid.2x2", URL(fileURLWithPath: "/Applications"))]
    }()

    init() { load() }

    func go(_ url: URL, push: Bool = true) {
        if push, url != folder { history.append(folder) }
        folder = url
        query = ""
        load()
    }

    func back() { if let u = history.popLast() { go(u, push: false) } }
    func up() { go(folder.deletingLastPathComponent()) }
    var canBack: Bool { !history.isEmpty }
    var canUndo: Bool { !trashed.isEmpty }

    func load() {
        let keys: [URLResourceKey] = [.isDirectoryKey, .fileSizeKey, .contentModificationDateKey]
        do {
            let urls = try FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: keys,
                                                                   options: showHidden ? [] : [.skipsHiddenFiles])
            rows = urls.compactMap { u in
                guard query.isEmpty || u.lastPathComponent.localizedCaseInsensitiveContains(query) else { return nil }
                let v = try? u.resourceValues(forKeys: Set(keys))
                return FileRow(url: u, isDir: v?.isDirectory ?? false, bytes: Int64(v?.fileSize ?? 0),
                               modified: v?.contentModificationDate ?? .distantPast)
            }
            .sorted { ($0.isDir ? 0 : 1, $0.name.lowercased()) < ($1.isDir ? 0 : 1, $1.name.lowercased()) }
            error = nil
        } catch {
            rows = []
            self.error = error.localizedDescription
        }
    }

    func open(_ r: FileRow) {
        if r.isDir, r.url.pathExtension != "app" { go(r.url) } else { NSWorkspace.shared.open(r.url) }
    }

    func rename(_ r: FileRow, to name: String) {
        guard !name.isEmpty, name != r.name else { return }
        attempt { try FileManager.default.moveItem(at: r.url, to: r.url.deletingLastPathComponent().appendingPathComponent(name)) }
    }

    func newFolder(_ name: String) {
        attempt { try FileManager.default.createDirectory(at: folder.appendingPathComponent(name), withIntermediateDirectories: false) }
    }

    func trash(_ items: [FileRow]) {
        attempt {
            for r in items {
                var out: NSURL?
                try FileManager.default.trashItem(at: r.url, resultingItemURL: &out)
                if let out { trashed.append((out as URL, r.url)) }
            }
        }
    }

    func undoTrash() {
        guard let (from, to) = trashed.popLast() else { return }
        attempt { try FileManager.default.moveItem(at: from, to: to) }
    }

    private func attempt(_ body: () throws -> Void) {
        do { try body() } catch { self.error = error.localizedDescription }
        load()
    }
}
