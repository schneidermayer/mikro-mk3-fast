use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct EncoderAssignment {
    pub cc: u8,
    pub mode: String,
    pub step: u8,
    pub invert: bool,
    pub relative_format: String,
    pub min: u8,
    pub max: u8,
    pub initial: u8,
}

impl Default for EncoderAssignment {
    fn default() -> Self {
        Self {
            cc: 74,
            mode: "relative".into(),
            step: 1,
            invert: false,
            relative_format: "offset".into(),
            min: 0,
            max: 127,
            initial: 64,
        }
    }
}

impl EncoderAssignment {
    fn validate(&self) -> Result<(), String> {
        if self.cc > 127
            || !matches!(self.mode.as_str(), "relative" | "absolute")
            || !(1..=16).contains(&self.step)
            || !matches!(
                self.relative_format.as_str(),
                "offset" | "twos_complement" | "sign_magnitude"
            )
            || self.max > 127
            || self.min >= self.max
            || !(self.min..=self.max).contains(&self.initial)
        {
            return Err("Invalid encoder_alternate CC, mode, step, format, or value range".into());
        }
        Ok(())
    }

    pub(crate) fn value_mapping_changed(&self, other: &Self) -> bool {
        self.cc != other.cc
            || self.mode != other.mode
            || self.min != other.min
            || self.max != other.max
            || self.initial != other.initial
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct StripAssignment {
    pub cc: u8,
    pub mode: String,
}

impl Default for StripAssignment {
    fn default() -> Self {
        Self {
            cc: 1,
            mode: "cc".into(),
        }
    }
}

/// Arrays follow the device report order: top row first, left to right.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Settings {
    pub notemaps: Vec<u8>,
    pub client_name: String,
    pub port_name: String,
    pub pad_colors: Vec<u8>,
    pub pad_idle_brightness: u8,
    pub pad_active_brightness: u8,
    pub midi_channel: u8,
    pub button_ccs: Vec<u8>,
    pub encoder_cc: u8,
    pub encoder_mode: String,
    pub encoder_step: u8,
    pub encoder_invert: bool,
    pub encoder_relative_format: String,
    pub encoder_min: u8,
    pub encoder_max: u8,
    pub encoder_initial: u8,
    pub encoder_switch_button: Option<u8>,
    pub encoder_alternate: EncoderAssignment,
    pub touch_strip_cc: u8,
    pub touch_strip_mode: String,
    pub touch_strip_switch_button: Option<u8>,
    pub touch_strip_alternate: StripAssignment,
    pub poly_aftertouch: bool,
    /// "note" (default) or "cc" per pad, in the same order as `notemaps`.
    pub pad_modes: Vec<String>,
    pub pad_ccs: Vec<u8>,
    pub pad_cc_channels: Vec<u8>,
    /// CC pads with a toggle switch between 127 and 0 on each press.
    pub pad_cc_toggles: Vec<bool>,
    /// Buttons that switch between 127 and 0 on each press instead of press/release.
    pub button_toggles: Vec<bool>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            notemaps: vec![
                48, 49, 50, 51, 44, 45, 46, 47, 40, 41, 42, 43, 36, 37, 38, 39,
            ],
            client_name: "Mikro MIDI".into(),
            port_name: "Mikro MIDI".into(),
            pad_colors: vec![11, 11, 11, 11, 10, 10, 10, 10, 7, 7, 7, 7, 3, 3, 3, 3],
            pad_idle_brightness: 1,
            pad_active_brightness: 3,
            midi_channel: 1,
            button_ccs: (20..=60).collect(),
            encoder_cc: 1,
            encoder_mode: "relative".into(),
            encoder_step: 1,
            encoder_invert: false,
            encoder_relative_format: "offset".into(),
            encoder_min: 0,
            encoder_max: 127,
            encoder_initial: 64,
            encoder_switch_button: None,
            encoder_alternate: EncoderAssignment::default(),
            touch_strip_cc: 9,
            touch_strip_mode: "cc".into(),
            touch_strip_switch_button: None,
            touch_strip_alternate: StripAssignment::default(),
            poly_aftertouch: false,
            pad_modes: vec!["note".into(); 16],
            // CC 102–117 are undefined in the MIDI spec; pad 1 (bottom left) is 102.
            pad_ccs: vec![
                114, 115, 116, 117, 110, 111, 112, 113, 106, 107, 108, 109, 102, 103, 104, 105,
            ],
            pad_cc_channels: vec![1; 16],
            pad_cc_toggles: vec![false; 16],
            button_toggles: vec![false; 41],
        }
    }
}

