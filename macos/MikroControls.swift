import SwiftUI

struct KnobWorkspace: View {
    @Bindable var model: MikroModel
    @Environment(\.accessibilityReduceMotion) var reduceMotion

    @State private var editingAlternate = false
    private var assignment: EncoderAssignment { model.settings.encoderAssignment(alternate: editingAlternate) }
    private var absolute: Bool { model.activeEncoderAssignment.mode == "absolute" }
    private var editingAbsolute: Bool { assignment.mode == "absolute" }
    private var normalized: Double {
        let span = max(1, model.activeEncoderAssignment.max - model.activeEncoderAssignment.min)
        return min(1, max(0, Double(model.encoderValue - model.activeEncoderAssignment.min) / Double(span)))
    }
    private var formatDetail: String {
        switch assignment.relative_format {
        case "twos_complement": return "Clockwise 1 · counterclockwise 127"
        case "sign_magnitude": return "Clockwise 1 · counterclockwise 65"
        default: return "Clockwise 65 · counterclockwise 63"
        }
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                AssignmentSwitchingCard(control: "Knob", switchButton: $model.settings.encoder_switch_button,
                    editingAlternate: $editingAlternate, activeAlternate: model.encoderAlternate, connected: model.connected)
                HStack(alignment: .top, spacing: 28) {
                    knobMonitor.frame(width: 260)
                    Rectangle().fill(Studio.line).frame(width: 1)
                    mapping.frame(maxWidth: .infinity, alignment: .leading)
                }.padding(26).background(Studio.surface, in: RoundedRectangle(cornerRadius: 15))

                HStack(alignment: .top, spacing: 14) {
                    knobButton(39, title: "Press", icon: "hand.tap")
                    knobButton(40, title: "Touch", icon: "hand.point.up")
                    VStack(alignment: .leading, spacing: 9) {
                        overline("MIDI LEARN")
                        Text("Assign the knob using MIDI Learn in your DAW. Match the relative format when using relative mode.")
                            .font(.system(size: 11)).foregroundStyle(Studio.muted).lineSpacing(3).fixedSize(horizontal: false, vertical: true)
                    }.padding(18).frame(maxWidth: .infinity, alignment: .leading).background(Studio.accent.opacity(0.055), in: RoundedRectangle(cornerRadius: 11))
                }
            }.padding(28)
        }
    }

    private var knobMonitor: some View {
        VStack(spacing: 19) {
            HStack { overline("ROTARY ENCODER"); Spacer(); liveBadge(model.connected ? (model.encoderHasActivity ? "Live" : "Ready") : "Disconnected", active: model.connected) }
            ZStack {
                ForEach(0..<41) { tick in
                    Capsule().fill(tick % 5 == 0 ? Studio.muted.opacity(0.65) : Studio.muted.opacity(0.2))
                        .frame(width: tick % 5 == 0 ? 2 : 1, height: tick % 5 == 0 ? 9 : 5)
                        .offset(y: -103).rotationEffect(.degrees(Double(tick) * 6.75 - 135))
                }
                Circle().trim(from: 0.125, to: 0.875).stroke(Studio.line, style: StrokeStyle(lineWidth: 4, lineCap: .round)).rotationEffect(.degrees(90)).frame(width: 180, height: 180)
                if absolute {
                    Circle().trim(from: 0.125, to: 0.125 + normalized * 0.75)
                        .stroke(Studio.accent, style: StrokeStyle(lineWidth: 4, lineCap: .round)).rotationEffect(.degrees(90))
                        .frame(width: 180, height: 180).shadow(color: Studio.accent.opacity(0.25), radius: 10)
                        .animation(reduceMotion ? nil : .easeOut(duration: 0.1), value: model.encoderValue)
                }
                Circle().fill(LinearGradient(colors: [Color(hex: 0x323B3D), Studio.inset], startPoint: .topLeading, endPoint: .bottomTrailing))
                    .overlay(Circle().strokeBorder(Studio.text.opacity(0.08), lineWidth: 1))
                    .frame(width: 153, height: 153).shadow(color: .black.opacity(0.4), radius: 14, y: 9)
                Circle().strokeBorder(Studio.line, lineWidth: 1).frame(width: 129, height: 129)
                Capsule().fill(Studio.accent).frame(width: 4, height: 15).offset(y: -61)
                    .rotationEffect(.degrees(absolute ? -135 + normalized * 270 : model.encoderRotation))
                    .shadow(color: Studio.accent.opacity(0.5), radius: 5)
                    .animation(reduceMotion ? nil : .easeOut(duration: 0.09), value: absolute ? Double(model.encoderValue) : model.encoderRotation)
                VStack(spacing: 5) {
                    Text(absolute ? String(model.encoderValue) : model.encoderHasActivity ? (model.encoderLastDelta > 0 ? "+\(model.encoderLastDelta)" : "\(model.encoderLastDelta)") : "—")
                        .font(.system(size: 34, weight: .medium, design: .monospaced)).foregroundStyle(Studio.text).contentTransition(.numericText())
                    Text(absolute ? (model.encoderHasActivity || model.settings.encoder_switch_button != nil ? "VALUE" : "INITIAL") : "LAST DELTA")
                        .font(.system(size: 8, weight: .semibold)).tracking(1.5).foregroundStyle(Studio.muted)
                }
            }.frame(width: 226, height: 226)
            HStack {
                VStack(alignment: .leading, spacing: 5) { overline("MIDI CC"); Text(String(format: "%03d", model.activeEncoderAssignment.cc)).font(.system(size: 16, weight: .medium, design: .monospaced)) }
                Spacer()
                VStack(alignment: .trailing, spacing: 5) { overline("MODE"); Text(absolute ? "Absolute" : "Relative").font(.system(size: 13, weight: .medium)).foregroundStyle(Studio.accent) }
            }
            Text("Assignment \(model.encoderAlternate ? "B" : "A") · Turn the knob to see its value.").font(.system(size: 10)).foregroundStyle(Studio.muted)
        }
    }

    private var mapping: some View {
        VStack(alignment: .leading, spacing: 18) {
            HStack { overline("KNOB MAPPING"); Text("Editing \(editingAlternate ? "B" : "A")").font(.system(size: 10)).foregroundStyle(Studio.accent); Spacer(); Text("Channel \(model.settings.midi_channel)").font(.system(size: 10)).foregroundStyle(Studio.muted) }
            HStack { Text("MIDI control change"); Spacer(); MIDIIntegerField(value: mappingValue(\.cc), range: 0...127, label: "Knob MIDI CC") }
            Picker("Knob mode", selection: mappingValue(\.mode)) { Text("Relative").tag("relative"); Text("Absolute").tag("absolute") }.pickerStyle(.segmented).labelsHidden()
            VStack(alignment: .leading, spacing: 9) {
                if editingAbsolute {
                    overline("VALUE RANGE")
                    HStack(spacing: 15) {
                        rangeValue("Minimum", binding: Binding(get: { assignment.min }, set: { setMinimum($0) }), range: 0...(assignment.max - 1))
                        rangeValue("Maximum", binding: Binding(get: { assignment.max }, set: { setMaximum($0) }), range: (assignment.min + 1)...127)
                        rangeValue("Initial", binding: mappingValue(\.initial), range: assignment.min...assignment.max)
                    }
                    Text("Turning sends values within this range.").font(.system(size: 10)).foregroundStyle(Studio.muted).fixedSize(horizontal: false, vertical: true)
                } else {
                    overline("DAW ENCODER FORMAT")
                    Picker("Encoder format", selection: mappingValue(\.relative_format)) {
                        Text("64 offset").tag("offset")
                        Text("Two’s complement").tag("twos_complement")
                        Text("Sign magnitude").tag("sign_magnitude")
                    }.labelsHidden().frame(maxWidth: .infinity, alignment: .leading)
                    Text(formatDetail + (assignment.invert ? " · reversed" : ""))
                        .font(.system(size: 10, design: .monospaced)).foregroundStyle(Studio.muted)
                }
            }.padding(14).frame(maxWidth: .infinity, alignment: .leading).background(Studio.inset, in: RoundedRectangle(cornerRadius: 9))
            HStack {
                VStack(alignment: .leading, spacing: 4) { Text("Step size"); Text(editingAbsolute ? "Value change per detent" : "MIDI increments per detent").font(.system(size: 10)).foregroundStyle(Studio.muted) }
                Spacer()
                MIDIIntegerField(value: mappingValue(\.step), range: 1...16, label: "Knob step size")
            }
            Toggle("Reverse direction", isOn: mappingValue(\.invert)).toggleStyle(.switch).controlSize(.small)
        }
    }

    private func mappingValue<Value>(_ keyPath: WritableKeyPath<EncoderAssignment, Value>) -> Binding<Value> {
        Binding(get: { assignment[keyPath: keyPath] }, set: { value in
            var next = assignment
            next[keyPath: keyPath] = value
            model.settings.setEncoderAssignment(next, alternate: editingAlternate)
        })
    }

    private func setMinimum(_ value: Int) {
        var next = assignment
        next.min = min(max(0, value), next.max - 1)
        next.initial = max(next.initial, next.min)
        model.settings.setEncoderAssignment(next, alternate: editingAlternate)
    }

    private func setMaximum(_ value: Int) {
        var next = assignment
        next.max = max(min(127, value), next.min + 1)
        next.initial = min(next.initial, next.max)
        model.settings.setEncoderAssignment(next, alternate: editingAlternate)
    }

    private func rangeValue(_ title: String, binding: Binding<Int>, range: ClosedRange<Int>) -> some View {
        VStack(alignment: .leading, spacing: 7) {
            Text(title).font(.system(size: 10)).foregroundStyle(Studio.muted)
            MIDIIntegerField(value: binding, range: range, label: "Knob \(title.lowercased())")
        }.frame(maxWidth: .infinity, alignment: .leading)
    }

    private func knobButton(_ index: Int, title: String, icon: String) -> some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack(spacing: 8) {
                Image(systemName: icon).foregroundStyle(Studio.accent)
                Text(title).font(.system(size: 13, weight: .medium))
                Spacer()
                Circle().fill(model.activeButtons.contains(index) ? Studio.accent : Studio.muted.opacity(0.25)).frame(width: 5, height: 5)
            }
            if let label = model.assignmentSwitchLabel(for: index) {
                Label(label, systemImage: "arrow.triangle.2.circlepath")
                    .font(.system(size: 11)).foregroundStyle(Studio.accent)
            } else {
                HStack { Text("CC").font(.system(size: 11, design: .monospaced)).foregroundStyle(Studio.muted); Spacer(); MIDIIntegerField(value: Binding(get: { model.settings.button_ccs[index] }, set: { model.settings.button_ccs[index] = $0 }), range: 0...127, label: "Knob \(title.lowercased()) CC") }
            }
        }.padding(18).frame(width: 150).background(Studio.surface, in: RoundedRectangle(cornerRadius: 11))
    }
}

