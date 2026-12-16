// Compiled by make check-app. Preview mode keeps user settings and MIDI untouched.
import AppKit

@MainActor private final class PadModeWindow: NSWindow {
    var reportedVisible = false
    override var isVisible: Bool { reportedVisible }
    override var occlusionState: NSWindow.OcclusionState { reportedVisible ? .visible : [] }

    func setVisible(_ visible: Bool) {
        reportedVisible = visible
        delegate?.windowDidChangeOcclusionState?(Notification(name: NSWindow.didChangeOcclusionStateNotification, object: self))
    }
}

@main struct PadModeChecks {
    @MainActor static func main() throws {
        func decode(_ json: String) throws -> MikroSettings {
            try JSONDecoder().decode(MikroSettings.self, from: Data(json.utf8)).validated()
        }

        // Presets saved before these options existed keep note pads and unlit buttons.
        let legacy = try decode(#"{"notemaps":[60,61,62,63,56,57,58,59,52,53,54,55,48,49,50,51],"midi_channel":10}"#)
        precondition(legacy.pad_modes == Array(repeating: "note", count: 16))
        precondition(!(0..<16).contains(where: legacy.padIsCC))
        precondition(legacy.pad_cc_channels == Array(repeating: 1, count: 16))
        precondition(legacy.pad_cc_toggles == Array(repeating: false, count: 16) && legacy.button_toggles == Array(repeating: false, count: 41))
        precondition(legacy.pad_ccs[MikroModel.gridIndex(1)] == 102 && legacy.pad_ccs[MikroModel.gridIndex(16)] == 117,
                     "Default pad CCs must match the driver: pad 1 sends CC 102")

        for json in [
            #"{"pad_modes":["note"]}"#,
            #"{"pad_modes":["velocity","note","note","note","note","note","note","note","note","note","note","note","note","note","note","note"]}"#,
            #"{"pad_ccs":[128,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1]}"#,
            #"{"pad_ccs":[1]}"#,
            #"{"pad_cc_channels":[0,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1]}"#,
            #"{"pad_cc_channels":[17,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1]}"#,
            #"{"pad_cc_toggles":[true]}"#,
            #"{"button_toggles":[true,false]}"#
        ] {
            var rejected = false
            do { _ = try decode(json) } catch { rejected = true }
            precondition(rejected, "Accepted invalid pad or light setting: \(json)")
        }

        var settings = MikroSettings()
        settings.pad_modes[0] = "cc"
        settings.pad_ccs[0] = 20
        settings.pad_cc_channels[0] = 10
        settings.pad_cc_toggles[0] = true
        settings.button_toggles[22] = true
        let encoded = try JSONEncoder().encode(settings)
        let restored = try JSONDecoder().decode(MikroSettings.self, from: encoded).validated()
        precondition(restored == settings, "Preset round trips must preserve pad modes and toggles")
        let keys = Set(((try JSONSerialization.jsonObject(with: encoded)) as? [String: Any] ?? [:]).keys)
        precondition(keys.isSuperset(of: ["pad_modes", "pad_ccs", "pad_cc_channels", "pad_cc_toggles", "button_toggles"]),
                     "The driver reads these exact keys")

        _ = NSApplication.shared
        let model = MikroModel(preview: true)
        model.settings = MikroSettings()
        model.settings.midi_channel = 10
        model.appBehavior.showInDock = false

        let topLeft = 0, bottomLeft = MikroModel.gridIndex(1)
        model.selectedPads = [topLeft, bottomLeft]
        precondition(model.selectedPadMode == "note")
        model.setSelectionMode("cc")
        precondition(model.settings.padIsCC(topLeft) && model.settings.padIsCC(bottomLeft))
        precondition(model.settings.pad_cc_channels[bottomLeft] == 10,
                     "A pad switched to CC must start on the shared MIDI channel")
        model.setSelectionCCChannel(4)
        precondition(model.settings.pad_cc_channels[topLeft] == 4 && model.settings.pad_cc_channels[bottomLeft] == 4)
        model.setSelectionCCChannel(17)
        precondition(model.settings.pad_cc_channels[topLeft] == 4, "Invalid channels must be ignored")
        model.setSelectionMode("cc")
        precondition(model.settings.pad_cc_channels[topLeft] == 4, "Reselecting CC must keep the chosen channel")

        model.selectedPads = [topLeft, 1]
        precondition(model.selectedPadMode == nil, "A mixed selection has no single mode")
        model.setSelectionCCChannel(7)
        precondition(model.settings.pad_cc_channels[1] == 1, "Changing the CC channel must not touch note pads")
        model.setSelectionMode("note")
        precondition(!model.settings.padIsCC(topLeft) && model.settings.padIsCC(bottomLeft))
        // Toggle applies to the selected CC pads only.
        model.selectedPads = [topLeft, bottomLeft, 1]
        precondition(model.selectedPadToggle == false)
        model.setSelectionToggle(true)
        precondition(model.settings.pad_cc_toggles[bottomLeft] && !model.settings.pad_cc_toggles[1],
                     "Note pads must not become toggles")
        precondition(model.settings.padIsToggle(bottomLeft) && !model.settings.padIsToggle(topLeft))
        model.setSelectionMode("aftertouch")
        precondition(model.settings.pad_modes.allSatisfy { ["note", "cc"].contains($0) })

        let window = PadModeWindow(contentRect: .zero, styleMask: [.borderless], backing: .buffered, defer: true)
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
        try emit(["type": "pad", "pad": 1, "pressed": true, "velocity": 64, "note": 36,
                  "channel": 4, "mode": "cc", "cc": 102])
        precondition(model.activePads.contains(1))
        precondition(model.activity.first?.text.contains("CC 102") == true && model.activity.first?.text.contains("channel 4") == true,
                     "CC pad activity must name its CC and channel")
        try emit(["type": "pad", "pad": 1, "pressed": true, "velocity": 64, "note": 36,
                  "channel": 4, "mode": "cc", "cc": 102, "toggled": true])
        try emit(["type": "pad", "pad": 1, "pressed": false, "velocity": 0, "note": 36,
                  "channel": 4, "mode": "cc", "cc": 102, "toggled": true])
        precondition(model.toggledPads.contains(1) && !model.activePads.contains(1),
                     "A latched pad stays on after release")
        try emit(["type": "button", "button": 22, "pressed": true, "cc": 42, "value": 127, "toggled": true])
        precondition(model.toggledButtons.contains(22) && model.activity.first?.text.contains("on") == true)
        try emit(["type": "button", "button": 22, "pressed": false, "cc": 42, "value": 127, "toggled": true])
        precondition(model.toggledButtons.contains(22))
        model.panic()
        precondition(model.toggledPads.isEmpty && model.toggledButtons.isEmpty, "Panic switches toggles off")
        try emit(["type": "snapshot", "held_pads": [Bool](repeating: false, count: 16),
                  "held_buttons": [Bool](repeating: false, count: 41), "encoder_value": 64,
                  "strip_value": 0, "strip_touched": false, "encoder_alternate": false,
                  "touch_strip_alternate": false,
                  "toggled_pads": (0..<16).map { $0 == bottomLeft }, "toggled_buttons": (0..<41).map { $0 == 22 }])
        precondition(model.toggledPads == [1] && model.toggledButtons == [22], "Snapshots restore latched toggles")
        try emit(["type": "pad", "pad": 2, "pressed": true, "velocity": 96, "note": 37,
                  "channel": 10, "mode": "note", "cc": NSNull()])
        precondition(model.activity.first?.text.contains("C♯") == true, "Note pad activity is unchanged")

        let beforeReset = model.settings
        model.resetAssignments()
        precondition(model.settings.pad_modes == MikroSettings().pad_modes && model.settings.pad_cc_channels == MikroSettings().pad_cc_channels,
                     "Pad modes are MIDI assignments and reset with them")
        model.undoAssignmentReset()
        precondition(model.settings == beforeReset, "Undo must restore pad modes")

        print("Pad mode checks passed: legacy presets, validation, round trips, selection editing, toggles, activity, reset/undo.")
    }
}
