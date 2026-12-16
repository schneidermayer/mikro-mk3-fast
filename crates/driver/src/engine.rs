use crate::input::InputReport;
use crate::settings::{EncoderAssignment, Settings, StripAssignment};
use maschine_library::controls::{Buttons, PadEventType};
use maschine_library::lights::{Brightness, Lights, PadColors};
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum Event {
    Status {
        state: String,
        message: String,
        device: String,
        port: String,
    },
    Error {
        message: String,
    },
    Pad {
        pad: usize,
        pressed: bool,
        velocity: u8,
        note: u8,
        channel: u8,
        mode: &'static str,
        cc: Option<u8>,
        /// On/off state of a toggle CC pad, if it is one.
        toggled: Option<bool>,
    },
    Button {
        button: usize,
        pressed: bool,
        cc: u8,
        value: u8,
        /// On/off state of a toggle button, if it is one.
        toggled: Option<bool>,
    },
    Encoder {
        value: u8,
        delta: i16,
        cc: u8,
    },
    Strip {
        value: u8,
        touched: bool,
        cc: u8,
        mode: String,
    },
    Configured {
        settings: Settings,
    },
    Assignment {
        encoder_alternate: bool,
        touch_strip_alternate: bool,
        encoder_value: u8,
        strip_value: u8,
        strip_touched: bool,
    },
    Snapshot {
        encoder_alternate: bool,
        touch_strip_alternate: bool,
        held_pads: [bool; 16],
        held_buttons: Vec<bool>,
        toggled_pads: [bool; 16],
        toggled_buttons: Vec<bool>,
        encoder_value: u8,
        strip_value: u8,
        strip_touched: bool,
    },
}

#[derive(Default)]
pub(crate) struct Effects {
    pub midi: Vec<[u8; 3]>,
    pub events: Vec<Event>,
    pub lights_changed: bool,
}

/// MIDI state is independent of HID and I/O, so reconnect, remap and panic
/// share the same release logic.
pub(crate) struct Engine {
    pub settings: Settings,
    held_pads: [bool; 16],
    held_buttons: [bool; 41],
    // Physical edges survive Panic/configure, which clear MIDI feedback.
    physical_buttons: [bool; 41],
    button_midi_active: [bool; 41],
    // Toggles survive configure (unless their mapping changes) but not Panic.
    pad_toggled: [bool; 16],
    button_toggled: [bool; 41],
    encoder_assignments: [EncoderAssignment; 2],
    strip_assignments: [StripAssignment; 2],
    encoder_alternate: bool,
    touch_strip_alternate: bool,
    encoder_previous: Option<u8>,
    encoder_absolute: [u8; 2],
    encoder_values: [u8; 2],
    encoder_value: u8,
    strip_raw: u8,
    strip_value: u8,
    pitch_bend_active: bool,
    sustain_active: bool,
    observing: bool,
}

impl Engine {
    pub(crate) fn new(settings: Settings) -> Self {
        let encoder_assignments = settings.encoder_assignments();
        let strip_assignments = settings.strip_assignments();
        let encoder_absolute = [
            encoder_assignments[0].initial,
            encoder_assignments[1].initial,
        ];
        Self {
            settings,
            held_pads: [false; 16],
            held_buttons: [false; 41],
            physical_buttons: [false; 41],
            button_midi_active: [false; 41],
            pad_toggled: [false; 16],
            button_toggled: [false; 41],
            encoder_assignments,
            strip_assignments,
            encoder_alternate: false,
            touch_strip_alternate: false,
            encoder_previous: None,
            encoder_absolute,
            encoder_values: encoder_absolute,
            encoder_value: encoder_absolute[0],
            strip_raw: 0,
            strip_value: 0,
            pitch_bend_active: false,
            sustain_active: false,
            observing: true,
        }
    }

    pub(crate) fn set_observing(&mut self, observing: bool) {
        self.observing = observing;
    }

    /// Recover current control state when the editor resumes observing. Pad
    /// indices follow the grid/settings order, unlike physical-number events.
    pub(crate) fn snapshot(&self) -> Event {
        Event::Snapshot {
            encoder_alternate: self.encoder_alternate,
            touch_strip_alternate: self.touch_strip_alternate,
            held_pads: self.held_pads,
            held_buttons: self.held_buttons.to_vec(),
            toggled_pads: self.pad_toggled,
            toggled_buttons: self.button_toggled.to_vec(),
            encoder_value: self.encoder_value,
            strip_value: self.strip_value,
            strip_touched: self.strip_raw != 0,
        }
    }

    pub(crate) fn process(&mut self, report: InputReport) -> Effects {
        let mut effects = Effects::default();
        let channel = self.settings.midi_channel - 1;
        match report {
            InputReport::Pads(pads) => {
                for pad in pads {
                    let velocity = ((pad.value >> 5).min(127) as u8).max(u8::from(pad.value > 0));
                    let note = self.settings.notemaps[pad.index];
                    let is_cc = self.settings.pad_is_cc(pad.index);
                    let held = &mut self.held_pads[pad.index];
                    let pressed = match pad.event {
                        PadEventType::NoteOn | PadEventType::PressOn if velocity > 0 => Some(true),
                        PadEventType::NoteOff | PadEventType::PressOff => Some(false),
                        _ => None,
                    };
                    if let Some(pressed) = pressed {
                        if *held == pressed {
                            continue;
                        }
                        *held = pressed;
                        effects.lights_changed = true;
                        if self.settings.pad_is_toggle(pad.index) {
                            // A press switches the toggle; a release sends nothing.
                            if pressed {
                                let on = !self.pad_toggled[pad.index];
                                self.pad_toggled[pad.index] = on;
                                effects.midi.push(self.pad_message(pad.index, on, 0));
                            }
                        } else {
                            effects
                                .midi
                                .push(self.pad_message(pad.index, pressed, velocity));
                        }
                        if self.observing {
                            effects
                                .events
                                .push(self.pad_event(pad.index, pressed, velocity));
                        }
                    } else if matches!(pad.event, PadEventType::Aftertouch)
                        && *held
                        && !is_cc
                        && self.settings.poly_aftertouch
                    {
                        effects.midi.push([0xa0 | channel, note, velocity]);
                    }
                }
            }
            InputReport::Buttons {
                pressed,
                encoder,
                slider,
            } => {
                let mut assignment_changed = false;
                for (button, pressed) in pressed.into_iter().enumerate() {
                    let rising = pressed && !self.physical_buttons[button];
                    self.physical_buttons[button] = pressed;
                    if rising && self.settings.encoder_switch_button == Some(button as u8) {
                        self.clear_encoder_output(&mut effects);
                        self.encoder_alternate = !self.encoder_alternate;
                        self.encoder_value =
                            self.encoder_values[usize::from(self.encoder_alternate)];
                        assignment_changed = true;
                    }
                    if rising && self.settings.touch_strip_switch_button == Some(button as u8) {
                        self.clear_strip_output(&mut effects);
                        self.touch_strip_alternate = !self.touch_strip_alternate;
                        // A stationary touch must also reach the new assignment.
                        self.strip_raw = 0;
                        assignment_changed = true;
                    }
                    if self.held_buttons[button] == pressed {
                        continue;
                    }
                    self.held_buttons[button] = pressed;
                    let cc = self.settings.button_ccs[button];
                    let mut value = if pressed { 127 } else { 0 };
                    let toggle = self.settings.button_is_toggle(button);
                    if toggle {
                        if pressed {
                            let on = !self.button_toggled[button];
                            self.button_toggled[button] = on;
                            value = if on { 127 } else { 0 };
                            effects.midi.push([0xb0 | channel, cc, value]);
                        } else {
                            value = if self.button_toggled[button] { 127 } else { 0 };
                        }
                    } else if (!self.settings.is_switch_button(button) && pressed)
                        || (!pressed && self.button_midi_active[button])
                    {
                        effects.midi.push([0xb0 | channel, cc, value]);
                        self.button_midi_active[button] = pressed;
                    }
                    if self.observing {
                        effects.events.push(Event::Button {
                            button,
                            pressed,
                            cc,
                            value,
                            toggled: toggle.then_some(self.button_toggled[button]),
                        });
                    }
                    effects.lights_changed = true;
                }
                if assignment_changed && self.observing {
                    effects.events.push(self.assignment_event(slider != 0));
                }
                let bank = usize::from(self.encoder_alternate);
                let mapping = &self.encoder_assignments[bank];
                let encoder = encoder & 0x0f;
                if let Some(previous) = self.encoder_previous {
                    let direction = if mapping.invert { -1 } else { 1 };
                    let delta = i16::from(encoder_delta(previous, encoder))
                        * direction
                        * i16::from(mapping.step);
                    if delta != 0 {
                        let cc = mapping.cc;
                        let value = if mapping.mode == "relative" {
                            let value = match (mapping.relative_format.as_str(), delta > 0) {
                                ("twos_complement", true) | ("sign_magnitude", true) => 1,
                                ("twos_complement", false) => 127,
                                ("sign_magnitude", false) | ("offset", true) => 65,
                                _ => 63,
                            };
                            for _ in 0..delta.unsigned_abs() {
                                effects.midi.push([0xb0 | channel, cc, value]);
                            }
                            value
                        } else {
                            self.encoder_absolute[bank] = (i16::from(self.encoder_absolute[bank])
                                + delta)
                                .clamp(i16::from(mapping.min), i16::from(mapping.max))
                                as u8;
                            effects
                                .midi
                                .push([0xb0 | channel, cc, self.encoder_absolute[bank]]);
                            self.encoder_absolute[bank]
                        };
                        self.encoder_value = value;
                        self.encoder_values[bank] = value;
                        if self.observing {
                            effects.events.push(Event::Encoder { value, delta, cc });
                        }
                    }
                }
                self.encoder_previous = Some(encoder);
                let mapping = &self.strip_assignments[usize::from(self.touch_strip_alternate)];
                let slider = slider.min(200);
                if slider != self.strip_raw {
                    let touched = slider != 0;
                    if touched {
                        self.strip_value = strip_value(slider);
                        if mapping.mode == "pitch_bend" {
                            let bend = (u32::from(slider - 1) * 16383 / 199) as u16;
                            self.pitch_bend_active = bend != 8192;
                            effects.midi.push([
                                0xe0 | channel,
                                (bend & 0x7f) as u8,
                                (bend >> 7) as u8,
                            ]);
                        } else if self.strip_raw == 0
                            || strip_value(self.strip_raw) != self.strip_value
                        {
                            effects
                                .midi
                                .push([0xb0 | channel, mapping.cc, self.strip_value]);
                        }
                    }
                    if self.observing {
                        effects.events.push(Event::Strip {
                            value: self.strip_value,
                            touched,
                            cc: mapping.cc,
                            mode: mapping.mode.clone(),
                        });
                    }
                    self.strip_raw = slider;
                    effects.lights_changed = true;
                }
            }
        }
        for message in &effects.midi {
            // Only the shared channel's sustain needs cleanup: pad CCs release themselves.
            if message[0] == 0xb0 | channel && message[1] == 64 {
                self.sustain_active = message[2] >= 64;
            }
        }
        effects
    }

