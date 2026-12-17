# <img src="docs/images/icon.png" width="44" align="absmiddle" alt=""> Mikro MK3 Fast

Use the **Maschine Mikro MK3** as a MIDI controller on an Apple Silicon Mac with macOS 14 or later. No Native Instruments software required.

[**Download**](https://github.com/schneidermayer/mikro-mk3-fast/releases/latest) · [Issues](https://github.com/schneidermayer/mikro-mk3-fast/issues) · [Contribute with AI](#contributing)

![Pads, note assignments, and color palettes](docs/images/mikro-midi.png)

## Setup

1. Unzip the signed, notarized release. Move **Mikro MK3 Fast.app** (also distributed as **Mikro MIDI.app**) to Applications.
2. Connect your Mikro by USB and open the app.
3. Enable **Mikro MIDI** as an input in your music app, load an instrument and arm or monitor its track.

By default, closing the window keeps the driver running. Reopen it from the menu bar or Dock. The MIDI port stays available when you unplug the Mikro, so your DAW keeps its routing. **Stop driver** pauses automatic reconnection until you choose **Start driver**.

In **Setup → App behavior** (⌘,), choose whether to run in the background and where the app appears. Enable **Launch at login** and **Start driver when app opens** to connect quietly at login. If macOS requests approval, choose **Open Login Items…**.

## Controls

| Control | Default output on channel 1 |
| --- | --- |
| Pads 1–16, starting at bottom left | Velocity-sensitive notes 36–51 |
| Buttons | CC 20–58, press 127 and release 0 |
| Knob press / touch | CC 59 / 60 |
| Knob rotation | CC 1, relative 65 clockwise / 63 counterclockwise |
| Touch strip | CC 9, values 0–127 |

- ⌘-click pads to select several or ⇧-click for a range. Change colors and transpose together. **Setup** controls LED brightness and polyphonic aftertouch.
- Use MIDI Learn to map buttons. Play, Record and Stop send CC 42, 43 and 44.
- Match the knob to your DAW’s relative format. Choose **64 offset** (65/63), **two’s complement** (1/127) or **sign magnitude** (1/65). Step size sets 1–16 increments per detent. Absolute mode defaults to 0–127, starting at 64.
- The strip sends CC or 14-bit pitch bend and holds its value on release. **Panic** centers pitch bend.

Settings save to `~/Library/Application Support/Mikro MIDI/settings.json`. Use **Presets** to import or export JSON. **Reset MIDI assignments** preserves colors and brightness and supports Undo.

### Switch assignments while playing

On **Knob** or **Touch strip**, choose a **Switch button** and configure **Edit A** and **Edit B**. Press the hardware button to toggle, even in the background. Choose the same button for both controls to switch them together. **Off** restores the button’s usual CC.

The switch button sends no CC. Its LED lights up for B, except for the knob press, which has no LED. Each knob assignment remembers its absolute value. Switching the strip releases pitch bend or sustain.

The driver starts on A. Panic and USB reconnection preserve the active assignment. Changing a switch button resets its control to A. Assigning a shared button resets both.

<details>
<summary>Buttons, knob, touch strip and setup screenshots</summary>

![Button CC mappings](docs/images/mikro-midi-buttons.png)
![Knob modes, range, step size, and direction](docs/images/mikro-midi-knob.png)
![Touch strip mapping and live position](docs/images/mikro-midi-strip.png)
![Background behavior, menu bar and Dock visibility, and MIDI settings](docs/images/mikro-midi-setup.png)

</details>

## Performance

Event-driven Rust HID driver paired with a native SwiftUI control window. No Native Access, Komplete Kontrol, or NIHostIntegrationAgent background daemons. Measured on an Apple M3 Max at idle and during a 10 s UI reflow stress test (120 continuous window resize steps via `./scripts/stress-benchmark.py`):

| Metric | Mikro MK3 Fast | Notes |
| --- | --- | --- |
| Memory footprint (idle / 10 s stress) | **56.2 MiB / 59.2 MiB** (2 processes) | `footprint` physical footprint (UI + Rust MIDI driver) |
| CPU (idle / 10 s stress) | **0.0% / 15.4%** (peak 27.0%) | Event-driven USB HID; hidden window suppresses UI work |
| Direct Metal GPU (idle / stress) | **0 ms / 0 ms** | WindowServer compositing only |
| Resize latency (median / p95) | **3.39 ms / 8.34 ms** | 120 continuous resize frames |
| Startup (launch → window) | **449 ms** | Launch to first window (`CGWindowListCopyWindowInfo`) |
| Disk space (app bundle) | **5.2 MiB** | `du -sk` on `Mikro MK3 Fast.app` (arm64) |

![Mikro MK3 Fast footprint, startup, and disk usage](docs/images/performance.svg)

## Troubleshooting

- **Waiting for Mikro or USB errors** — Check the cable, close other controller software and reconnect USB or restart the driver.
- **No sound** — Check the MIDI input, instrument and track monitoring.
- **Stuck notes** — Choose **All notes off (Panic)** in Setup or the menu bar.

## Contributing

**We encourage AI-assisted contributions and pull requests from coding agents.** Try a MIDI mapping test, a driver fix or clearer DAW setup instructions. You can contribute without a controller.

Keep each pull request focused. Describe what changed, run `make check` for code changes and mention whether you tested with a Mikro MK3.

## Build

Install [Rust](https://www.rust-lang.org/tools/install) and Apple’s Command Line Tools. From the repository root, run

```sh
make check
make install
```

- `make app` creates an ad-hoc signed app, ZIP and checksum in `dist/`. For notarization, set `SIGNING_IDENTITY` and `NOTARY_PROFILE`.
- `make check-launch` tests startup, reopening and quitting in preview mode. Accessibility access enables additional menu bar, Dock and window checks.
- `cargo run --release -- --help` shows standalone driver options. See the [upstream guide](https://github.com/r00tman/maschine-mikro-mk3-driver#readme) for Linux dependencies and USB permissions.

## Credits

By Hannes Schneidermayer, based on [r00tman’s Maschine Mikro MK3 driver](https://github.com/r00tman/maschine-mikro-mk3-driver) by Viktor Rudnev. [MIT License](LICENSE).

Independent software, unaffiliated with Native Instruments.
