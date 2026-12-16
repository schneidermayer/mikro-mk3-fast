# Mikro MK3 Lite

**Play your Mikro. Skip the bloat.**

A free Mac MIDI helper for the **Maschine Mikro MK3**. No Native Access, Komplete Kontrol, or NIHostIntegrationAgent required.

[**Download**](https://github.com/schneidermayer/mikro-mk3-lite/releases/latest) · [Release notes](https://github.com/schneidermayer/mikro-mk3-lite/releases) · [Issues](https://github.com/schneidermayer/mikro-mk3-lite/issues)

![Pads, note assignments, and color palettes](docs/images/mikro-midi.png)

## Setup

Requires **Apple Silicon, macOS 14+, and Maschine Mikro MK3**. Release downloads are signed and notarized.

1. Unzip the download and move **Mikro MK3 Lite.app** to Applications. Version 0.6.0 and earlier use the name **Mikro MIDI.app**.
2. Plug in your Mikro and open the app. No button combination is needed.
3. Enable **Mikro MIDI** as an input in your music app and load an instrument.

Mikro MK3 Lite keeps running when you close its window. Reopen it from the menu bar or Dock; choose **Quit Mikro MK3 Lite** to stop the driver. Your music app supplies the sound.

To start automatically, enable **Setup → App behavior → Launch at login**. It is off by default and opens Mikro MK3 Lite quietly, without showing a window or taking focus. Keep **Start driver when app opens** enabled to connect automatically. If macOS requests approval, use **Open Login Items…** to allow it in System Settings.

While the driver runs, plugging in your Mikro connects it automatically. Unplugging returns to **Waiting for Mikro** and keeps the MIDI port available, so your DAW retains its routing. **Stop driver** stays stopped until you choose **Start driver**; reopening the controls does not restart it. **Quit** stops the app and driver until you open the app again or the next enabled login launch.

On macOS, the driver waits for USB events and commands without periodic device polling. When the controls are closed, minimized, or fully covered, live input messages and activity logging pause; MIDI and controller LEDs keep working. Opening the controls refreshes the current held pads, buttons, knob, and strip state.

## Controls

- **Pads:** velocity-sensitive notes, optional aftertouch, eight color palettes, and adjustable LED brightness. ⌘-click or ⇧-click to color or transpose several pads together.
- **Pads as CC:** set any pad to send a CC instead of a note, with its own CC number and channel.
- **Buttons:** individual CC assignments with press/release feedback.
- **Press or Toggle:** CC pads and buttons send 127 while held (**Press**) or switch between 127 and 0 on each press (**Toggle**, lit bright when on and low when off). Panic, unplugging, and stopping the driver switch all toggles off.
- **Knob:** relative or absolute CC, direction, step size, range, and separate press/touch mappings.
- **Touch strip:** CC or 14-bit pitch bend.
- **Button switching:** two assignments each for the knob and touch strip, toggled by a hardware button, including while the app runs in the background.
- **Presets:** import/export JSON from the sidebar. Settings save automatically. **Setup → Reset MIDI assignments** preserves colors and supports Undo.
- **Background:** choose **Run in background** in the sidebar to close the window and keep playing. In **Setup → App behavior** (⌘,), choose whether closing the window keeps the app running and whether it appears in the menu bar, Dock, or both. At least one remains enabled so you can always reopen the app. These preferences save separately from MIDI presets.
- **Menu bar:** view controller status, open the window, start or stop the driver, send All notes off, or quit.

### Buttons

![Button CC mappings](docs/images/mikro-midi-buttons.png)

### Knob

![Knob modes, range, step size, and direction](docs/images/mikro-midi-knob.png)

### Touch strip

![Touch strip mapping and live position](docs/images/mikro-midi-strip.png)

### Setup

![Background behavior, menu bar and Dock visibility, and MIDI settings](docs/images/mikro-midi-setup.png)

## MIDI defaults

| Control | Output on channel 1 |
| --- | --- |
| Pads 1–16, starting at bottom left | Notes 36–51 |
| Buttons | CC 20–58; press 127, release 0 |
| Knob press / touch | CC 59 / 60 |
| Knob rotation | CC 1; relative 65 clockwise / 63 counterclockwise |
| Touch strip | CC 9, values 0–127 |

Match your DAW's relative encoder format: **64 offset = 65/63**, **two's complement = 1/127**, or **sign magnitude = 1/65**. Step size is 1–16; relative mode sends repeated increments. Absolute mode defaults to 0–127, starting at 64.

Use MIDI Learn to assign controls. Play, Record, and Stop send CC 42, 43, and 44—not MIDI clock or transport messages. The strip holds its last value after release; Panic centers pitch bend. Pad colors use the controller's fixed palette.

### Switch assignments while playing

In **Knob** or **Touch strip**, choose a **Switch button**, then use **Edit A** and **Edit B** to configure the two assignments. Press and release that hardware button to toggle between them. Choose the same button on both pages to switch both controls together, or choose separate buttons for independent switching. **Off** keeps the original single-assignment behavior.

The selected button is reserved for switching and stops sending its usual CC. Its LED stays lit while assignment B is selected (the knob press has no LED). The app shows the active assignment separately from the assignment you are editing. Each knob assignment keeps its own absolute value, and switching away from a strip assignment releases any pitch bend or sustain it was sending.

Mappings and switch-button choices save with your settings and exported presets. The driver starts on A; Panic and USB reconnection preserve the active assignment. Changing a control’s switch button returns that control to A; assigning a shared button returns both to A.

## Troubleshooting

- **Waiting for controller:** check the USB cable and close other controller software. Reconnection is automatic.
- **USB access or input error:** close other controller software, then reconnect USB or stop and start the driver to retry.
- **No sound:** enable the MIDI input, load an instrument, and arm or monitor its track.
- **Stuck notes:** use **Setup → All notes off (Panic)**.

Settings: `~/Library/Application Support/Mikro MIDI/settings.json`.

## Build

Install [Rust](https://www.rust-lang.org/tools/install) and Apple's Command Line Tools, then:

```sh
git clone https://github.com/schneidermayer/mikro-mk3-lite.git
cd mikro-mk3-lite
make check
make app
open "dist/Mikro MK3 Lite.app"
```

The build creates an ad-hoc signed app, ZIP, and checksum in `dist/`. For a notarized release, set `SIGNING_IDENTITY` and `NOTARY_PROFILE` to your Developer ID certificate and saved notarytool profile.

`make check-launch` checks quiet login startup, reopening, and quitting in a temporary preview app. With Accessibility access, it also checks Dock/menu bar visibility and closing the window. It does not register a login item or start the MIDI driver.

The Rust bridge also runs independently: `cargo run --release -- --help`. Linux dependencies and USB permissions are covered in the [upstream guide](https://github.com/r00tman/maschine-mikro-mk3-driver#readme). Packaged releases are for macOS; hardware testing was performed on macOS 27.0.1.

## Contributing

We encourage **AI-assisted contributions and pull requests written by coding agents**. A MIDI mapping test, a fix for stuck notes, or clearer setup instructions for your DAW are all good places to start.

Keep the change focused and explain how you checked it. For code changes, run `make check` and mention whether you tested with a Mikro MK3. You can contribute even without the controller.

## Credits

By Hannes Schneidermayer, built on [r00tman's Maschine Mikro MK3 driver](https://github.com/r00tman/maschine-mikro-mk3-driver) by Viktor Rudnev. [MIT License](LICENSE).

Independent software, unaffiliated with Native Instruments. Provides MIDI control, not Controller Editor or Maschine integration.
