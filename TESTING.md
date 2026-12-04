# Call operation test coverage

Run the default suite from the project folder:

```sh
cargo test --locked
cargo fmt --check
```

Tests use local UDP sockets, so run them where local networking is permitted. SIP tests create local endpoints and a simulated provider. They do not call Twilio or the PSTN, use saved credentials, or open a microphone. Only these fixtures disable the phone actor's audio hardware startup.

Latest recorded local result: **66 passed, 0 failed, 2 optional external-PBX/audio-device tests ignored** (some actor/SIP tests are timing-sensitive and can fail occasionally on a loaded machine; rerun to confirm).

## Covered operations

| Operation | Assertions |
| --- | --- |
| Registration | Digest 407 challenge, successful registration, refresh, rejected credentials, unregister/disconnect, registration deadline |
| Outgoing calls | Dial, ringing, answer, busy response, cancellation, no-answer deadline, reject a second active call |
| Incoming calls | Caller display sanitization, answer, decline, remote cancel, reject a second caller as busy |
| Connected controls | Mute/unmute state, negotiated DTMF received at peer, reject invalid tones, reject device changes during call |
| Hang-up | Local, remote, and simultaneous hang-up, outgoing and incoming calls, lifecycle/state release, repeated calls after hang-up |
| Shutdown | Connected call, incoming ringing call, stopped actor rejects commands, disconnect prevents redial |
| Failure recovery | Expired registration/teardown, stale call controls, invalid account/dial target, invalid secure destination |
| Provider routing | Private Contact with public Record-Route, outbound proxy without Record-Route, 407 retry, private Record-Route followed by receiver hang-up |
| Incoming ringtone | Tone cadence and level bounds, immediate silence on cancellation, speaker-release handshake; optional real/virtual output smoke test |
| Audio selection | System defaults, named devices, disconnected input/output |
| UI | Actual Hang up pointer click while another operation is pending, duplicate request suppression |
| Diagnostics | Append across sessions and bounded rotation |
| Android layout (`src/ui/mobile_tests.rs`) | The Android layout runs in an egui context at 411×891, 360×640, 800×1280 and 891×411 dp. At each size every screen (sign-in, history, keypad, contacts, add contact, profile, settings, recording controls, menu, incoming/connected/ending call) is checked: every control is at least 48 dp, text is at least 12 sp, and nothing is drawn past the window edge |
| Android operations | Bottom tabs, history filters, calling back from history, keypad digits/clear/Call, tones during a call, Answer/Decline/Mute/Hang up, add/search/call a contact, profile save and log out, menu and Back button (never ends a call), System/Light/Dark appearance saved to disk, sign-in form, recording controls |

Actor integration tests are in `src/call_operations_tests.rs`; provider packet checks are in `src/sip_routing_tests.rs`. Unit and loopback tests cover validation, privacy, and repeated call teardown.

## Additional acceptance checks

The optional PBX test is run with:

```sh
cargo test --locked pbx_tests -- --ignored --nocapture
```

See `RELIABILITY_REVIEW.md` for test-account variables and dialplan setup. This test places calls to the configured test PBX.

Test real devices and your provider separately for audible two-way voice, unplug recovery, TLS certificate handling, sustained SRTP, and network/NAT failures. Default tests do not establish these. Hold, transfer, conferencing, and multiple accounts are not implemented.

Proxy tests cover numeric addresses and `localhost`. They check that a hostname Route never falls back to private Contact, with or without a private Record-Route. The simulated provider sends 407, 180, 200, and receiver BYE.

To verify an explicitly configured audio output, run `cargo test --locked ringtone_device_stream_starts_and_stops -- --ignored --nocapture`. Use `ALSA_CONFIG_PATH` to select a virtual ALSA output when testing without a physical speaker.