    /// Note pads send note on/off with velocity; CC pads send 127/0 on their own channel.
    fn pad_message(&self, index: usize, pressed: bool, velocity: u8) -> [u8; 3] {
        if self.settings.pad_is_cc(index) {
            [
                0xb0 | (self.settings.pad_cc_channels[index] - 1),
                self.settings.pad_ccs[index],
                if pressed { 127 } else { 0 },
            ]
        } else {
            [
                (if pressed { 0x90 } else { 0x80 }) | (self.settings.midi_channel - 1),
                self.settings.notemaps[index],
                velocity,
            ]
        }
    }

    fn pad_event(&self, index: usize, pressed: bool, velocity: u8) -> Event {
        let is_cc = self.settings.pad_is_cc(index);
        Event::Pad {
            pad: physical_pad(index),
            pressed,
            velocity,
            note: self.settings.notemaps[index],
            channel: if is_cc {
                self.settings.pad_cc_channels[index]
            } else {
                self.settings.midi_channel
            },
            mode: if is_cc { "cc" } else { "note" },
            cc: is_cc.then(|| self.settings.pad_ccs[index]),
            toggled: self
                .settings
                .pad_is_toggle(index)
                .then_some(self.pad_toggled[index]),
        }
    }

    fn assignment_event(&self, strip_touched: bool) -> Event {
        Event::Assignment {
            encoder_alternate: self.encoder_alternate,
            touch_strip_alternate: self.touch_strip_alternate,
            encoder_value: self.encoder_value,
            strip_value: self.strip_value,
            strip_touched,
        }
    }

    fn clear_encoder_output(&mut self, effects: &mut Effects) {
        if self.encoder_assignments[usize::from(self.encoder_alternate)].cc == 64
            && self.sustain_active
        {
            effects
                .midi
                .push([0xb0 | (self.settings.midi_channel - 1), 64, 0]);
            self.sustain_active = false;
        }
    }

    fn clear_strip_output(&mut self, effects: &mut Effects) {
        let mapping = &self.strip_assignments[usize::from(self.touch_strip_alternate)];
        if mapping.mode == "pitch_bend" && self.pitch_bend_active {
            effects
                .midi
                .push([0xe0 | (self.settings.midi_channel - 1), 0, 64]);
            self.pitch_bend_active = false;
        }
        if mapping.mode == "cc" && mapping.cc == 64 && self.sustain_active {
            effects
                .midi
                .push([0xb0 | (self.settings.midi_channel - 1), 64, 0]);
            self.sustain_active = false;
        }
    }

    pub(crate) fn configure(&mut self, settings: Settings) -> Effects {
        let mapping_changed = self.settings.notemaps != settings.notemaps
            || self.settings.pad_modes != settings.pad_modes
            || self.settings.pad_ccs != settings.pad_ccs
            || self.settings.pad_cc_channels != settings.pad_cc_channels
            || self.settings.midi_channel != settings.midi_channel
            || self.settings.button_ccs != settings.button_ccs;
        let mut effects = if mapping_changed {
            self.release_all()
        } else {
            Effects::default()
        };
        self.release_changed_toggles(&settings, &mut effects);
        let encoder_assignments = settings.encoder_assignments();
        let strip_assignments = settings.strip_assignments();
        let encoder_selector_changed =
            self.settings.encoder_switch_button != settings.encoder_switch_button;
        let strip_selector_changed =
            self.settings.touch_strip_switch_button != settings.touch_strip_switch_button;
        let linked_selector_changed = (encoder_selector_changed || strip_selector_changed)
            && settings.encoder_switch_button.is_some()
            && settings.encoder_switch_button == settings.touch_strip_switch_button;
        let reset_encoder = encoder_selector_changed || linked_selector_changed;
        let reset_strip = strip_selector_changed || linked_selector_changed;
        let encoder_bank = usize::from(self.encoder_alternate);
        let strip_bank = usize::from(self.touch_strip_alternate);
        let encoder_changed = self.encoder_assignments[encoder_bank]
            .value_mapping_changed(&encoder_assignments[encoder_bank]);
        let strip_changed = self.strip_assignments[strip_bank] != strip_assignments[strip_bank];
        if encoder_changed || reset_encoder {
            self.clear_encoder_output(&mut effects);
        }
        if strip_changed || reset_strip {
            self.clear_strip_output(&mut effects);
            self.strip_raw = 0;
        }
        for (bank, assignment) in encoder_assignments.iter().enumerate() {
            if self.encoder_assignments[bank].value_mapping_changed(assignment) {
                self.encoder_absolute[bank] = assignment.initial;
                self.encoder_values[bank] = assignment.initial;
                if bank == encoder_bank {
                    self.encoder_previous = None;
                }
            }
        }
        if reset_encoder {
            self.encoder_alternate = false;
        }
        if reset_strip {
            self.touch_strip_alternate = false;
        }
        self.encoder_value = self.encoder_values[usize::from(self.encoder_alternate)];
        // Reserving a pressed MIDI button must release its old CC, without
        // releasing unrelated notes or treating the held button as a new press.
        for button in 0..41 {
            if settings.is_switch_button(button) && self.button_midi_active[button] {
                let cc = self.settings.button_ccs[button];
                effects
                    .midi
                    .push([0xb0 | (self.settings.midi_channel - 1), cc, 0]);
                if cc == 64 {
                    self.sustain_active = false;
                }
                self.button_midi_active[button] = false;
            }
        }
        self.encoder_assignments = encoder_assignments;
        self.strip_assignments = strip_assignments;
        self.settings = settings;
        effects.events.push(Event::Configured {
            settings: self.settings.clone(),
        });
        if self.observing
            && (encoder_changed
                || strip_changed
                || encoder_selector_changed
                || strip_selector_changed)
        {
            effects
                .events
                .push(self.assignment_event(self.strip_raw != 0));
        }
        effects.lights_changed = true;
        effects
    }

