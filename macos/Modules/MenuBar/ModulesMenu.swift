// Module switches in the DockPlus menu: one toggle per macOS module, plus Open Files, Add Widget, Settings and Quit.

import SwiftUI

struct ModulesMenu: View {
    @ObservedObject private var host = ModuleHost.shared

    var body: some View {
        VStack(alignment: .leading, spacing: DPTokens.Space.s) {
            Text("Modules").font(.caption).foregroundStyle(.secondary)
            ForEach(host.modules, id: \.id) { m in
                HStack {
                    Text(m.name)
                    Spacer()
                    Toggle("", isOn: Binding(get: { host.on[m.id] ?? false }, set: { host.set(m.id, $0) }))
                        .labelsHidden()
                        .toggleStyle(.switch)
                        .controlSize(.mini)
                }
            }
            Divider()
            if host.on["files"] == true {
                Button("Open Files") { host.module("files", as: FilesModule.self)?.open() }.buttonStyle(.link)
            }
            if host.on["widgets"] == true {
                Button("Add Widget…") { host.module("widgets", as: WidgetsModule.self)?.openGallery() }.buttonStyle(.link)
            }
            Button("Settings…") { SettingsWindow.open() }.buttonStyle(.link)
            Button("Quit DockPlus") { NSApp.terminate(nil) }.buttonStyle(.link)
        }
        .padding(.horizontal, DPTokens.Space.m)
        .padding(.bottom, DPTokens.Space.m)
    }
}
