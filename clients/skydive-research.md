# What continuous capture means for Freefall

[OpenAI's launch article](https://openai.com/index/meet-skydive/) describes a desktop video feed that continues while actions execute. Spoken input streams into the model. The user can correct the agent mid-task, see annotations and stop it. Those capabilities make a useful test for Freefall's responsiveness.

## Evidence from the Mac release

The [ChatGPT arm64 archive](https://persistent.oaistatic.com/codex-app-prod/ChatGPT-darwin-arm64-26.1212.32238.zip) matched the SHA-256 published in the [Homebrew cask](https://github.com/Homebrew/homebrew-cask/blob/HEAD/Casks/c/chatgpt.rb) for that version. The cask moves with each release.

- Archive SHA-256 `54780ce75b1cd2ed86891b67bcb59ca0351122580beea4dc45ab193c3c5fd6c8`
- Embedded Skydive version `26.1214.1002552` from its Info.plist
- Executable SHA-256 `1d88c39b3933e46e785f795099e91bcd0ac0dd39a18489d3a60d681844266493`

REA 7.1.0 identified the executable as an arm64 Mach-O using `rea inspect-artifact`. A separate read of the executable's dynamic library load commands confirmed ScreenCaptureKit, AVFoundation, VideoToolbox and LiveKitWebRTC. These dependencies are consistent with the public description. Static inspection cannot establish which codecs, frame rates, model routing or buffering policies are active. No native execution, Apple signature verification or decompilation was performed.

## Freefall implementation and test criteria

In the Rust runner, `wait_for_task` pumps a message and then checks whether capture is due. The client handles a command batch synchronously. A shorter refresh interval helps between batches, but capture can still stall during a long action.

A useful next test is a fake backend that delays an action for 500 ms while the fixture screen changes. At a requested 100 ms interval, measure whether a fresh frame reaches the brain before the action completes. Record frame age at send, time to first reply, and stop latency separately. Run with both a slow local provider and a hosted provider before making performance claims.

For continuous capture, isolate capture from action execution and keep only the newest unsent frame. Recheck private-window ownership before sending, discard queued data when scope changes, and preserve the original frame mapping for each command. Stop and takeover events must preempt media delivery. Enable audio only with explicit consent and a provider that advertises support.

## Inspection ledger

REA 7.1.0 artifact inspection identified three arm64 Mach-O files from the same package. These are high-confidence file identities. They do not prove runtime control flow.

| File | REA evidence ID |
| --- | --- |
| Skydive | `ev_ef9926a8d92f0be66691ef239016edeed06cff0ff2c3a2e31f3801e5166c0fd5` |
| LiveKitWebRTC | `ev_079e7a0734f3c9ac953367f806ce2fe51dd5335e2e190973689ab1ca57cda16e` |
| SkydiveHelper | `ev_84a1aa0dc2a0b00c1b64e16783f0e1d96de6af83cd6e22c42b5fbea0829a7985` |

The main image's library references and framework inventory support WebRTC use. The role of the helper, stream negotiation and server implementation remain unresolved. The Rust preview independently uses the documented Freefall WebSocket protocol. Screen frames are JPEG images. Input audio uses a bounded channel and the brain handles provider-specific rate limits. Screen capture and command handling still share a thread, so slow operations can delay media.