struct TouchStripWorkspace: View {
    @Bindable var model: MikroModel
    @Environment(\.accessibilityReduceMotion) var reduceMotion
    @State private var editingAlternate = false
    private var assignment: StripAssignment { model.settings.stripAssignment(alternate: editingAlternate) }
    private var pitchBend: Bool { assignment.mode == "pitch_bend" }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                AssignmentSwitchingCard(control: "Touch strip", switchButton: $model.settings.touch_strip_switch_button,
                    editingAlternate: $editingAlternate, activeAlternate: model.touchStripAlternate, connected: model.connected)
                VStack(alignment: .leading, spacing: 25) {
                    HStack {
                        overline("TOUCH STRIP")
                        Spacer()
                        liveBadge(model.connected ? (model.stripTouched ? "Touch active" : "Ready") : "Disconnected", active: model.connected)
                    }
                    HStack(alignment: .firstTextBaseline, spacing: 12) {
                        Text(stripReadout).font(.system(size: 46, weight: .medium, design: .monospaced)).tracking(-2)
                        Text(livePitchBend ? "BEND · 0 = CENTER" : "VALUE / 127").font(.system(size: 9, weight: .semibold)).tracking(1.4).foregroundStyle(Studio.muted)
                        Spacer()
                        Text("\(model.touchStripAlternate ? "B" : "A") · " + (model.activeStripAssignment.mode == "pitch_bend" ? "Pitch bend" : "CC \(model.activeStripAssignment.cc)")).font(.system(size: 13, weight: .medium)).foregroundStyle(Studio.accent)
                    }
                    HStack(spacing: 6) {
                        ForEach(0..<32) { segment in
                            RoundedRectangle(cornerRadius: 3)
                                .fill(segmentLit(segment) ? Studio.accent.opacity(model.stripTouched ? 1 : 0.6) : Studio.accent.opacity(0.07))
                                .frame(height: 43)
                        }
                    }.padding(13).background(Studio.inset, in: RoundedRectangle(cornerRadius: 10))
                        .shadow(color: Studio.accent.opacity(model.stripTouched ? 0.08 : 0), radius: 18)
                        .animation(reduceMotion ? nil : .easeOut(duration: 0.07), value: model.stripDisplay)
                    HStack { Text(livePitchBend ? "DOWN" : "LEFT"); Spacer(); if livePitchBend { Text("CENTER") ; Spacer() }; Text(livePitchBend ? "UP" : "RIGHT") }.font(.system(size: 10)).foregroundStyle(Studio.muted)
                }.padding(26).background(Studio.surface, in: RoundedRectangle(cornerRadius: 14))
                HStack(alignment: .top, spacing: 18) {
                    VStack(alignment: .leading, spacing: 20) {
                        HStack { overline("STRIP MAPPING"); Text("Editing \(editingAlternate ? "B" : "A")").font(.system(size: 10)).foregroundStyle(Studio.accent) }
                        Picker("Touch strip mode", selection: mappingValue(\.mode)) { Text("Control change").tag("cc"); Text("Pitch bend").tag("pitch_bend") }.pickerStyle(.segmented).labelsHidden()
                        HStack { Text("MIDI CC").foregroundStyle(pitchBend ? Studio.muted : Studio.text); Spacer(); MIDIIntegerField(value: mappingValue(\.cc), range: 0...127, label: "Touch strip MIDI CC").disabled(pitchBend).opacity(pitchBend ? 0.4 : 1) }
                        Text(pitchBend ? "CC is unused in pitch-bend mode." : "Sends values from 0 to 127.").font(.system(size: 11)).foregroundStyle(Studio.muted).fixedSize(horizontal: false, vertical: true)
                    }.padding(24).frame(maxWidth: .infinity).background(Studio.surface, in: RoundedRectangle(cornerRadius: 12))
                    VStack(alignment: .leading, spacing: 15) {
                        overline("BEHAVIOR")
                        Text(pitchBend ? "Rests in the middle: slide left to bend down, right to bend up. Springs back to the middle when you let go. Your instrument sets the bend range." : "Assign with MIDI Learn in your DAW. The value holds when you lift your finger, and the strip keeps showing it.")
                            .font(.system(size: 12)).foregroundStyle(Studio.muted).lineSpacing(4).fixedSize(horizontal: false, vertical: true)
                    }.padding(24).frame(maxWidth: .infinity, alignment: .leading).background(Studio.accent.opacity(0.055), in: RoundedRectangle(cornerRadius: 12))
                }
            }.padding(28)
        }
    }

    /// The live assignment, which may differ from the one being edited.
    private var livePitchBend: Bool { model.activeStripAssignment.mode == "pitch_bend" }

    private var stripReadout: String {
        guard let value = model.stripDisplay else { return "–––" }
        return livePitchBend ? String(format: "%+d", value - 64) : String(format: "%03d", value)
    }

    /// Mirrors the hardware LEDs: CC fills from the left, pitch bend from the center.
    private func segmentLit(_ segment: Int) -> Bool {
        guard let value = model.stripDisplay else { return false }
        let position = Double(segment) / 31, level = Double(value) / 127
        if livePitchBend {
            let center = 64.0 / 127, half = 0.5 / 31
            return position >= min(center, level) - half && position <= max(center, level) + half
        }
        return position <= level
    }

    private func mappingValue<Value>(_ keyPath: WritableKeyPath<StripAssignment, Value>) -> Binding<Value> {
        Binding(get: { assignment[keyPath: keyPath] }, set: { value in
            var next = assignment
            next[keyPath: keyPath] = value
            model.settings.setStripAssignment(next, alternate: editingAlternate)
        })
    }
}

