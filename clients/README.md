# Freefall clients for Windows and Linux

Rust workspace: `core` (shared, OS-neutral), `windows`, `linux`. The macOS
client is the Swift package in `app/` (moving to `clients/macos/`). Layout,
technology choice and first tasks: `MONOREPO.md`.

```
make test-clients       # every Rust test, plus end-to-end runs against the real brain with the fake model
make test-windows       # Windows crate only
make check-windows      # type-check the real Windows backends from any OS (needs the msvc target in rustup)
make test-linux         # Linux crate only
make check-linux        # type-check the Linux backends for x86_64 Linux from any OS (rustup target)
make e2e-linux          # Linux only: real backends against Xvfb, at-spi2-core and GTK windows
make appimage-linux     # Linux x86_64 only: AppImage with the bundled brain (never published)
make build-clients      # release binaries
```

The Windows client's real backends, its fixture app, end-to-end test and MSI
packaging: `windows/README.md`.

Every test runs on any OS: the OS seams (`core/src/backend.rs`: capture,
accessibility, input, process identity) have fakes (`core/src/fakes.rs`) that
never capture the real screen or touch the real pointer or keyboard. The
end-to-end tests start the brain with the scripted fake model
(`scripts/fake_brain.py`, loopback only, no key) when `FREEFALL_PYTHON` points
at a Python with the brain installed; `make test-clients` sets it.

Try a client against a local brain, with the fakes:

```
cargo run --manifest-path clients/Cargo.toml -p freefall-linux -- --fake --text "show me a dry run"
```

Modes: dry-run (the default), background, guide (explain, point and draw;
the client refuses every acting command itself) and drive (needs the app's
consent flow, so the headless binaries refuse it).

## Rust Live preview

The Linux and Windows clients support time-limited, dry-run Live sessions. Start the service from the repository root with Python 3.12 and the pinned dependencies. In PowerShell, use `py -3.12` to create the environment and `.venv\Scripts\python.exe` for the two Python commands that follow.

```sh
python3.12 -m venv .venv
.venv/bin/python -m pip install -e .
.venv/bin/python -m freefall.cli serve --provider fake:demo --decider local
```

In another terminal, run the downloaded Windows CLI as `.\freefall-windows.exe` or the built Linux binary as shown below. The Linux AppImage also starts the service automatically if port 8765 is free. Use the AppImage by itself for the simplest offline demo.

```sh
cargo build --locked --manifest-path clients/Cargo.toml -p freefall-linux
clients/target/debug/freefall-linux --fake --live-provider fake:fixture --refresh-ms 250 --seconds 5
```

Expect a frame count at the end. The scripted fixture does not narrate the screen. To test audio without a microphone, run the following command on Linux with FFmpeg installed.

```sh
ffmpeg -v error -f lavfi -i anullsrc=r=24000:cl=mono -t 1 -f s16le - | clients/target/debug/freefall-linux --fake --live-provider fake:fixture --pcm-stdin --seconds 3
```

Only use `--pcm-stdin` with a binary pipe containing little-endian 24 kHz mono signed PCM16. The client never opens a microphone. It reads up to 20 ms per chunk and queues at most three chunks. Input ending leaves the screen session running until the time limit. Quit early with Ctrl+C. Live prints transcripts and leaves spoken output off.

**Privacy:** Omitting `--fake` enables desktop capture. Use `--private NAME` to limit capture to a supported window. Dry-run prevents input injection. It still sends media to the selected provider. With a hosted Live provider, screens and any piped audio can leave the machine. Configure credentials on the brain, never on the command line. The brain includes Gemini Live, OpenAI Realtime and Qwen adapters. Local text and vision providers such as Ollama use the separate `--text` path. A generic chat endpoint cannot accept a Live stream.

To test a built binary with an isolated service, use `.venv/bin/python clients/scripts/check_live.py clients/target/debug/freefall-linux`. This checks pacing, audio framing, rejection of malformed samples and unsupported providers, and a subsequent text task. See the [architecture notes](skydive-research.md) for known limits.

## Feedback and screen refresh

