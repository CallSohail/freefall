Freefall Live is a dry-run preview. [Setup and privacy guide](https://github.com/CallSohail/freefall/blob/realtime-preview-1/clients/README.md#rust-live-preview).

- Linux X11 x86-64 AppImage includes the service. Run the following in a terminal with port 8765 free.
- Windows x64 CLI requires the Python service. Cross-compiled on Linux, not tested on Windows.
- macOS users can build the existing Swift app from source on a Mac. The Rust Live flags apply to the Windows and Linux clients.

```sh
chmod +x Freefall-x86_64.AppImage
./Freefall-x86_64.AppImage --appimage-extract-and-run --fake --live-provider fake:fixture --refresh-ms 250 --seconds 5
```

The scripted demo sends fixture frames and requires no API key. Real hosted providers may receive screen and audio data. These preview binaries are unsigned. Compare downloads against SHA256SUMS.