    /// Switch off toggles whose output or toggle option changes, using the old
    /// mapping, so no CC is left on where the DAW can no longer reach it.
    fn release_changed_toggles(&mut self, next: &Settings, effects: &mut Effects) {
        let old = &self.settings;
        for index in 0..16 {
            if self.pad_toggled[index]
                && (!next.pad_is_toggle(index)
                    || old.pad_ccs[index] != next.pad_ccs[index]
                    || old.pad_cc_channels[index] != next.pad_cc_channels[index])
            {
                effects.midi.push(self.pad_message(index, false, 0));
                self.pad_toggled[index] = false;
            }
        }
        for button in 0..41 {
            if self.button_toggled[button]
                && (!next.button_is_toggle(button)
                    || old.button_ccs[button] != next.button_ccs[button]
                    || old.midi_channel != next.midi_channel)
            {
                effects
                    .midi
                    .push([0xb0 | (old.midi_channel - 1), old.button_ccs[button], 0]);
                self.button_toggled[button] = false;
            }
        }
    }

    fn toggle_holds_sustain(&self) -> bool {
        let settings = &self.settings;
        (0..41).any(|button| self.button_toggled[button] && settings.button_ccs[button] == 64)
            || (0..16).any(|pad| {
                self.pad_toggled[pad]
                    && settings.pad_ccs[pad] == 64
                    && settings.pad_cc_channels[pad] == settings.midi_channel
            })
    }

    pub(crate) fn release_all(&mut self) -> Effects {
        let mut effects = Effects {
            lights_changed: true,
            ..Effects::default()
        };
        let channel = self.settings.midi_channel - 1;
        for index in 0..16 {
            if self.held_pads[index] {
                // A toggle keeps its state when its pad is let go.
                if !self.settings.pad_is_toggle(index) {
                    effects.midi.push(self.pad_message(index, false, 0));
                }
                if self.observing {
                    effects.events.push(self.pad_event(index, false, 0));
                }
                self.held_pads[index] = false;
            }
        }
        for (button, held) in self.held_buttons.iter_mut().enumerate() {
            if *held {
                let cc = self.settings.button_ccs[button];
                if self.button_midi_active[button] {
                    effects.midi.push([0xb0 | channel, cc, 0]);
                    self.button_midi_active[button] = false;
                }
                if self.observing {
                    let toggled = self.button_toggled[button];
                    effects.events.push(Event::Button {
                        button,
                        pressed: false,
                        cc,
                        value: if toggled { 127 } else { 0 },
                        toggled: self.settings.button_is_toggle(button).then_some(toggled),
                    });
                }
                *held = false;
            }
        }
        // A sustain toggle that is on stays on until it is pressed again or Panic.
        if self.sustain_active && !self.toggle_holds_sustain() {
            effects.midi.push([0xb0 | channel, 64, 0]);
            self.sustain_active = false;
        }
        effects.midi.push([0xb0 | channel, 123, 0]);
        if self.pitch_bend_active {
            effects.midi.push([0xe0 | channel, 0, 64]);
            self.pitch_bend_active = false;
        }
        if self.observing && self.strip_raw != 0 {
            effects.events.push(Event::Strip {
                value: self.strip_value,
                touched: false,
                cc: self.strip_assignments[usize::from(self.touch_strip_alternate)].cc,
                mode: self.strip_assignments[usize::from(self.touch_strip_alternate)]
                    .mode
                    .clone(),
            });
        }
        self.strip_raw = 0;
        self.encoder_previous = None;
        effects
    }

    pub(crate) fn panic(&mut self) -> Effects {
        let mut effects = self.release_all();
        let channel = self.settings.midi_channel - 1;
        // Panic, disconnect and stop switch every toggle off.
        for index in 0..16 {
            if std::mem::take(&mut self.pad_toggled[index]) {
                effects.midi.push(self.pad_message(index, false, 0));
            }
        }
        for button in 0..41 {
            if std::mem::take(&mut self.button_toggled[button]) {
                effects
                    .midi
                    .push([0xb0 | channel, self.settings.button_ccs[button], 0]);
            }
        }
        // CC123 alone can leave sound sustained by CC64 or a receiver's envelope.
        effects.midi.push([0xb0 | channel, 64, 0]);
        effects.midi.push([0xb0 | channel, 120, 0]);
        effects
    }

    pub(crate) fn paint(&self, lights: &mut Lights) {
        lights.reset();
        for index in 0..16 {
            let color: PadColors = num::FromPrimitive::from_u8(self.settings.pad_colors[index])
                .unwrap_or(PadColors::Off);
            let lit = if self.settings.pad_is_toggle(index) {
                self.pad_toggled[index]
            } else {
                self.held_pads[index]
            };
            let brightness = if lit {
                self.settings.pad_active_brightness
            } else {
                self.settings.pad_idle_brightness
            };
            lights.set_pad(
                index,
                color,
                if color == PadColors::Off {
                    Brightness::Off
                } else {
                    brightness_level(brightness)
                },
            );
        }
        for (index, pressed) in self.held_buttons.iter().enumerate() {
            if let Some(button) = num::FromPrimitive::from_usize(index) {
                let button: Buttons = button;
                if lights.button_has_light(button) {
                    // A toggle always shows its state: bright when on, low when off.
                    if self.settings.button_is_toggle(index) {
                        lights.set_button(
                            button,
                            if self.button_toggled[index] {
                                Brightness::Bright
                            } else {
                                Brightness::Dim
                            },
                        );
                        continue;
                    }
                    let illuminated = if self.settings.is_switch_button(index) {
                        (self.settings.encoder_switch_button == Some(index as u8)
                            && self.encoder_alternate)
                            || (self.settings.touch_strip_switch_button == Some(index as u8)
                                && self.touch_strip_alternate)
                    } else {
                        *pressed
                    };
                    lights.set_button(
                        button,
                        if illuminated {
                            Brightness::Normal
                        } else {
                            Brightness::Off
                        },
                    );
                }
            }
        }
        if self.strip_raw != 0 {
            let selected = usize::from(self.strip_value) * 24 / 127;
            for index in 0..=selected {
                lights.set_slider(
                    index,
                    if index == selected {
                        Brightness::Bright
                    } else {
                        Brightness::Dim
                    },
                );
            }
        }
    }
}

