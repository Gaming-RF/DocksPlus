// Ring: the one sound + notification when this app owns a finished timer.

import AppKit

enum Ring {
    static func play(_ timer: DPTimer) {
        NSSound(named: "Glass")?.play()
    }
}