The Rust Linux and Windows clients print each reply and completed command
batch as it arrives. A slow model can still take time to produce its first
reply. While a task is pending, the clients wait 1000 ms between screen
captures by default. Use `--refresh-ms 250` to request a fresh screen up to
four times per second. The accepted range is 100 to 1000 ms. Capture,
encoding, output and transport add time to each cycle.

To try this without a key or desktop access, start the scripted brain from
the repository root and keep its terminal open.

```sh
.venv/bin/python clients/scripts/fake_brain.py --data-dir .scratch/fake-brain
```

In another terminal, replace PORT with the number it printed. On Windows,
use the freefall-windows package instead.

```sh
cargo run --locked --manifest-path clients/Cargo.toml -p freefall-linux -- --fake --brain ws://127.0.0.1:PORT/v1/session --refresh-ms 250 --text "show me a dry run"
```

The fake client uses fixture data. With real capture, shorter intervals
can send more screen data to the brain and increase CPU and network use.
The client retains the last 16 frame mappings. If a slow model refers to
a frame that has expired, the client refuses the action. Increase the
interval if you see `no_frame_mapping`. The brain selects the model
independently of the refresh interval. See the [provider options](../README.md)
for local and hosted models. This option does not change the Swift app
or enable continuous voice input.

## Linux client

```
freefall-linux [--brain URL] [--text TEXT] [--mode dry-run|background|guide] [--private NAME|pid:N]
```

| Part | X11 | Wayland |
|---|---|---|
| Full screen (default) | root window, RandR monitors | ScreenCast portal, monitor source, PipeWire (`pipewire` feature) |
| Private mode (fail closed) | the target's own window pixmaps (Composite) on a black frame; windows by `_NET_WM_PID` plus /proc start time; a window shows only after Damage reports the app redrew all of it since its pixmap was made (first redirect, map, resize) | ScreenCast portal, window source (the compositor streams that one window) |
| Accessibility (Private mode only) | AT-SPI over zbus, only connections whose pid (and start time) is the target, checked again for every bus name met while walking; password text never read; full-screen runs never touch AT-SPI | same |
| Background mode | AT-SPI Action (a press-like action only, never "action 0"), EditableText, Component.GrabFocus; pointer and keyboard untouched; coordinate input refused | same |
| Drive mode | XTest (refused while the user holds a modifier) | RemoteDesktop portal |
| Esc twice | XInput2 raw events; XTest input is tagged as the agent's | GlobalShortcuts portal stop shortcut (default Super+Esc), stops everything at once; counts only when the compositor reports the keys it bound |

Background mode needs a working stop monitor: without one (no XInput2, or a
stop shortcut the compositor did not bind) only dry-run and guide run.
Portal calls time out (10 s for a call, 120 s for a dialog answer).

`--private NAME` matches /proc comm, the executable name, X11 WM_CLASS or the
AT-SPI application name; two running instances are refused (use `pid:N`).
The client sends `platform: "linux"` in session.create (the core derives it
from the client name).

What has run where:

- macOS: every pure part (pixels and JPEG, window ownership, paint tracking,
  the AT-SPI walk over a scripted bus, key maps, XInput2 mapping, portal
  parsing, target resolution, the stop-monitor rule) is unit-tested;
  `make check-linux` type-checks and clippy-checks all Linux code except the
  `pipewire` module.
- Real Linux (Ubuntu 24.04, Xvfb, throwaway machine): `scripts/e2e.sh`
  passes, and `pw.rs` type-checks against libpipewire. The Wayland portals
  at runtime have not run; the AppImage script has run there (see the PR).
- Wayland Private mode: the portal does not say which process owns the
  window the user picked, so the binding is the user's pick in the dialog.

The AppImage script remaps build paths in the binary (`--remap-path-prefix`),
drops pip's `direct_url.json`, and fails if the home or repo path appears in
the client, the brain or its metadata.

Dependencies are pinned exactly in `Cargo.toml` and fixed with checksums in
`Cargo.lock`; build with `--locked`. Add one only pinned, with a reason.
Linux: `x11rb` 0.13.2, `zbus` 5.13.2 (pure Rust), `jpeg-encoder` 0.6.1 (pure
Rust, all OSes), `pipewire` 0.9.2 (optional, needs libpipewire-0.3 and clang).