private struct AssignmentSwitchingCard: View {
    let control: String
    @Binding var switchButton: Int?
    @Binding var editingAlternate: Bool
    let activeAlternate: Bool
    let connected: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 13) {
            HStack {
                overline("BUTTON SWITCHING")
                Spacer()
                Text("\(connected ? "Active" : "Assignment"): \(activeAlternate ? "B" : "A")")
                    .font(.system(size: 11, weight: .medium)).foregroundStyle(Studio.accent)
            }
            HStack(spacing: 22) {
                Picker("Switch button", selection: $switchButton) {
                    Text("Off").tag(nil as Int?)
                    ForEach(0..<40, id: \.self) { index in
                        Text(MikroModel.buttonNames[index]).tag(Optional(index))
                    }
                }.frame(maxWidth: .infinity).accessibilityLabel("\(control) assignment switch button")
                Picker("Edit assignment", selection: $editingAlternate) {
                    Text("Edit A").tag(false)
                    Text("Edit B").tag(true)
                }.pickerStyle(.segmented).labelsHidden().frame(width: 180)
                    .accessibilityLabel("\(control) assignment to edit")
            }
            Text(switchButton.map { "Press \(MikroModel.buttonNames[$0]) to toggle A/B. This button switches assignments instead of sending its CC. Choose the same button for both controls to switch them together." }
                 ?? "Choose a hardware button to switch between two assignments while playing. Configure A and B below; selecting an editor does not switch the live assignment.")
                .font(.system(size: 11)).foregroundStyle(Studio.muted)
                .fixedSize(horizontal: false, vertical: true)
        }.padding(20).background(Studio.surface, in: RoundedRectangle(cornerRadius: 12))
    }
}

