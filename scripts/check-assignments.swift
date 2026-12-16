// Compiled by make check-app. Preview mode keeps user settings and MIDI untouched.
import AppKit

@MainActor private final class AssignmentWindow: NSWindow {
    var reportedVisible = false
    override var isVisible: Bool { reportedVisible }
    override var occlusionState: NSWindow.OcclusionState { reportedVisible ? .visible : [] }

    func setVisible(_ visible: Bool) {
        reportedVisible = visible
        delegate?.windowDidChangeOcclusionState?(Notification(name: NSWindow.didChangeOcclusionStateNotification, object: self))
    }
}

@main struct AssignmentChecks {
    @MainActor static func main() throws {
        func decode(_ json: String) throws -> MikroSettings {
            try JSONDecoder().decode(MikroSettings.self, from: Data(json.utf8)).validated()
        }

        let legacy = try decode(#"{"encoder_cc":71,"touch_strip_mode":"pitch_bend"}"#)
        precondition(legacy.encoder_cc == 71 && legacy.touch_strip_mode == "pitch_bend")
        precondition(legacy.encoder_switch_button == nil && legacy.touch_strip_switch_button == nil,
                     "Existing presets must keep their original button behavior")
        precondition(legacy.encoder_alternate.cc == 74 && legacy.touch_strip_alternate.cc == 1)

        let partial = try decode(#"{"encoder_alternate":{"cc":75},"touch_strip_alternate":{"mode":"pitch_bend"}}"#)
        precondition(partial.encoder_alternate.cc == 75 && partial.encoder_alternate.step == 1)
        precondition(partial.encoder_alternate.initial == 64 && partial.touch_strip_alternate.cc == 1)
        for json in [
            #"{"encoder_switch_button":-1}"#,
            #"{"encoder_switch_button":40}"#,
            #"{"touch_strip_switch_button":40}"#,
            #"{"touch_strip_switch_button":1.5}"#,
            #"{"encoder_alternate":{"cc":128}}"#,
            #"{"encoder_alternate":{"mode":"invalid"}}"#,
            #"{"encoder_alternate":{"step":0}}"#,
            #"{"encoder_alternate":{"relative_format":"invalid"}}"#,
            #"{"encoder_alternate":{"min":70,"max":60}}"#,
            #"{"encoder_alternate":{"initial":128}}"#,
            #"{"touch_strip_alternate":{"cc":128}}"#,
            #"{"touch_strip_alternate":{"mode":"invalid"}}"#
        ] {
            var rejected = false
            do { _ = try decode(json) } catch { rejected = true }
            precondition(rejected, "Accepted invalid assignment: \(json)")
        }
        _ = try decode(#"{"encoder_switch_button":0,"touch_strip_switch_button":39}"#)

        // Presets saved before the button light existed keep buttons unlit.
        precondition(!legacy.button_idle_light && legacy.button_idle_brightness == 1)
        let lit = try decode(#"{"button_idle_light":true,"button_idle_brightness":2}"#)
        precondition(lit.button_idle_light && lit.button_idle_brightness == 2)
        for json in [#"{"button_idle_brightness":0}"#, #"{"button_idle_brightness":3}"#, #"{"button_idle_light":"yes"}"#] {
            var rejected = false
            do { _ = try decode(json) } catch { rejected = true }
            precondition(rejected, "Accepted invalid button light: \(json)")
        }

        var settings = MikroSettings()
        let originalAlternate = settings.encoderAssignment(alternate: true)
        var primary = settings.encoderAssignment(alternate: false)
        primary.cc = 11
        primary.mode = "absolute"
        primary.min = 10
        primary.max = 100
        primary.initial = 40
        settings.setEncoderAssignment(primary, alternate: false)
        precondition(settings.encoder_cc == 11 && settings.encoder_initial == 40)
        precondition(settings.encoderAssignment(alternate: true) == originalAlternate,
                     "Editing A must not change B")
        var alternate = originalAlternate
        alternate.mode = "absolute"
        alternate.step = 3
        alternate.invert = true
        alternate.min = 20
        alternate.max = 110
        alternate.initial = 70
        settings.setEncoderAssignment(alternate, alternate: true)
        precondition(settings.encoderAssignment(alternate: false) == primary)
        var stripAlternate = settings.stripAssignment(alternate: true)
        stripAlternate.mode = "pitch_bend"
        settings.setStripAssignment(stripAlternate, alternate: true)
        precondition(settings.touch_strip_mode == "cc" && settings.touch_strip_cc == 9)
        var stripPrimary = settings.stripAssignment(alternate: false)
        stripPrimary.cc = 12
        settings.setStripAssignment(stripPrimary, alternate: false)
        precondition(settings.stripAssignment(alternate: true) == stripAlternate)
        settings.encoder_switch_button = 3
        settings.touch_strip_switch_button = 10
        _ = try settings.validated()
        let encoded = try JSONEncoder().encode(settings)
        let restored = try JSONDecoder().decode(MikroSettings.self, from: encoded).validated()
        precondition(restored == settings, "Preset round trips must preserve both mappings and switch buttons")

        _ = NSApplication.shared
        let model = MikroModel(preview: true)
        model.settings = settings
        model.appBehavior.showInDock = false
        let window = AssignmentWindow(contentRect: .zero, styleMask: [.borderless], backing: .buffered, defer: true)
        model.appBehavior.attach(window: window)
        func emit(_ event: [String: Any]) throws {
            let data = try JSONSerialization.data(withJSONObject: event)
            model.consumeOutput(String(decoding: data, as: UTF8.self) + "\n")
        }
        func assignment(_ alternate: Bool, value: Int = 83) -> [String: Any] {
            ["type": "assignment", "encoder_alternate": alternate, "touch_strip_alternate": alternate,
             "encoder_value": value, "strip_value": 93, "strip_touched": true]
        }
        func snapshot(_ alternate: Bool) -> [String: Any] {
            ["type": "snapshot", "held_pads": [Bool](repeating: false, count: 16),
             "held_buttons": [Bool](repeating: false, count: 41), "encoder_value": 81,
             "strip_value": 94, "strip_touched": true, "encoder_alternate": alternate,
             "touch_strip_alternate": alternate]
        }

        try emit(assignment(true))
        precondition(!model.encoderAlternate && !model.touchStripAlternate && model.activity.isEmpty,
                     "Hidden editors must ignore queued assignment events")
        window.setVisible(true)
        try emit(assignment(true))
        precondition(!model.encoderAlternate, "Reopening must wait for the authoritative snapshot")
        try emit(snapshot(true))
        precondition(model.encoderAlternate && model.touchStripAlternate)
        precondition(model.activeEncoderAssignment == alternate && model.activeStripAssignment == stripAlternate)
        precondition(model.encoderValue == 81 && model.stripValue == 94 && model.stripTouched)
        precondition(model.activity.isEmpty, "A snapshot must not manufacture assignment activity")

        try emit(assignment(false, value: 45))
        precondition(!model.encoderAlternate && !model.touchStripAlternate && model.encoderValue == 45)
        precondition(model.activeEncoderAssignment == primary && model.activeStripAssignment == stripPrimary)
        try emit(assignment(true))
        precondition(model.encoderAlternate && model.touchStripAlternate && model.encoderValue == 83)
        precondition(model.settings == settings, "Hardware switching must not rewrite saved mappings")
        try emit(["type": "encoder", "cc": 74, "value": 86, "delta": 3])
        precondition(model.activity.first?.text.contains("CC 74") == true,
                     "Knob activity must identify the active assignment")
        try emit(["type": "strip", "cc": 1, "mode": "pitch_bend", "value": 101, "touched": true])
        precondition(model.activity.first?.text.contains("pitch bend") == true)
        try emit(["type": "button", "button": 3, "pressed": true, "cc": 23, "value": 127])
        precondition(model.activeButtons.contains(3))
        precondition(!model.activity.contains { $0.text.contains("Volume") && $0.text.contains("CC 23") },
                     "A consumed switch button must not be described as a MIDI CC press")
        try emit(["type": "button", "button": 3, "pressed": false, "cc": 23, "value": 0])
        precondition(!model.activeButtons.contains(3))

        model.panic()
        precondition(model.encoderAlternate && model.touchStripAlternate, "Panic must preserve the chosen assignments")
        let count = model.activity.count
        window.setVisible(false)
        try emit(assignment(false))
        precondition(model.encoderAlternate && model.touchStripAlternate && model.activity.count == count)
        window.setVisible(true)
        try emit(snapshot(false))
        precondition(!model.encoderAlternate && !model.touchStripAlternate,
                     "Reopening must recover assignment changes made in the background")

        try emit(assignment(true))
        model.settings.encoder_switch_button = model.settings.touch_strip_switch_button
        precondition(!model.encoderAlternate && !model.touchStripAlternate,
                     "Joining the knob to the strip's switch must align both controls on A")
        model.settings = settings
        try emit(assignment(true))
        model.settings.touch_strip_switch_button = model.settings.encoder_switch_button
        precondition(!model.encoderAlternate && !model.touchStripAlternate,
                     "Joining the strip to the knob's switch must align both controls on A")
        model.settings = settings

        model.settings.pad_colors = [Int](repeating: 8, count: 16)
        model.settings.pad_idle_brightness = 2
        model.settings.button_idle_light = true
        model.settings.button_idle_brightness = 2
        let beforeReset = model.settings
        model.resetAssignments()
        precondition(model.settings.button_idle_light && model.settings.button_idle_brightness == 2,
                     "Reset keeps the button light, like pad colors and brightness")
        precondition(model.settings.encoder_switch_button == nil && model.settings.touch_strip_switch_button == nil)
        precondition(model.settings.encoder_alternate == MikroSettings().encoder_alternate)
        precondition(model.settings.touch_strip_alternate == MikroSettings().touch_strip_alternate)
        precondition(model.settings.pad_colors == beforeReset.pad_colors && model.settings.pad_idle_brightness == 2)
        model.undoAssignmentReset()
        precondition(model.settings == beforeReset, "Undo must restore switch buttons and both assignments")

        print("Assignment checks passed: legacy presets, validation, independent mappings, preset round trips, live switching, background snapshots, activity, panic, reset/undo, button light.")
    }
}
