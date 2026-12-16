// Compiled by make check-app. Preview mode keeps user settings and MIDI untouched.
import AppKit

@MainActor private final class FixedVelocityWindow: NSWindow {
    var reportedVisible = false
    override var isVisible: Bool { reportedVisible }
    override var occlusionState: NSWindow.OcclusionState { reportedVisible ? .visible : [] }

    func setVisible(_ visible: Bool) {
        reportedVisible = visible
        delegate?.windowDidChangeOcclusionState?(Notification(name: NSWindow.didChangeOcclusionStateNotification, object: self))
    }
}

@main struct FixedVelocityChecks {
    @MainActor static func main() throws {
        func decode(_ json: String) throws -> MikroSettings {
            try JSONDecoder().decode(MikroSettings.self, from: Data(json.utf8)).validated()
        }

        // Presets saved before fixed velocity existed play dynamically.
        let legacy = try decode(#"{"encoder_switch_button":26}"#)
        precondition(!legacy.fixed_velocity && legacy.fixed_velocity_value == 100 && !legacy.fixed_velocity_button)
        for json in [
            #"{"fixed_velocity_value":0}"#,
            #"{"fixed_velocity_value":128}"#,
            #"{"fixed_velocity":"yes"}"#,
            #"{"fixed_velocity_button":true,"encoder_switch_button":26}"#,
            #"{"fixed_velocity_button":true,"touch_strip_switch_button":26}"#
        ] {
            var rejected = false
            do { _ = try decode(json) } catch { rejected = true }
            precondition(rejected, "Accepted invalid fixed velocity setting: \(json)")
        }
        var settings = MikroSettings()
        settings.fixed_velocity = true
        settings.fixed_velocity_value = 90
        settings.fixed_velocity_button = true
        let encoded = try JSONEncoder().encode(settings)
        let restored = try JSONDecoder().decode(MikroSettings.self, from: encoded).validated()
        precondition(restored == settings, "Preset round trips must preserve fixed velocity")

        _ = NSApplication.shared
        let model = MikroModel(preview: true)
        model.settings = MikroSettings()
        model.appBehavior.showInDock = false
        let window = FixedVelocityWindow(contentRect: .zero, styleMask: [.borderless], backing: .buffered, defer: true)
        model.appBehavior.attach(window: window)
        window.setVisible(true)
        func emit(_ event: [String: Any]) throws {
            let data = try JSONSerialization.data(withJSONObject: event)
            model.consumeOutput(String(decoding: data, as: UTF8.self) + "\n")
        }
        try emit(["type": "snapshot", "held_pads": [Bool](repeating: false, count: 16),
                  "held_buttons": [Bool](repeating: false, count: 41), "encoder_value": 64,
                  "strip_value": 0, "strip_touched": false, "encoder_alternate": false,
                  "touch_strip_alternate": false])

        // The hardware Fixed Velocity button updates the saved setting, even in the background.
        model.settings.fixed_velocity_button = true
        precondition(model.assignmentSwitchLabel(for: MikroSettings.fixedVelocityButton) == "Fixed velocity on/off")
        try emit(["type": "button", "button": 26, "pressed": true, "cc": 46, "value": 127])
        precondition(!model.activity.contains { $0.text.contains("CC 46") },
                     "A reserved Fixed Velocity button must not be described as a CC press")
        window.setVisible(false)
        try emit(["type": "fixed_velocity", "enabled": true])
        precondition(model.settings.fixed_velocity, "Hardware toggles must reach the saved settings while hidden")
        window.setVisible(true)
        try emit(["type": "fixed_velocity", "enabled": false])
        precondition(!model.settings.fixed_velocity && model.activity.first?.text.contains("Fixed velocity") == true)
        precondition(model.settings.fixedVelocityButtonAvailable)
        model.settings.fixed_velocity_button = false
        model.settings.encoder_switch_button = MikroSettings.fixedVelocityButton
        precondition(!model.settings.fixedVelocityButtonAvailable, "Fixed Velocity cannot be reserved twice")

        print("Fixed velocity checks passed: legacy presets, validation, round trips, hardware toggle, reserved button.")
    }
}