impl Settings {
    pub(crate) fn encoder_assignments(&self) -> [EncoderAssignment; 2] {
        [
            EncoderAssignment {
                cc: self.encoder_cc,
                mode: self.encoder_mode.clone(),
                step: self.encoder_step,
                invert: self.encoder_invert,
                relative_format: self.encoder_relative_format.clone(),
                min: self.encoder_min,
                max: self.encoder_max,
                initial: self.encoder_initial,
            },
            self.encoder_alternate.clone(),
        ]
    }

    pub(crate) fn strip_assignments(&self) -> [StripAssignment; 2] {
        [
            StripAssignment {
                cc: self.touch_strip_cc,
                mode: self.touch_strip_mode.clone(),
            },
            self.touch_strip_alternate.clone(),
        ]
    }

    pub(crate) fn pad_is_cc(&self, pad: usize) -> bool {
        self.pad_modes[pad] == "cc"
    }

    pub(crate) fn pad_is_toggle(&self, pad: usize) -> bool {
        self.pad_is_cc(pad) && self.pad_cc_toggles[pad]
    }

    pub(crate) fn button_is_toggle(&self, button: usize) -> bool {
        self.button_toggles[button] && !self.is_switch_button(button)
    }

    pub(crate) fn is_switch_button(&self, button: usize) -> bool {
        self.encoder_switch_button == Some(button as u8)
            || self.touch_strip_switch_button == Some(button as u8)
    }

