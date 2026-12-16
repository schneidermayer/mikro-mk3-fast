// Compiled by make check-app. Preview mode keeps user settings and MIDI untouched.
import AppKit

@MainActor private final class StripWindow: NSWindow {
    var reportedVisible = false
    override var isVisible: Bool { reportedVisible }
    override var occlusionState: NSWindow.OcclusionState { reportedVisible ? .visible : [] }

    func setVisible(_ visible: Bool) {
        reportedVisible = visible
        delegate?.windowDidChangeOcclusionState?(Notification(name: NSWindow.didChangeOcclusionStateNotification, object: self))
    }
}

@main struct StripDisplayChecks {
    @MainActor static func main() throws {
        _ = NSApplication.shared
        let model = MikroModel(preview: true)
        model.settings = MikroSettings()
        model.appBehavior.showInDock = false
        let window = StripWindow(contentRect: .zero, styleMask: [.borderless], backing: .buffered, defer: true)
        model.appBehavior.attach(window: window)
        window.setVisible(true)
        func emit(_ event: [String: Any]) throws {
            let data = try JSONSerialization.data(withJSONObject: event)
            model.consumeOutput(String(decoding: data, as: UTF8.self) + "\n")
        }
        func snapshot(display: Any) -> [String: Any] {
            ["type": "snapshot", "held_pads": [Bool](repeating: false, count: 16),
             "held_buttons": [Bool](repeating: false, count: 41), "encoder_value": 64,
             "strip_value": 0, "strip_touched": false, "encoder_alternate": false,
             "touch_strip_alternate": false, "strip_display": display]
        }
        try emit(snapshot(display: NSNull()))
        precondition(model.stripDisplay == nil, "A CC strip that has sent nothing shows no value")

        // The strip display follows the driver: held CC values and the pitch-bend center.
        try emit(["type": "strip", "value": 90, "touched": true, "cc": 9, "mode": "cc", "display": 90])
        try emit(["type": "strip", "value": 90, "touched": false, "cc": 9, "mode": "cc", "display": 90])
        precondition(model.stripDisplay == 90 && !model.stripTouched, "A released CC strip keeps showing its value")
        try emit(["type": "strip", "value": 64, "touched": false, "cc": 9, "mode": "pitch_bend", "display": 64])
        precondition(model.stripDisplay == 64, "Pitch bend springs back to the center")
        try emit(["type": "assignment", "encoder_alternate": false, "touch_strip_alternate": true,
                  "encoder_value": 64, "strip_value": 64, "strip_touched": false, "strip_display": NSNull()])
        precondition(model.stripDisplay == nil, "An assignment that has sent nothing shows no value")
        try emit(["type": "strip", "value": 30, "touched": true])
        precondition(model.stripDisplay == 30, "Events without a display value fall back to the touch")

        // Reopening restores the display from the snapshot.
        window.setVisible(false)
        window.setVisible(true)
        try emit(snapshot(display: 64))
        precondition(model.stripDisplay == 64)

        print("Strip display checks passed: unknown values, held CC values, pitch-bend center, assignments, snapshots.")
    }
}