fn physical_pad(index: usize) -> usize {
    (3 - index / 4) * 4 + index % 4 + 1
}
fn encoder_delta(previous: u8, current: u8) -> i8 {
    (current as i8 - previous as i8 + 8).rem_euclid(16) - 8
}
fn strip_value(raw: u8) -> u8 {
    (u16::from(raw.saturating_sub(1).min(199)) * 127 / 199) as u8
}
fn brightness_level(level: u8) -> Brightness {
    match level {
        0 => Brightness::Off,
        1 => Brightness::Dim,
        2 => Brightness::Normal,
        _ => Brightness::Bright,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::PadInput;

    fn controls(pressed: &[usize], encoder: u8, slider: u8) -> InputReport {
        let mut buttons = [false; 41];
        for index in pressed {
            buttons[*index] = true;
        }
        InputReport::Buttons {
            pressed: buttons,
            encoder,
            slider,
        }
    }
    fn pad(index: usize, event: PadEventType, value: u16) -> InputReport {
        InputReport::Pads(vec![PadInput {
            index,
            event,
            value,
        }])
    }

    fn assert_matching_lights(observed: &Engine, hidden: &Engine) {
        let mut observed_lights = Lights::new();
        let mut hidden_lights = Lights::new();
        observed.paint(&mut observed_lights);
        hidden.paint(&mut hidden_lights);
        assert_eq!(observed_lights.report(), hidden_lights.report());
    }

    #[test]
    fn switch_edges_toggle_once_consume_cc_and_latch_led() {
        let settings = Settings {
            encoder_switch_button: Some(3),
            ..Settings::default()
        };
        let mut engine = Engine::new(settings.clone());
        engine.process(controls(&[], 0, 0));
        let press = engine.process(controls(&[3], 0, 0));
        assert!(press.midi.is_empty());
        assert!(matches!(
            press.events[0],
            Event::Button {
                button: 3,
                pressed: true,
                ..
            }
        ));
        assert!(matches!(
            press.events[1],
            Event::Assignment {
                encoder_alternate: true,
                ..
            }
        ));
        assert!(engine.process(controls(&[3], 0, 0)).events.is_empty());
        assert!(engine.process(controls(&[], 0, 0)).midi.is_empty());
        let mut lights = Lights::new();
        engine.paint(&mut lights);
        assert_eq!(lights.get_button(Buttons::Volume), Brightness::Normal);
        assert_eq!(
            engine.process(controls(&[], 1, 0)).midi,
            vec![[0xb0, 74, 65]]
        );
        assert!(engine.process(controls(&[3], 1, 0)).midi.is_empty());
        engine.paint(&mut lights);
        assert_eq!(lights.get_button(Buttons::Volume), Brightness::Off);
        assert_eq!(
            engine.process(controls(&[], 2, 0)).midi,
            vec![[0xb0, 1, 65]]
        );
        assert_eq!(engine.settings, settings); // Runtime selection is not a preset edit.
    }

    #[test]
    fn same_button_switches_both_before_simultaneous_motion() {
        let mut engine = Engine::new(Settings {
            encoder_switch_button: Some(39),
            touch_strip_switch_button: Some(39),
            ..Settings::default()
        });
        engine.process(controls(&[], 0, 100));
        let effects = engine.process(controls(&[39], 1, 100));
        assert_eq!(
            effects.midi,
            vec![[0xb0, 74, 65], [0xb0, 1, strip_value(100)]]
        );
        assert!(matches!(
            effects.events[1],
            Event::Assignment {
                encoder_alternate: true,
                touch_strip_alternate: true,
                strip_touched: true,
                ..
            }
        ));
        assert!(matches!(effects.events[2], Event::Encoder { cc: 74, .. }));
        assert!(matches!(effects.events[3], Event::Strip { cc: 1, .. }));
        let release = engine.process(controls(&[], 1, 100));
        assert!(release.midi.is_empty());
    }

    #[test]
    fn independent_switches_and_absolute_values_are_preserved() {
        let mut engine = Engine::new(Settings {
            encoder_mode: "absolute".into(),
            encoder_initial: 20,
            encoder_switch_button: Some(3),
            encoder_alternate: EncoderAssignment {
                mode: "absolute".into(),
                initial: 90,
                step: 2,
                invert: true,
                min: 80,
                max: 100,
                ..EncoderAssignment::default()
            },
            touch_strip_switch_button: Some(11),
            ..Settings::default()
        });
        engine.process(controls(&[], 0, 0));
        assert_eq!(
            engine.process(controls(&[], 1, 0)).midi,
            vec![[0xb0, 1, 21]]
        );
        engine.process(controls(&[3], 1, 0));
        assert!(!engine.touch_strip_alternate);
        assert_eq!(engine.encoder_value, 90);
        assert_eq!(
            engine.process(controls(&[], 2, 0)).midi,
            vec![[0xb0, 74, 88]]
        );
        engine.process(controls(&[3], 2, 0));
        assert_eq!(engine.encoder_value, 21);
        assert_eq!(
            engine.process(controls(&[], 3, 0)).midi,
            vec![[0xb0, 1, 22]]
        );
        engine.process(controls(&[11], 3, 0));
        assert!(!engine.encoder_alternate);
        assert!(engine.touch_strip_alternate);
        engine.process(controls(&[3], 3, 0));
        assert_eq!(engine.encoder_value, 88);
        assert_eq!(
            engine.process(controls(&[], 10, 0)).midi,
            vec![[0xb0, 74, 80]]
        );
    }

    #[test]
    fn alternate_relative_assignment_uses_its_format_step_and_direction() {
        let mut engine = Engine::new(Settings {
            encoder_switch_button: Some(3),
            encoder_alternate: EncoderAssignment {
                cc: 71,
                relative_format: "twos_complement".into(),
                step: 3,
                invert: true,
                ..EncoderAssignment::default()
            },
            ..Settings::default()
        });
        engine.process(controls(&[], 15, 0));
        assert_eq!(
            engine.process(controls(&[3], 0, 0)).midi,
            vec![[0xb0, 71, 127]; 3]
        );
    }

    #[test]
    fn switching_clears_outgoing_pitch_and_sustain_without_releasing_notes() {
        for (mode, cc, cleanup) in [("pitch_bend", 9, [0xe2, 0, 64]), ("cc", 64, [0xb2, 64, 0])] {
            let mut engine = Engine::new(Settings {
                midi_channel: 3,
                touch_strip_mode: mode.into(),
                touch_strip_cc: cc,
                touch_strip_switch_button: Some(11),
                ..Settings::default()
            });
            engine.process(pad(12, PadEventType::NoteOn, 2048));
            engine.process(controls(&[], 0, 200));
            let effects = engine.process(controls(&[11], 0, 200));
            assert_eq!(effects.midi, vec![cleanup, [0xb2, 1, 127]]);
            assert!(engine.held_pads[12]);
            engine.process(controls(&[], 0, 0));
            engine.process(controls(&[11], 0, 0));
            engine.process(controls(&[], 0, 200));
            engine.process(controls(&[], 0, 0));
            assert_eq!(engine.process(controls(&[11], 0, 0)).midi, vec![cleanup]);
        }
        let mut engine = Engine::new(Settings {
            encoder_cc: 64,
            encoder_switch_button: Some(3),
            ..Settings::default()
        });
        engine.process(controls(&[], 0, 0));
        engine.process(controls(&[], 1, 0));
        assert_eq!(
            engine.process(controls(&[3], 1, 0)).midi,
            vec![[0xb0, 64, 0]]
        );
    }

    #[test]
    fn hidden_switching_has_identical_midi_lights_and_recoverable_selection() {
        let settings = Settings {
            encoder_switch_button: Some(3),
            touch_strip_switch_button: Some(11),
            ..Settings::default()
        };
        let mut observed = Engine::new(settings.clone());
        let mut hidden = Engine::new(settings);
        hidden.set_observing(false);
        for (pressed, encoder, slider) in [
            (vec![], 0, 0),
            (vec![3, 11], 1, 120),
            (vec![3, 11], 2, 130),
            (vec![], 2, 0),
        ] {
            let normal = observed.process(controls(&pressed, encoder, slider));
            let quiet = hidden.process(controls(&pressed, encoder, slider));
            assert_eq!(normal.midi, quiet.midi);
            assert_eq!(quiet.events.capacity(), 0);
            assert_matching_lights(&observed, &hidden);
        }
        let snapshot = serde_json::to_value(hidden.snapshot()).unwrap();
        assert_eq!(snapshot["encoder_alternate"], true);
        assert_eq!(snapshot["touch_strip_alternate"], true);
        assert_eq!(snapshot["encoder_value"], 65);
        assert_eq!(snapshot["strip_value"], strip_value(130));
        assert_eq!(snapshot["strip_touched"], false);
    }

    #[test]
    fn configure_and_panic_do_not_retrigger_held_switches() {
        let mut engine = Engine::new(Settings {
            encoder_switch_button: Some(3),
            touch_strip_switch_button: Some(11),
            ..Settings::default()
        });
        engine.process(controls(&[3, 11], 0, 0));
        let mut settings = engine.settings.clone();
        settings.notemaps[0] = 60; // Triggers release_all as a normal note remap.
        engine.configure(settings);
        assert!(engine.encoder_alternate && engine.touch_strip_alternate);
        let effects = engine.process(controls(&[3, 11], 0, 0));
        assert!(effects.midi.is_empty());
        assert!(engine.encoder_alternate && engine.touch_strip_alternate);
        let effects = engine.panic();
        assert!(
            !effects
                .midi
                .iter()
                .any(|message| message[1] == 23 || message[1] == 31)
        );
        engine.process(controls(&[3, 11], 0, 0));
        assert!(engine.encoder_alternate && engine.touch_strip_alternate);
        engine.process(controls(&[], 0, 0));
        engine.process(controls(&[3, 11], 0, 0));
        assert!(!engine.encoder_alternate && !engine.touch_strip_alternate);
    }

    #[test]
    fn configure_retains_banks_and_only_resets_changed_selector() {
        let mut engine = Engine::new(Settings {
            encoder_switch_button: Some(3),
            touch_strip_switch_button: Some(11),
            encoder_alternate: EncoderAssignment {
                mode: "absolute".into(),
                ..EncoderAssignment::default()
            },
            ..Settings::default()
        });
        engine.process(controls(&[], 0, 0));
        engine.process(controls(&[3, 11], 1, 0));
        assert_eq!(engine.encoder_value, 65);
        let mut settings = engine.settings.clone();
        settings.pad_colors[0] = 1;
        assert!(engine.configure(settings).midi.is_empty());
        assert!(engine.encoder_alternate && engine.touch_strip_alternate);
        assert_eq!(engine.encoder_value, 65);
        let mut settings = engine.settings.clone();
        settings.encoder_alternate.initial = 30;
        engine.configure(settings);
        assert!(engine.encoder_alternate);
        assert_eq!(engine.encoder_value, 30);
        let mut settings = engine.settings.clone();
        settings.encoder_switch_button = None;
        let effects = engine.configure(settings);
        assert!(!engine.encoder_alternate && engine.touch_strip_alternate);
        assert_eq!(engine.encoder_value, 64);
        assert!(matches!(
            effects.events.last(),
            Some(Event::Assignment {
                encoder_alternate: false,
                touch_strip_alternate: true,
                ..
            })
        ));
        assert!(engine.process(controls(&[], 1, 0)).midi.is_empty()); // No unmatched CC release.
    }

    #[test]
    fn linking_selectors_resets_both_banks_and_clears_outgoing_outputs() {
        for link_encoder in [false, true] {
            let mut engine = Engine::new(Settings {
                encoder_switch_button: Some(3),
                touch_strip_switch_button: Some(11),
                encoder_alternate: EncoderAssignment {
                    cc: 64,
                    ..EncoderAssignment::default()
                },
                touch_strip_alternate: StripAssignment {
                    mode: "pitch_bend".into(),
                    ..StripAssignment::default()
                },
                ..Settings::default()
            });
            engine.process(pad(12, PadEventType::NoteOn, 2048));
            engine.process(controls(&[], 0, 0));
            engine.process(controls(&[3, 11], 1, 200));
            engine.process(controls(&[], 1, 0));
            let mut settings = engine.settings.clone();
            if link_encoder {
                settings.encoder_switch_button = Some(11);
            } else {
                settings.touch_strip_switch_button = Some(3);
            }
            let effects = engine.configure(settings);
            assert_eq!(effects.midi, vec![[0xb0, 64, 0], [0xe0, 0, 64]]);
            assert!(!engine.encoder_alternate && !engine.touch_strip_alternate);
            assert!(engine.held_pads[12]);
            engine.process(controls(&[if link_encoder { 11 } else { 3 }], 1, 0));
            assert!(engine.encoder_alternate && engine.touch_strip_alternate);
        }
    }

    #[test]
    fn reserving_an_already_pressed_button_releases_cc_without_switching_or_cutting_notes() {
        let mut engine = Engine::new(Settings::default());
        engine.process(pad(12, PadEventType::NoteOn, 2048));
        engine.process(controls(&[3], 0, 0));
        let mut settings = engine.settings.clone();
        settings.encoder_switch_button = Some(3);
        assert_eq!(engine.configure(settings).midi, vec![[0xb0, 23, 0]]);
        assert!(engine.held_pads[12]);
        engine.process(controls(&[3], 0, 0));
        assert!(!engine.encoder_alternate);
        assert!(engine.process(controls(&[], 0, 0)).midi.is_empty());
        engine.process(controls(&[3], 0, 0));
        assert!(engine.encoder_alternate);
    }

    #[test]
    fn hidden_observation_preserves_midi_and_lights_without_activity_allocations() {
        let reports: &[&[u8]] = &[
            &[0x02, 12, 0x18, 0],
            &[0x02, 12, 0x48, 0],
            &[0x01, 1, 0, 64, 0, 0, 1, 15, 0, 0, 100],
            &[0x01, 1, 0, 64, 0, 0, 1, 0, 0, 0, 200],
            &[0x01, 0, 0, 0, 0, 0, 0, 15, 0, 0, 0],
            &[0x02, 12, 0x30, 0],
            &[0x02, 0, 0x18, 0],
            &[0x01, 1, 0, 64, 0, 0, 1, 1, 0, 0, 200],
        ];
        for encoder_mode in ["relative", "absolute"] {
            for touch_strip_mode in ["cc", "pitch_bend"] {
                let settings = Settings {
                    encoder_mode: encoder_mode.into(),
                    touch_strip_mode: touch_strip_mode.into(),
                    poly_aftertouch: true,
                    ..Settings::default()
                };
                let mut observed = Engine::new(settings.clone());
                let mut hidden = Engine::new(settings);
                hidden.set_observing(false);
                for report in reports {
                    let normal = observed.process(crate::input::parse_report(report).unwrap());
                    let quiet = hidden.process(crate::input::parse_report(report).unwrap());
                    assert_eq!(normal.midi, quiet.midi);
                    assert_eq!(normal.lights_changed, quiet.lights_changed);
                    assert!(quiet.events.is_empty());
                    assert_eq!(quiet.events.capacity(), 0);
                    assert_matching_lights(&observed, &hidden);
                }
                let normal = observed.panic();
                let quiet = hidden.panic();
                assert_eq!(normal.midi, quiet.midi);
                assert_eq!(normal.lights_changed, quiet.lights_changed);
                assert!(!normal.events.is_empty());
                assert_eq!(quiet.events.capacity(), 0);
                assert_matching_lights(&observed, &hidden);
            }
        }
    }

    #[test]
    fn snapshot_recovers_hidden_input_release_and_panic_state() {
        let mut engine = Engine::new(Settings::default());
        engine.set_observing(false);
        engine.process(pad(12, PadEventType::NoteOn, 2048));
        engine.process(pad(3, PadEventType::NoteOn, 2048));
        engine.process(controls(&[22, 40], 15, 100));
        engine.process(controls(&[22, 40], 0, 200));
        let snapshot = serde_json::to_value(engine.snapshot()).unwrap();
        assert_eq!(snapshot["type"], "snapshot");
        let pads = snapshot["held_pads"].as_array().unwrap();
        assert_eq!(pads.len(), 16);
        assert_eq!(pads.iter().filter(|held| **held == true).count(), 2);
        assert_eq!(pads[12], true); // Grid index 12 is physical pad 1.
        assert_eq!(pads[3], true);
        let buttons = snapshot["held_buttons"].as_array().unwrap();
        assert_eq!(buttons.len(), 41);
        assert_eq!(buttons.iter().filter(|held| **held == true).count(), 2);
        assert_eq!(buttons[22], true);
        assert_eq!(buttons[40], true);
        assert_eq!(snapshot["encoder_value"], 65);
        assert_eq!(snapshot["strip_value"], 127);
        assert_eq!(snapshot["strip_touched"], true);

        engine.process(pad(12, PadEventType::NoteOff, 0));
        engine.process(controls(&[40], 0, 0));
        let snapshot = serde_json::to_value(engine.snapshot()).unwrap();
        assert_eq!(snapshot["held_pads"][12], false);
        assert_eq!(snapshot["held_pads"][3], true);
        assert_eq!(snapshot["held_buttons"][22], false);
        assert_eq!(snapshot["held_buttons"][40], true);
        assert_eq!(snapshot["strip_value"], 127); // Release holds the last value.
        assert_eq!(snapshot["strip_touched"], false);

        engine.panic();
        let snapshot = serde_json::to_value(engine.snapshot()).unwrap();
        assert!(
            snapshot["held_pads"]
                .as_array()
                .unwrap()
                .iter()
                .all(|held| *held == false)
        );
        assert!(
            snapshot["held_buttons"]
                .as_array()
                .unwrap()
                .iter()
                .all(|held| *held == false)
        );
        assert_eq!(snapshot["strip_touched"], false);
        engine.set_observing(true);
        assert!(matches!(
            engine.process(pad(12, PadEventType::NoteOn, 2048)).events[0],
            Event::Pad {
                pad: 1,
                pressed: true,
                ..
            }
        ));
    }

    #[test]
    fn hidden_configuration_still_reports_settings_and_resets_snapshot_state() {
        let mut engine = Engine::new(Settings {
            encoder_mode: "absolute".into(),
            ..Settings::default()
        });
        engine.set_observing(false);
        engine.process(pad(12, PadEventType::NoteOn, 2048));
        engine.process(controls(&[22], 0, 200));
        engine.process(controls(&[22], 3, 200));
        let snapshot = serde_json::to_value(engine.snapshot()).unwrap();
        assert_eq!(snapshot["encoder_value"], 67);
        let mut settings = engine.settings.clone();
        settings.encoder_initial = 40;
        settings.notemaps[12] = 60;
        let effects = engine.configure(settings);
        assert_eq!(effects.events.len(), 1);
        assert!(
            matches!(&effects.events[0], Event::Configured { settings } if settings.encoder_initial == 40)
        );
        assert!(effects.midi.contains(&[0x80, 36, 0]));
        let snapshot = serde_json::to_value(engine.snapshot()).unwrap();
        assert_eq!(snapshot["encoder_value"], 40);
        assert_eq!(snapshot["held_pads"][12], false);
        assert_eq!(snapshot["held_buttons"][22], false);
        assert_eq!(snapshot["strip_touched"], false);
    }

    #[test]
    fn buttons_emit_only_on_edges_including_encoder_touch() {
        let mut engine = Engine::new(Settings::default());
        assert_eq!(
            engine.process(controls(&[22, 40], 0, 0)).midi,
            vec![[0xb0, 42, 127], [0xb0, 60, 127]]
        );
        assert!(engine.process(controls(&[22, 40], 0, 0)).midi.is_empty());
        assert_eq!(
            engine.process(controls(&[], 0, 0)).midi,
            vec![[0xb0, 42, 0], [0xb0, 60, 0]]
        );
    }

    #[test]
    fn relative_encoder_has_baseline_and_wraps_both_directions() {
        let mut engine = Engine::new(Settings::default());
        assert!(engine.process(controls(&[], 15, 0)).midi.is_empty());
        assert_eq!(
            engine.process(controls(&[], 0, 0)).midi,
            vec![[0xb0, 1, 65]]
        );
        assert_eq!(
            engine.process(controls(&[], 15, 0)).midi,
            vec![[0xb0, 1, 63]]
        );
        assert_eq!(engine.process(controls(&[], 1, 0)).midi.len(), 2);
    }

    #[test]
    fn absolute_encoder_starts_at_64_and_clamps() {
        let mut engine = Engine::new(Settings {
            encoder_mode: "absolute".into(),
            ..Settings::default()
        });
        engine.process(controls(&[], 0, 0));
        assert_eq!(
            engine.process(controls(&[], 1, 0)).midi,
            vec![[0xb0, 1, 65]]
        );
        for index in 2..100 {
            engine.process(controls(&[], index % 16, 0));
        }
        assert_eq!(engine.encoder_absolute[0], 127);
        for index in (0..200).rev() {
            engine.process(controls(&[], index % 16, 0));
        }
        assert_eq!(engine.encoder_absolute[0], 0);
    }

    #[test]
    fn relative_encoder_formats_step_and_inversion_are_consistent() {
        for (format, positive, negative) in [
            ("offset", 65, 63),
            ("twos_complement", 1, 127),
            ("sign_magnitude", 1, 65),
        ] {
            for invert in [false, true] {
                let mut engine = Engine::new(Settings {
                    encoder_relative_format: format.into(),
                    encoder_step: 3,
                    encoder_invert: invert,
                    ..Settings::default()
                });
                engine.process(controls(&[], 15, 0));
                let clockwise = engine.process(controls(&[], 0, 0));
                assert_eq!(
                    clockwise.midi,
                    vec![[0xb0, 1, if invert { negative } else { positive }]; 3]
                );
                assert!(
                    matches!(clockwise.events[0], Event::Encoder { delta, .. } if delta == if invert { -3 } else { 3 })
                );
                assert_eq!(
                    engine.process(controls(&[], 15, 0)).midi,
                    vec![[0xb0, 1, if invert { positive } else { negative }]; 3]
                );
            }
        }
    }

    #[test]
    fn maximum_inverted_step_does_not_overflow() {
        let mut engine = Engine::new(Settings {
            encoder_step: 16,
            encoder_invert: true,
            ..Settings::default()
        });
        engine.process(controls(&[], 0, 0));
        let effects = engine.process(controls(&[], 8, 0));
        assert_eq!(effects.midi, vec![[0xb0, 1, 65]; 128]);
        assert!(matches!(
            effects.events[0],
            Event::Encoder { delta: 128, .. }
        ));
    }

    #[test]
    fn absolute_encoder_respects_custom_range_initial_step_and_invert() {
        let mut engine = Engine::new(Settings {
            encoder_mode: "absolute".into(),
            encoder_min: 40,
            encoder_max: 70,
            encoder_initial: 50,
            encoder_step: 8,
            encoder_invert: true,
            ..Settings::default()
        });
        engine.process(controls(&[], 15, 0));
        assert_eq!(
            engine.process(controls(&[], 0, 0)).midi,
            vec![[0xb0, 1, 42]]
        );
        assert_eq!(
            engine.process(controls(&[], 1, 0)).midi,
            vec![[0xb0, 1, 40]]
        );
        assert_eq!(
            engine.process(controls(&[], 13, 0)).midi,
            vec![[0xb0, 1, 70]]
        );
    }

    #[test]
    fn encoder_config_reset_and_preservation_match_control_changes() {
        let mut engine = Engine::new(Settings {
            encoder_mode: "absolute".into(),
            encoder_initial: 50,
            ..Settings::default()
        });
        engine.process(controls(&[], 0, 0));
        engine.process(controls(&[], 1, 0));
        let mut settings = engine.settings.clone();
        settings.encoder_step = 4;
        settings.encoder_invert = true;
        settings.encoder_relative_format = "twos_complement".into();
        engine.configure(settings);
        assert_eq!(
            engine.process(controls(&[], 2, 0)).midi,
            vec![[0xb0, 1, 47]]
        );

        let mut settings = engine.settings.clone();
        settings.encoder_min = 20;
        settings.encoder_max = 80;
        settings.encoder_initial = 60;
        engine.configure(settings);
        assert_eq!(engine.encoder_absolute[0], 60);
        assert!(engine.process(controls(&[], 3, 0)).midi.is_empty());
        assert_eq!(
            engine.process(controls(&[], 4, 0)).midi,
            vec![[0xb0, 1, 56]]
        );
    }

    #[test]
    fn strip_endpoints_and_release_does_not_send_a_jump() {
        let mut engine = Engine::new(Settings::default());
        assert_eq!(engine.process(controls(&[], 0, 1)).midi, vec![[0xb0, 9, 0]]);
        assert_eq!(
            engine.process(controls(&[], 0, 200)).midi,
            vec![[0xb0, 9, 127]]
        );
        let release = engine.process(controls(&[], 0, 0));
        assert!(release.midi.is_empty());
        assert!(matches!(
            release.events[0],
            Event::Strip {
                touched: false,
                value: 127,
                ..
            }
        ));
        assert!(engine.process(controls(&[], 0, 0)).events.is_empty());
    }

    #[test]
    fn pitch_bend_uses_full_14_bit_range_and_channel() {
        let mut engine = Engine::new(Settings {
            touch_strip_mode: "pitch_bend".into(),
            midi_channel: 16,
            ..Settings::default()
        });
        assert_eq!(engine.process(controls(&[], 0, 1)).midi, vec![[0xef, 0, 0]]);
        assert_eq!(
            engine.process(controls(&[], 0, 200)).midi,
            vec![[0xef, 127, 127]]
        );
        assert!(engine.process(controls(&[], 0, 0)).midi.is_empty());
    }

    #[test]
    fn pitch_bend_resets_after_release_on_panic_channel_and_mode_changes() {
        let mut engine = Engine::new(Settings {
            touch_strip_mode: "pitch_bend".into(),
            midi_channel: 3,
            ..Settings::default()
        });
        engine.process(controls(&[], 0, 200));
        engine.process(controls(&[], 0, 0));
        assert_eq!(
            engine.release_all().midi,
            vec![[0xb2, 123, 0], [0xe2, 0, 64]]
        );
        assert_eq!(engine.release_all().midi, vec![[0xb2, 123, 0]]);

        engine.process(controls(&[], 0, 1));
        engine.process(controls(&[], 0, 0));
        let mut settings = engine.settings.clone();
        settings.midi_channel = 4;
        assert_eq!(
            engine.configure(settings).midi,
            vec![[0xb2, 123, 0], [0xe2, 0, 64]]
        );

        engine.process(controls(&[], 0, 200));
        engine.process(controls(&[], 0, 0));
        let mut settings = engine.settings.clone();
        settings.touch_strip_mode = "cc".into();
        assert_eq!(engine.configure(settings).midi, vec![[0xe3, 0, 64]]);
    }

    #[test]
    fn cleanup_releases_mapped_sustain_and_panic_stops_all_sound() {
        let mut engine = Engine::new(Settings {
            touch_strip_cc: 64,
            ..Settings::default()
        });
        engine.process(controls(&[], 0, 200));
        engine.process(controls(&[], 0, 0));
        let mut settings = engine.settings.clone();
        settings.midi_channel = 2;
        assert_eq!(
            engine.configure(settings).midi,
            vec![[0xb0, 64, 0], [0xb0, 123, 0]]
        );
        assert_eq!(
            engine.panic().midi,
            vec![[0xb1, 123, 0], [0xb1, 64, 0], [0xb1, 120, 0]]
        );
        engine.process(controls(&[], 0, 200));
        let mut settings = engine.settings.clone();
        settings.touch_strip_cc = 9;
        assert_eq!(engine.configure(settings).midi, vec![[0xb1, 64, 0]]);
    }

    #[test]
    fn parsed_hid_reports_produce_midi_and_physical_pad_events() {
        let mut engine = Engine::new(Settings::default());
        let press = crate::input::parse_report(&[0x02, 12, 0x18, 0x00]).unwrap();
        let effects = engine.process(press);
        assert_eq!(effects.midi, vec![[0x90, 36, 64]]);
        assert!(matches!(
            effects.events[0],
            Event::Pad {
                pad: 1,
                pressed: true,
                note: 36,
                ..
            }
        ));
        let mut controls_report = [0x01, 0, 0, 0, 0, 0, 0, 15, 0, 0, 1];
        controls_report[3] = 1 << 6; // button22, Play
        assert_eq!(
            engine
                .process(crate::input::parse_report(&controls_report).unwrap())
                .midi,
            vec![[0xb0, 42, 127], [0xb0, 9, 0]]
        );
        controls_report[3] = 0;
        controls_report[7] = 0;
        controls_report[10] = 200;
        assert_eq!(
            engine
                .process(crate::input::parse_report(&controls_report).unwrap())
                .midi,
            vec![[0xb0, 42, 0], [0xb0, 1, 65], [0xb0, 9, 127]]
        );
        assert_eq!(
            engine.release_all().midi,
            vec![[0x80, 36, 0], [0xb0, 123, 0]]
        );
    }

    #[test]
    fn note_edges_are_deduplicated_and_remap_releases_old_notes_and_channel() {
        let mut engine = Engine::new(Settings::default());
        assert_eq!(
            engine.process(pad(12, PadEventType::NoteOn, 2048)).midi,
            vec![[0x90, 36, 64]]
        );
        assert!(
            engine
                .process(pad(12, PadEventType::PressOn, 2048))
                .midi
                .is_empty()
        );
        let mut settings = engine.settings.clone();
        settings.notemaps[12] = 60;
        settings.midi_channel = 2;
        assert_eq!(
            engine.configure(settings).midi,
            vec![[0x80, 36, 0], [0xb0, 123, 0]]
        );
        assert_eq!(
            engine.process(pad(12, PadEventType::NoteOn, 2048)).midi,
            vec![[0x91, 60, 64]]
        );
        assert_eq!(
            engine.release_all().midi,
            vec![[0x81, 60, 0], [0xb1, 123, 0]]
        );
    }

    #[test]
    fn color_update_keeps_held_notes_and_repaints() {
        let mut engine = Engine::new(Settings::default());
        engine.process(pad(0, PadEventType::NoteOn, 4095));
        let mut settings = engine.settings.clone();
        settings.pad_colors[0] = 1;
        assert!(engine.configure(settings).midi.is_empty());
        let mut lights = Lights::new();
        engine.paint(&mut lights);
        assert_eq!(lights.get_pad(0), (PadColors::Red, Brightness::Bright));
        assert_eq!(lights.get_pad(1), (PadColors::Blue, Brightness::Dim));
    }

    fn cc_pad_settings() -> Settings {
        let mut settings = Settings {
            poly_aftertouch: true,
            ..Settings::default()
        };
        // Physical pad 1 (bottom left) sends CC 20 on channel 10.
        settings.pad_modes[12] = "cc".into();
        settings.pad_ccs[12] = 20;
        settings.pad_cc_channels[12] = 10;
        settings
    }

    #[test]
    fn cc_pads_send_127_and_0_on_their_channel_without_aftertouch() {
        let mut engine = Engine::new(cc_pad_settings());
        let press = engine.process(pad(12, PadEventType::NoteOn, 32));
        assert_eq!(press.midi, vec![[0xb9, 20, 127]]);
        assert!(matches!(
            press.events[0],
            Event::Pad {
                pad: 1,
                pressed: true,
                channel: 10,
                mode: "cc",
                cc: Some(20),
                ..
            }
        ));
        assert!(
            engine
                .process(pad(12, PadEventType::Aftertouch, 4095))
                .midi
                .is_empty()
        );
        assert!(
            engine
                .process(pad(12, PadEventType::PressOn, 4095))
                .midi
                .is_empty()
        );
        assert_eq!(
            engine.process(pad(12, PadEventType::NoteOff, 0)).midi,
            vec![[0xb9, 20, 0]]
        );
        // Neighboring note pads are unchanged.
        assert_eq!(
            engine.process(pad(13, PadEventType::NoteOn, 2048)).midi,
            vec![[0x90, 37, 64]]
        );
        let note_event = engine.process(pad(13, PadEventType::NoteOff, 0));
        assert!(matches!(
            note_event.events[0],
            Event::Pad {
                mode: "note",
                cc: None,
                channel: 1,
                ..
            }
        ));
    }

    #[test]
    fn held_cc_pads_are_released_by_panic_and_remapping() {
        let mut engine = Engine::new(cc_pad_settings());
        engine.process(pad(12, PadEventType::NoteOn, 2048));
        engine.process(pad(13, PadEventType::NoteOn, 2048));
        assert_eq!(
            engine.panic().midi,
            vec![
                [0xb9, 20, 0],
                [0x80, 37, 0],
                [0xb0, 123, 0],
                [0xb0, 64, 0],
                [0xb0, 120, 0]
            ]
        );
        engine.process(pad(12, PadEventType::NoteOn, 2048));
        let mut settings = engine.settings.clone();
        settings.pad_modes[12] = "note".into();
        // The old CC is released with the old channel before the mode changes.
        assert_eq!(
            engine.configure(settings).midi,
            vec![[0xb9, 20, 0], [0xb0, 123, 0]]
        );
        assert_eq!(
            engine.process(pad(12, PadEventType::NoteOn, 2048)).midi,
            vec![[0x90, 36, 64]]
        );
        let mut settings = engine.settings.clone();
        settings.pad_cc_channels[0] = 2;
        assert_eq!(
            engine.configure(settings).midi,
            vec![[0x80, 36, 0], [0xb0, 123, 0]]
        );
        let mut settings = engine.settings.clone();
        settings.pad_colors[0] = 1;
        assert!(engine.configure(settings).midi.is_empty());
    }

    #[test]
    fn cc_pad_sustain_on_another_channel_is_not_tracked_as_shared_sustain() {
        let mut settings = cc_pad_settings();
        settings.pad_ccs[12] = 64;
        let mut engine = Engine::new(settings);
        engine.process(pad(12, PadEventType::NoteOn, 2048));
        engine.process(pad(12, PadEventType::NoteOff, 0));
        assert_eq!(engine.release_all().midi, vec![[0xb0, 123, 0]]);
    }

    #[test]
    fn cc_pads_light_like_note_pads() {
        let mut engine = Engine::new(cc_pad_settings());
        engine.process(pad(12, PadEventType::NoteOn, 2048));
        let mut lights = Lights::new();
        engine.paint(&mut lights);
        assert_eq!(lights.get_pad(12).1, Brightness::Bright);
        assert_eq!(lights.get_pad(13).1, Brightness::Dim);
    }

    fn toggle_settings() -> Settings {
        let mut settings = cc_pad_settings();
        settings.pad_cc_toggles[12] = true;
        settings.button_toggles[22] = true; // Play, CC 42
        settings
    }

    #[test]
    fn toggle_cc_pads_latch_on_press_and_ignore_release() {
        let mut engine = Engine::new(toggle_settings());
        let mut lights = Lights::new();
        engine.paint(&mut lights);
        assert_eq!(lights.get_pad(12).1, Brightness::Dim);
        let on = engine.process(pad(12, PadEventType::NoteOn, 2048));
        assert_eq!(on.midi, vec![[0xb9, 20, 127]]);
        assert!(matches!(
            on.events[0],
            Event::Pad {
                toggled: Some(true),
                ..
            }
        ));
        assert!(
            engine
                .process(pad(12, PadEventType::NoteOff, 0))
                .midi
                .is_empty()
        );
        engine.paint(&mut lights);
        assert_eq!(lights.get_pad(12).1, Brightness::Bright, "on stays bright");
        assert_eq!(
            engine.process(pad(12, PadEventType::NoteOn, 2048)).midi,
            vec![[0xb9, 20, 0]]
        );
        engine.process(pad(12, PadEventType::NoteOff, 0));
        engine.paint(&mut lights);
        assert_eq!(lights.get_pad(12).1, Brightness::Dim, "off goes low");
        // Toggle only applies in CC mode; note pads ignore the flag.
        let mut settings = engine.settings.clone();
        settings.pad_cc_toggles[13] = true;
        engine.configure(settings);
        assert_eq!(
            engine.process(pad(13, PadEventType::NoteOn, 2048)).midi,
            vec![[0x90, 37, 64]]
        );
        assert_eq!(
            engine.process(pad(13, PadEventType::NoteOff, 0)).midi,
            vec![[0x80, 37, 0]]
        );
    }

    #[test]
    fn toggle_buttons_latch_and_always_show_their_state() {
        let mut engine = Engine::new(toggle_settings());
        let mut lights = Lights::new();
        engine.paint(&mut lights);
        assert_eq!(lights.get_button(Buttons::Play), Brightness::Dim);
        assert_eq!(lights.get_button(Buttons::Stop), Brightness::Off);
        let press = engine.process(controls(&[22], 0, 0));
        assert_eq!(press.midi, vec![[0xb0, 42, 127]]);
        assert!(matches!(
            press.events[0],
            Event::Button {
                toggled: Some(true),
                value: 127,
                ..
            }
        ));
        assert!(engine.process(controls(&[], 0, 0)).midi.is_empty());
        engine.paint(&mut lights);
        assert_eq!(lights.get_button(Buttons::Play), Brightness::Bright);
        engine.process(controls(&[22], 0, 0));
        assert_eq!(
            engine.process(controls(&[], 0, 0)).midi,
            Vec::<[u8; 3]>::new()
        );
        engine.paint(&mut lights);
        assert_eq!(lights.get_button(Buttons::Play), Brightness::Dim);
        // Reserved buttons cannot toggle.
        let mut engine = Engine::new(Settings {
            encoder_switch_button: Some(22),
            ..toggle_settings()
        });
        engine.process(controls(&[], 0, 0));
        assert!(engine.process(controls(&[22], 0, 0)).midi.is_empty());
        assert!(engine.settings.is_switch_button(22));
    }

    #[test]
    fn panic_switches_toggles_off_and_remapping_releases_only_changed_ones() {
        let mut engine = Engine::new(toggle_settings());
        engine.process(pad(12, PadEventType::NoteOn, 2048));
        engine.process(controls(&[22], 0, 0));
        engine.process(controls(&[], 0, 0));
        let snapshot = engine.snapshot();
        assert!(matches!(
            snapshot,
            Event::Snapshot { toggled_pads, ref toggled_buttons, .. }
                if toggled_pads[12] && toggled_buttons[22]
        ));
        // Unrelated edits keep the latch.
        let mut settings = engine.settings.clone();
        settings.pad_colors[0] = 1;
        settings.notemaps[0] = 60;
        let effects = engine.configure(settings);
        assert!(!effects.midi.contains(&[0xb9, 20, 0]));
        assert!(!effects.midi.contains(&[0xb0, 42, 0]));
        // Changing a toggle's CC switches the old CC off first.
        let mut settings = engine.settings.clone();
        settings.button_ccs[22] = 50;
        // CC 123 is the existing release for any changed mapping.
        assert_eq!(
            engine.configure(settings).midi,
            vec![[0xb0, 123, 0], [0xb0, 42, 0]]
        );
        let mut settings = engine.settings.clone();
        settings.pad_cc_toggles[12] = false;
        assert_eq!(engine.configure(settings).midi, vec![[0xb9, 20, 0]]);

        let mut engine = Engine::new(toggle_settings());
        engine.process(pad(12, PadEventType::NoteOn, 2048));
        engine.process(pad(12, PadEventType::NoteOff, 0));
        engine.process(controls(&[22], 0, 0));
        let panic = engine.panic().midi;
        assert!(panic.contains(&[0xb9, 20, 0]) && panic.contains(&[0xb0, 42, 0]));
        assert!(!panic.contains(&[0xb0, 42, 127]));
        let mut lights = Lights::new();
        engine.paint(&mut lights);
        assert_eq!(lights.get_pad(12).1, Brightness::Dim);
    }

    #[test]
    fn a_latched_sustain_toggle_survives_remapping_other_controls() {
        let mut settings = toggle_settings();
        settings.button_ccs[22] = 64;
        let mut engine = Engine::new(settings);
        engine.process(controls(&[22], 0, 0));
        engine.process(controls(&[], 0, 0));
        let mut settings = engine.settings.clone();
        settings.notemaps[0] = 60;
        assert!(!engine.configure(settings).midi.contains(&[0xb0, 64, 0]));
        assert!(engine.panic().midi.contains(&[0xb0, 64, 0]));
    }

    #[test]
    fn aftertouch_is_optional_and_never_opens_a_note() {
        let mut engine = Engine::new(Settings::default());
        engine.process(pad(0, PadEventType::NoteOn, 32));
        assert!(
            engine
                .process(pad(0, PadEventType::Aftertouch, 2048))
                .midi
                .is_empty()
        );
        engine.settings.poly_aftertouch = true;
        assert_eq!(
            engine.process(pad(0, PadEventType::Aftertouch, 2048)).midi,
            vec![[0xa0, 48, 64]]
        );
        engine.release_all();
        assert!(
            engine
                .process(pad(0, PadEventType::Aftertouch, 2048))
                .midi
                .is_empty()
        );
        assert!(
            engine
                .process(pad(0, PadEventType::PressOn, 0))
                .midi
                .is_empty()
        );
    }
}
