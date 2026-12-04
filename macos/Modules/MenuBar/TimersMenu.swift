// Timers in the menu bar: fixed-width countdown label + panel with the list and presets (views observe CoreStore.shared directly; the bar label is a plain string ticked by CoreStore.now).

import SwiftUI

extension DPTimer {
    var endDate: Date? { endsAtMs.map { Date(timeIntervalSince1970: Double($0) / 1000) } }
}

struct TimersBarLabel: View {
    @ObservedObject private var core = CoreStore.shared

    var body: some View {
        if let t = core.timers.filter({ $0.state == "running" }).min(by: { ($0.endsAtMs ?? 0) < ($1.endsAtMs ?? 0) }),
           let end = t.endDate {
            let left = Int(max(0, end.timeIntervalSince(core.now)).rounded(.up))
            Text(String(format: "%d:%02d", left / 60, left % 60)).monospacedDigit()
        } else {
            Image(systemName: "timer")
        }
    }
}

struct TimersMenu: View {
    @ObservedObject private var core = CoreStore.shared
    private let presets: [UInt64] = [1, 5, 25]

    var body: some View {
        VStack(alignment: .leading, spacing: DPTokens.Space.s) {
            ForEach(core.timers) { t in TimerRow(timer: t) }
            if !core.timers.isEmpty { Divider() }
            HStack {
                ForEach(presets, id: \.self) { m in
                    Button("\(m) min") {
                        core.perform { try $0.timerStart(label: "\(m) min", durationMs: m * 60_000, surface: "menubar") }
                    }
                }
            }
            if let e = core.lastError { Text(e).font(.caption).foregroundStyle(.red) }
        }
        .padding(DPTokens.Space.m)
    }
}

private struct TimerRow: View {
    @ObservedObject private var core = CoreStore.shared
    let timer: DPTimer

    var body: some View {
        HStack {
            Text(timer.label)
            Spacer()
            switch timer.state {
            case "running":
                if let end = timer.endDate {
                    Text(timerInterval: Date.now...max(end, .now), countsDown: true).monospacedDigit()
                }
                Button { core.perform { try $0.timerPause(id: timer.id) } } label: { Image(systemName: "pause.fill") }
            case "paused":
                Text(Duration.milliseconds(Int64(timer.remainingMs)).formatted(.time(pattern: .minuteSecond)))
                    .monospacedDigit()
                Button { core.perform { try $0.timerResume(id: timer.id) } } label: { Image(systemName: "play.fill") }
            default:
                Text("Done")
                Button { core.perform { try $0.timerDismiss(id: timer.id) } } label: { Image(systemName: "checkmark") }
            }
            if timer.state != "finished" {
                Button { core.perform { try $0.timerCancel(id: timer.id) } } label: { Image(systemName: "xmark") }
            }
        }
        .buttonStyle(.borderless)
    }
}
