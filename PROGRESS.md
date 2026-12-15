# Progress

| Phase | Status |
| --- | --- |
| 0–1 | Private GitHub repository, pinned Rust/WASM build, responsive studio, live Canvas preview and browser smoke tests |
| 2 | Netlify build and security configuration verified locally. Hosted preview pending account reconnection |
| 3–4 | Local file, demo and permission-gated mic, bounded PCM worklet and verified native DSP |
| 5 | WebGPU and WebGL2 initialized on Chromium 145 and Apple M3. Canvas fallback verified |
| 6–15 | In development |

The owner chose to keep GitHub private. The development preview contains
procedural audio and works with no account or backend. Hosting access,
cross-browser test results and release checks remain open.

## Audio and scene expansion

- Three original synth voices and an ensemble use the studio audio graph.
- Open audio is available directly from the viewport before playback starts.
- Fractal Bloom adds two audio-reactive fractal forms and three built-in
  presets. Canvas 2D draws the fractal with sampled points. The WebGPU
  renderer adds warped feedback trails when Low flash is off.
- Optional scene cycling advances every eight or sixteen detected onsets.

## Playback controls

- Mute speaker playback while the visualizer and source-audio recording
  continue. Volume and mute preferences are stored on the current device.
- Repeat a local file from the transport. The control is available while a
  local file is selected, and the choice applies to subsequent files in the
  same session.

## Recording and keyboard navigation

- Video capture holds its starting canvas dimensions when the viewport or
  render quality changes. The viewport can resize again once capture ends.
- Mobile drawers move keyboard focus into the opened panel and return it to
  the toggle when dismissed with Escape or the close button.

## Audio input feedback

- The source controls identify the current input, including when playback is
  paused or another input request fails.
- Permission, device, and decoding feedback appears alongside the source
  controls. The viewport still announces those messages to assistive technology.

## Preset library management

- The preset picker groups built-in presets and presets saved on this device.
- Saved presets can be removed after confirmation. The dialog supports Escape
  and restores keyboard focus, and the removal updates local storage.

## Stage navigation

- Previous and Next scene buttons in the viewport wrap through all nine
  scenes. Fullscreen shows the current scene, navigation, and an exit control.
- Fullscreen puts focus on Exit and restores it on return. Browsers that
  disallow fullscreen can use cinema mode and its scene controls.

## Transport precision and replay

- Timeline arrows seek five seconds. Home and End select the edges, and the
  slider exposes elapsed and total time to assistive technology.
- Finished local files show an ended state and a Replay action that restarts
  playback from the beginning.