    pub(crate) fn from_config(config: config::Config) -> Result<Self, Box<dyn std::error::Error>> {
        // config's typed deserializer coerces strings and fractional numbers.
        // Preserve source types so files follow the same strict schema as stdin.
        let value = config.try_deserialize::<serde_json::Value>()?;
        let settings: Self = serde_json::from_value(value)?;
        settings.validate()?;
        Ok(settings)
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        for (name, values, length, max) in [
            ("notemaps", &self.notemaps, 16, 127),
            ("pad_colors", &self.pad_colors, 16, 17),
            ("button_ccs", &self.button_ccs, 41, 127),
            ("pad_ccs", &self.pad_ccs, 16, 127),
            ("pad_cc_channels", &self.pad_cc_channels, 16, 16),
        ] {
            if values.len() != length {
                return Err(format!("{name} must contain exactly {length} values"));
            }
            if values.iter().any(|value| *value > max) {
                return Err(format!("{name} values must be between 0 and {max}"));
            }
        }
        if self.pad_cc_toggles.len() != 16 || self.button_toggles.len() != 41 {
            return Err(
                "pad_cc_toggles must contain 16 values and button_toggles 41 values".into(),
            );
        }
        if self.pad_cc_channels.contains(&0) {
            return Err("pad_cc_channels values must be between 1 and 16".into());
        }
        if self.pad_modes.len() != 16
            || self
                .pad_modes
                .iter()
                .any(|mode| !matches!(mode.as_str(), "note" | "cc"))
        {
            return Err("pad_modes must contain 16 values of 'note' or 'cc'".into());
        }
        if !(1..=16).contains(&self.midi_channel) {
            return Err("midi_channel must be between 1 and 16".into());
        }
        if self.pad_idle_brightness > 3 || self.pad_active_brightness > 3 {
            return Err("Pad brightness must be between 0 and 3".into());
        }
        if self.encoder_cc > 127 || self.touch_strip_cc > 127 {
            return Err("MIDI CC numbers must be between 0 and 127".into());
        }
        if !matches!(self.encoder_mode.as_str(), "relative" | "absolute") {
            return Err("encoder_mode must be 'relative' or 'absolute'".into());
        }
        if !(1..=16).contains(&self.encoder_step) {
            return Err("encoder_step must be between 1 and 16".into());
        }
        if !matches!(
            self.encoder_relative_format.as_str(),
            "offset" | "twos_complement" | "sign_magnitude"
        ) {
            return Err(
                "encoder_relative_format must be 'offset', 'twos_complement', or 'sign_magnitude'"
                    .into(),
            );
        }
        if self.encoder_max > 127
            || self.encoder_min >= self.encoder_max
            || !(self.encoder_min..=self.encoder_max).contains(&self.encoder_initial)
        {
            return Err("Encoder range must satisfy 0 <= encoder_min < encoder_max <= 127, with encoder_initial inside that range".into());
        }
        if !matches!(self.touch_strip_mode.as_str(), "cc" | "pitch_bend") {
            return Err("touch_strip_mode must be 'cc' or 'pitch_bend'".into());
        }
        for button in [self.encoder_switch_button, self.touch_strip_switch_button]
            .into_iter()
            .flatten()
        {
            if button > 39 {
                return Err("Assignment switch buttons must be between 0 and 39".into());
            }
        }
        self.encoder_alternate.validate()?;
        if self.touch_strip_alternate.cc > 127
            || !matches!(
                self.touch_strip_alternate.mode.as_str(),
                "cc" | "pitch_bend"
            )
        {
            return Err("Invalid touch_strip_alternate CC or mode".into());
        }
        for (name, value) in [
            ("client_name", &self.client_name),
            ("port_name", &self.port_name),
        ] {
            if value.trim().is_empty() || value.contains('\0') {
                return Err(format!(
                    "{name} must be nonempty and contain no NUL characters"
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Settings;
    use config::{Config, File, FileFormat};

    #[test]
    fn legacy_presets_disable_switching_and_alternates_roundtrip() {
        let legacy: Settings = serde_json::from_str(r#"{"encoder_cc":71}"#).unwrap();
        assert_eq!(legacy.encoder_switch_button, None);
        assert_eq!(legacy.touch_strip_switch_button, None);
        assert_eq!(legacy.encoder_alternate.cc, 74);
        assert_eq!(legacy.touch_strip_alternate.cc, 1);
        let source = r#"{"encoder_switch_button":39,"touch_strip_switch_button":11,"encoder_alternate":{"cc":2,"mode":"absolute","initial":20},"touch_strip_alternate":{"mode":"pitch_bend"}}"#;
        let settings: Settings = serde_json::from_str(source).unwrap();
        settings.validate().unwrap();
        assert_eq!(settings.encoder_alternate.step, 1);
        assert_eq!(settings.touch_strip_alternate.cc, 1);
        assert_eq!(
            serde_json::from_str::<Settings>(&serde_json::to_string(&settings).unwrap()).unwrap(),
            settings
        );
        let toml = "encoder_switch_button = 3\ntouch_strip_switch_button = 3\n[encoder_alternate]\ncc = 74\n[touch_strip_alternate]\nmode = 'pitch_bend'";
        Settings::from_config(
            Config::builder()
                .add_source(File::from_str(toml, FileFormat::Toml))
                .build()
                .unwrap(),
        )
        .unwrap();
    }

    #[test]
    fn assignment_switches_and_alternates_reject_invalid_values() {
        for source in [
            r#"{"encoder_switch_button":40}"#,
            r#"{"touch_strip_switch_button":255}"#,
            r#"{"encoder_alternate":{"cc":128}}"#,
            r#"{"encoder_alternate":{"mode":"wrong"}}"#,
            r#"{"encoder_alternate":{"step":0}}"#,
            r#"{"encoder_alternate":{"step":17}}"#,
            r#"{"encoder_alternate":{"relative_format":"wrong"}}"#,
            r#"{"encoder_alternate":{"min":64,"max":64}}"#,
            r#"{"encoder_alternate":{"max":128}}"#,
            r#"{"encoder_alternate":{"initial":128}}"#,
            r#"{"touch_strip_alternate":{"cc":128}}"#,
            r#"{"touch_strip_alternate":{"mode":"wrong"}}"#,
        ] {
            assert!(
                serde_json::from_str::<Settings>(source)
                    .unwrap()
                    .validate()
                    .is_err(),
                "accepted {source}"
            );
        }
        for source in [
            r#"{"encoder_switch_button":-1}"#,
            r#"{"encoder_switch_button":"3"}"#,
            r#"{"encoder_alternate":{"unexpected":1}}"#,
            r#"{"touch_strip_alternate":{"unexpected":1}}"#,
            r#"{"encoder_alternate":{"step":1.5}}"#,
            r#"{"touch_strip_alternate":{"cc":"1"}}"#,
        ] {
            assert!(
                serde_json::from_str::<Settings>(source).is_err(),
                "accepted {source}"
            );
        }
    }

    #[test]
    fn legacy_presets_keep_note_pads_and_no_toggles() {
        let legacy: Settings = serde_json::from_str(
            r#"{"notemaps":[60,61,62,63,56,57,58,59,52,53,54,55,48,49,50,51]}"#,
        )
        .unwrap();
        legacy.validate().unwrap();
        assert!(legacy.pad_modes.iter().all(|mode| mode == "note"));
        assert!((0..16).all(|pad| !legacy.pad_is_cc(pad)));
        assert_eq!(legacy.pad_cc_channels, vec![1; 16]);
        assert_eq!(legacy.pad_cc_toggles, vec![false; 16]);
        assert_eq!(legacy.button_toggles, vec![false; 41]);
        // Pad 1 is bottom left (index 12) and gets the first undefined CC.
        assert_eq!(legacy.pad_ccs[12], 102);
        assert_eq!(legacy.pad_ccs[3], 117);

        let mut settings = Settings::default();
        settings.pad_modes[0] = "cc".into();
        settings.pad_ccs[0] = 20;
        settings.pad_cc_channels[0] = 10;
        settings.pad_cc_toggles[0] = true;
        settings.button_toggles[22] = true;
        settings.validate().unwrap();
        assert!(settings.pad_is_toggle(0) && settings.button_is_toggle(22));
        assert_eq!(
            serde_json::from_str::<Settings>(&serde_json::to_string(&settings).unwrap()).unwrap(),
            settings
        );
        let toml = "pad_modes = ['cc','note','note','note','note','note','note','note','note','note','note','note','note','note','note','note']";
        let parsed = Settings::from_config(
            Config::builder()
                .add_source(File::from_str(toml, FileFormat::Toml))
                .build()
                .unwrap(),
        )
        .unwrap();
        assert!(parsed.pad_is_cc(0));
    }

    #[test]
    fn pad_modes_and_toggles_reject_invalid_values() {
        for (key, value) in [
            ("pad_modes", serde_json::json!(vec!["note"; 15])),
            ("pad_modes", serde_json::json!(vec!["velocity"; 16])),
            ("pad_ccs", serde_json::json!(vec![1; 15])),
            ("pad_ccs", serde_json::json!(vec![128; 16])),
            ("pad_cc_channels", serde_json::json!(vec![0; 16])),
            ("pad_cc_channels", serde_json::json!(vec![17; 16])),
            ("pad_cc_channels", serde_json::json!(vec![1; 17])),
            ("pad_cc_toggles", serde_json::json!(vec![true; 15])),
            ("button_toggles", serde_json::json!(vec![false; 39])),
        ] {
            let mut json = serde_json::json!({});
            json[key] = value;
            assert!(
                serde_json::from_value::<Settings>(json.clone())
                    .unwrap()
                    .validate()
                    .is_err(),
                "accepted {json}"
            );
        }
        assert!(serde_json::from_str::<Settings>(r#"{"pad_cc_channels":[-1]}"#).is_err());
        assert!(serde_json::from_str::<Settings>(r#"{"button_toggles":[1]}"#).is_err());
    }

    #[test]
    fn json_and_toml_preserve_defaults() {
        for (source, format) in [
            ("port_name = 'My drum pads'", FileFormat::Toml),
            (r#"{"port_name":"My drum pads"}"#, FileFormat::Json),
        ] {
            let settings = Settings::from_config(
                Config::builder()
                    .add_source(File::from_str(source, format))
                    .build()
                    .unwrap(),
            )
            .unwrap();
            settings.validate().unwrap();
            assert_eq!(settings.port_name, "My drum pads");
            assert_eq!(settings.notemaps, Settings::default().notemaps);
        }
    }

    #[test]
    fn rejects_wrong_lengths_ranges_modes_and_names() {
        let bad_configs = [
            r#"{"notemaps":[1]}"#,
            r#"{"pad_colors":[1]}"#,
            r#"{"button_ccs":[1]}"#,
            r#"{"midi_channel":0}"#,
            r#"{"midi_channel":17}"#,
            r#"{"pad_idle_brightness":4}"#,
            r#"{"pad_active_brightness":4}"#,
            r#"{"encoder_cc":128}"#,
            r#"{"touch_strip_cc":128}"#,
            r#"{"encoder_mode":"other"}"#,
            r#"{"encoder_step":0}"#,
            r#"{"encoder_step":17}"#,
            r#"{"encoder_relative_format":"other"}"#,
            r#"{"encoder_min":127}"#,
            r#"{"encoder_min":70,"encoder_max":60}"#,
            r#"{"encoder_max":128}"#,
            r#"{"encoder_min":65}"#,
            r#"{"encoder_max":63}"#,
            r#"{"encoder_initial":128}"#,
            r#"{"touch_strip_mode":"other"}"#,
            r#"{"client_name":"  "}"#,
            r#"{"port_name":""}"#,
        ];
        for json in bad_configs {
            let settings: Settings = serde_json::from_str(json).unwrap();
            assert!(settings.validate().is_err(), "accepted {json}");
        }
        for (key, length, value) in [
            ("notemaps", 16, 128),
            ("pad_colors", 16, 18),
            ("button_ccs", 41, 128),
        ] {
            let mut json = serde_json::json!({});
            json[key] = serde_json::json!(vec![value; length]);
            assert!(
                serde_json::from_value::<Settings>(json)
                    .unwrap()
                    .validate()
                    .is_err()
            );
        }
        assert!(serde_json::from_str::<Settings>(r#"{"midi_channel":-1}"#).is_err());
        assert!(serde_json::from_str::<Settings>(r#"{"unknown_option":true}"#).is_err());
    }

    #[test]
    fn defaults_are_valid_and_pad_numbers_ascend_from_bottom_left() {
        let settings = Settings::default();
        settings.validate().unwrap();
        assert_eq!(settings.notemaps[12], 36);
        assert_eq!(settings.notemaps[3], 51);
        assert_eq!(settings.button_ccs, (20..=60).collect::<Vec<_>>());
        assert_eq!(settings.encoder_step, 1);
        assert!(!settings.encoder_invert);
        assert_eq!(settings.encoder_relative_format, "offset");
        assert_eq!(
            (
                settings.encoder_min,
                settings.encoder_max,
                settings.encoder_initial
            ),
            (0, 127, 64)
        );
        assert_eq!(
            serde_json::from_str::<Settings>(&serde_json::to_string(&settings).unwrap()).unwrap(),
            settings
        );
    }

    #[test]
    fn encoder_range_accepts_endpoints_and_legacy_configs_gain_defaults() {
        let mut settings: Settings =
            serde_json::from_str(r#"{"encoder_mode":"absolute","encoder_cc":71}"#).unwrap();
        assert_eq!(settings.encoder_step, 1);
        assert_eq!(settings.encoder_initial, 64);
        settings.encoder_min = 10;
        settings.encoder_max = 20;
        settings.encoder_initial = 10;
        settings.validate().unwrap();
        settings.encoder_initial = 20;
        settings.validate().unwrap();
        assert!(serde_json::from_str::<Settings>(r#"{"encoder_invert":"true"}"#).is_err());
    }

    #[test]
    fn configuration_files_reject_fractional_and_string_numbers() {
        for (source, format) in [
            ("midi_channel = 1.5", FileFormat::Toml),
            ("midi_channel = '2'", FileFormat::Toml),
            (r#"{"encoder_cc":1.5}"#, FileFormat::Json),
            (r#"{"encoder_cc":"2"}"#, FileFormat::Json),
        ] {
            let result = Settings::from_config(
                Config::builder()
                    .add_source(File::from_str(source, format))
                    .build()
                    .unwrap(),
            );
            assert!(result.is_err(), "accepted {source}");
        }
    }
}