struct MIDIIntegerField: View {
    @Binding var value: Int
    let range: ClosedRange<Int>
    let label: String
    var body: some View {
        HStack(spacing: 6) {
            TextField(label, value: Binding(get: { value }, set: { value = min(range.upperBound, max(range.lowerBound, $0)) }), format: .number.grouping(.never))
                .textFieldStyle(.plain).font(.system(size: 13, weight: .medium, design: .monospaced)).multilineTextAlignment(.trailing).frame(width: 33)
                .accessibilityLabel(label)
            Stepper(label, value: $value, in: range).labelsHidden().controlSize(.mini).fixedSize()
        }.padding(.vertical, 5).padding(.leading, 8).padding(.trailing, 3).background(Studio.background.opacity(0.5), in: RoundedRectangle(cornerRadius: 5))
    }
}

private func overline(_ title: String) -> some View {
    Text(title).font(.system(size: 9, weight: .semibold)).tracking(1.4).foregroundStyle(Studio.muted)
}

private func liveBadge(_ text: String, active: Bool) -> some View {
    HStack(spacing: 5) { Circle().fill(active ? Studio.accent : Studio.muted).frame(width: 4, height: 4); Text(text).font(.system(size: 9, weight: .medium)).foregroundStyle(active ? Studio.accent : Studio.muted) }
        .padding(.horizontal, 8).padding(.vertical, 5).background(Studio.accent.opacity(0.07), in: Capsule())
}
