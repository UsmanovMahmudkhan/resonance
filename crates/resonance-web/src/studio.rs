use leptos::prelude::*;

const SCENES: [(&str, &str, &str); resonance_scenes::SceneId::ALL.len()] = [
    ("Singularity", "Gravity & particles", "orbit"),
    ("Spectrum", "Frequency & waveform", "spectrum"),
    ("Fluidity", "Dye & motion", "fluid"),
    ("Horizon", "Procedural terrain", "terrain"),
    ("Infinity", "Fractal tunnel", "tunnel"),
    ("Synapse", "Reactive networks", "network"),
    ("Morphosis", "Shifting sculpture", "morph"),
    ("Aurora", "Atmospheric light", "aurora"),
    ("Fractal Bloom", "Recursive filaments", "fractal"),
];

pub fn studio() -> impl IntoView {
    view! {
        <header class="top">
            <div class="brand"><span class="brand-mark" aria-hidden="true"><i></i><i></i><i></i><i></i><i></i></span><div><strong>"RESONANCE"</strong><small>"AUDIOVISUAL STUDIO"</small></div></div>
            <div class="top-right">
                <span class="top-scene" id="top-scene">"Singularity"</span>
                <span class="status"><i></i><span id="backend">"Initializing"</span></span>
                <span id="fps" class="fps">"— FPS"</span>
                <a class="icon-button source-link" href="https://github.com/UsmanovMahmudkhan/resonance" aria-label="View source on GitHub" target="_blank" rel="noreferrer">"GitHub " <span aria-hidden="true">"↗"</span></a>
                <button id="fullscreen" class="icon-button" title="Fullscreen (F)" aria-label="Fullscreen">"⛶"</button>
            </div>
        </header>
        <main class="studio" id="studio">
            <aside class="rail library" id="library">
                <div class="panel-title"><h2>"Scene library"</h2><button id="close-library" class="drawer-close" aria-label="Close scene library">"×"</button></div>
                <nav id="scenes" aria-label="Visualization scenes">
                    {SCENES.into_iter().enumerate().map(|(index,(name,detail,icon))| view! {
                        <button class="scene" data-scene=index aria-pressed={if index == 0 { "true" } else { "false" }}>
                            <span class=format!("scene-icon {icon}") aria-hidden="true"></span>
                            <span class="scene-label"><strong>{name}</strong><small>{detail}</small></span>
                        </button>
                    }).collect_view()}
                </nav>
                <label class="scene-cycle" for="scene-cycle">"Advance scenes"
                    <select id="scene-cycle">
                        <option value="0">"Off"</option>
                        <option value="8">"Every 8 beats"</option>
                        <option value="16">"Every 16 beats"</option>
                    </select>
                </label>
                <div class="rail-end" id="library-tools">
                    <section id="audio-input" class="settings source-settings" aria-labelledby="audio-input-title">
                        <h3 id="audio-input-title">"Audio input"</h3>
                        <div class="input-source-grid">
                            <button id="demo-source" class="tool-button source-control">"Demo"</button>
                            <button id="local-source" class="tool-button source-control">"Open file"</button>
                            <button id="mic-source" class="tool-button source-control">"Mic"</button>
                            <button id="display-source" class="tool-button source-control">"Tab audio"</button>
                        </div>
                        <div class="synth-controls">
                            <select id="synth-voice" aria-label="Synth voice">
                                <option value="ensemble">"Synth ensemble"</option>
                                <option value="sub">"Sub bass"</option>
                                <option value="glass">"Glass bells"</option>
                                <option value="reed">"Pulse reed"</option>
                            </select>
                            <button id="synth-source" class="tool-button source-control">"Play synth"</button>
                        </div>
                        <p id="input-feedback" class="input-feedback"></p>
                        <input id="audio-file" type="file" accept="audio/*,.flac,.ogg,.aac" aria-label="Local audio file" hidden />
                        <div class="mobile-volume">
                            <button id="mobile-mute" class="icon-button mute-button" aria-label="Mute playback" aria-pressed="false">"Mute"</button>
                            <input id="mobile-volume" type="range" min="0" max="100" value="75" aria-label="Volume" />
                        </div>
                        <p class="helper">"Drop audio in the viewport. Files stay on this device."</p>
                    </section>
                    <section class="settings preset-settings">
                        <h3>"Presets"</h3>
                        <select id="preset-select" aria-label="Preset library"></select>
                        <input id="preset-name" class="text-input" type="text" placeholder="Preset name" aria-label="Preset name" maxlength="64" />
                        <div class="source-buttons">
                            <button id="preset-save" class="tool-button">"Save"</button>
                            <button id="preset-copy" class="tool-button">"Duplicate"</button>
                            <button id="preset-rename" class="tool-button" disabled>"Rename"</button>
                        </div>
                        <details class="preset-more">
                            <summary>"More preset actions"</summary>
                            <div class="source-buttons">
                                <button id="preset-import" class="tool-button">"Import"</button>
                                <button id="preset-export" class="tool-button">"Export"</button>
                                <button id="preset-share" class="tool-button">"Share"</button>
                                <button id="preset-reset" class="tool-button">"Reset"</button>
                                <button id="preset-random" class="tool-button">"Randomize"</button>
                                <button id="preset-remove" class="tool-button preset-danger" disabled>"Remove saved preset"</button>
                            </div>
                            <input id="random-seed" class="text-input" type="number" aria-label="Random seed" placeholder="Optional seed" min="1" max="16777215" />
                            <input id="share-url" class="text-input" type="url" aria-label="Preset share link" readonly hidden />
                            <input id="preset-file" type="file" accept=".json,application/json" aria-label="Preset JSON file" hidden />
                        </details>
                    </section>
                </div>
            </aside>
            <section class="stage" id="stage" aria-label="Live visualization">
                <div class="stage-head">
                    <div class="stage-label"><span class="live-mark" aria-hidden="true"></span>"VIEWPORT"</div>
                    <div class="scene-navigation" role="group" aria-label="Scene navigation">
                        <button id="prev-scene" class="icon-button" title="Previous scene (←)" aria-label="Previous scene" aria-keyshortcuts="ArrowLeft" aria-controls="viewport">"‹"</button>
                        <span id="fullscreen-scene">"Singularity"</span>
                        <button id="next-scene" class="icon-button" title="Next scene (→)" aria-label="Next scene" aria-keyshortcuts="ArrowRight" aria-controls="viewport">"›"</button>
                    </div>
                    <div class="view-buttons">
                        <button id="toggle-library" class="icon-button" title="Toggle library" aria-label="Toggle scene library" aria-controls="library" aria-expanded="true">"◧"</button>
                        <button id="cinema" class="icon-button" title="Cinema mode (H)" aria-label="Cinema mode" aria-pressed="false">"□"</button>
                        <button id="toggle-inspector" class="icon-button" title="Toggle controls" aria-label="Toggle controls" aria-controls="inspector" aria-expanded="true">"◨"</button>
                        <button id="exit-fullscreen" class="icon-button" title="Exit fullscreen (Esc)" aria-label="Exit fullscreen">"×"</button>
                    </div>
                </div>
                <div class="viewport" id="viewport">
                    <canvas id="visual" aria-label="Audio-reactive scene"></canvas>
                    <div class="frame-corners" aria-hidden="true"><i></i><i></i><i></i><i></i></div>
                    <div class="viewport-hud"><span id="viewport-state"><i></i><span id="viewport-signal">"SILENT PREVIEW"</span></span><span id="resolution">"—"</span></div>
                    <div class="scene-overlay">
                        <h1 id="scene-name">"Singularity"</h1>
                        <p id="scene-detail">"A particle field in orbit around a central attractor."</p>
                        <div id="stage-actions" class="action-row">
                            <button id="start-demo" class="primary">"▶  Start Experience"</button>
                            <button id="open-audio" class="tool-button">"Open audio"</button>
                            <button id="silent-preview" class="tool-button">"Silent preview"</button>
                        </div>
                    </div>
                </div>
                <div class="stage-foot"><span><span class="signal-mark" aria-hidden="true">"∿"</span> " LIVE SIGNAL"</span><output id="message" aria-live="polite">"Choose a source or start the demo"</output><span id="stage-diagnostic"></span></div>
            </section>
            <aside class="rail inspector" id="inspector">
                <div class="panel-title"><h2>"Scene controls"</h2><button id="close-inspector" class="drawer-close" aria-label="Close controls">"×"</button></div>
                <div id="inspector-tools">
                    <section class="settings">
                        <h3>"Scene"</h3>
                        <label for="intensity">"Intensity" <output id="intensity-value">"65%"</output></label>
                        <input id="intensity" type="range" min="0" max="100" value="65"/>
                        <label for="motion">"Motion" <output id="motion-value">"50%"</output></label>
                        <input id="motion" type="range" min="0" max="100" value="50"/>
                        <label for="hue">"Color shift" <output id="hue-value">"0°"</output></label>
                        <input id="hue" type="range" min="0" max="360" value="0"/>
                        <label for="scene-form"><span id="form-label">"Distribution"</span>
                            <select id="scene-form"><option value="0" id="form-first">"Orbital"</option><option value="1" id="form-second">"Spherical"</option></select>
                        </label>
                        <label for="scene-count"><span id="count-label">"Particles"</span><output id="scene-count-value">"10000"</output></label>
                        <input id="scene-count" type="range" min="1000" max="64000" step="1000" value="10000" />
                        <label for="scene-extra"><span id="extra-label">"Turbulence"</span><output id="scene-extra-value">"38%"</output></label>
                        <input id="scene-extra" type="range" min="0" max="100" step="1" value="38" />
                    </section>
                    <details class="settings sub-panel">
                        <summary>"Palette and camera"</summary>
                        <label for="custom-gradient">"Custom gradient"<input id="custom-gradient" type="checkbox" /></label>
                        <div class="color-inputs">
                            <label for="gradient-start">"Start"<input id="gradient-start" type="color" value="#5d77f5" /></label>
                            <label for="gradient-end">"End"<input id="gradient-end" type="color" value="#e96dd1" /></label>
                        </div>
                        <label for="pan-x">"Pan X"<output id="pan-x-value">"0%"</output></label>
                        <input id="pan-x" type="range" min="-100" max="100" value="0" />
                        <label for="pan-y">"Pan Y"<output id="pan-y-value">"0%"</output></label>
                        <input id="pan-y" type="range" min="-100" max="100" value="0" />
                    </details>
                    <details class="settings sub-panel modulation-panel">
                        <summary>"Modulation matrix"</summary>
                        <label for="route-source">"Source"<select id="route-source"></select></label>
                        <label for="route-target">"Target"<select id="route-target"></select></label>
                        <label for="route-curve">"Curve"<select id="route-curve"></select></label>
                        <label for="route-amount">"Amount"<input id="route-amount" type="number" min="-1" max="1" step="0.05" value="0.4" /></label>
                        <details class="preset-more">
                            <summary>"Route timing and range"</summary>
                            <label for="route-sensitivity">"Sensitivity"<input id="route-sensitivity" type="number" min="0" max="4" step="0.1" value="1" /></label>
                            <label for="route-minimum">"Minimum"<input id="route-minimum" type="number" min="0" max="1" step="0.05" value="0" /></label>
                            <label for="route-maximum">"Maximum"<input id="route-maximum" type="number" min="0" max="1" step="0.05" value="1" /></label>
                            <label for="route-attack">"Attack (s)"<input id="route-attack" type="number" min="0" max="2" step="0.01" value="0.045" /></label>
                            <label for="route-release">"Release (s)"<input id="route-release" type="number" min="0" max="3" step="0.01" value="0.23" /></label>
                            <label for="route-rate">"LFO rate (Hz)"<input id="route-rate" type="number" min="0.01" max="8" step="0.01" value="0.30" /></label>
                        </details>
                        <button id="route-add" class="tool-button">"Add route"</button>
                        <select id="route-list" aria-label="Active modulation routes"></select>
                        <button id="route-remove" class="tool-button">"Remove selected"</button>
                    </details>
                    <section class="settings quality-settings">
                        <h3>"Rendering"</h3>
                        <label for="quality">"Quality"<select id="quality">
                            <option>"Auto"</option><option>"Eco"</option><option>"Balanced"</option><option>"High"</option><option>"Ultra"</option>
                        </select></label>
                        <details class="sub-panel">
                            <summary>"Performance diagnostics"</summary>
                            <dl class="diagnostics">
                                <div><dt>"Active profile"</dt><dd id="perf-quality">"Auto · Balanced"</dd></div>
                                <div><dt>"Frame time"</dt><dd id="perf-frame">"—"</dd></div>
                                <div><dt>"CPU update"</dt><dd id="perf-cpu">"—"</dd></div>
                                <div><dt>"GPU viewport pass"</dt><dd id="perf-gpu">"—"</dd></div>
                                <div><dt>"Scene detail"</dt><dd id="perf-count">"—"</dd></div>
                            </dl>
                        </details>
                    </section>
                    <details class="settings sub-panel">
                        <summary>"Comfort settings"</summary>
                        <label for="reduced-motion">"Reduced motion"<input id="reduced-motion" type="checkbox" /></label>
                        <label for="low-flash">"Low flash"<input id="low-flash" type="checkbox" checked /></label>
                    </details>
                    <section class="settings post-settings">
                        <h3>"Post-processing"</h3>
                        <label for="bloom">"Bloom"<output id="bloom-value">"35%"</output></label>
                        <input id="bloom" type="range" min="0" max="100" value="35" />
                        <label for="trails">"Trails"<output id="trails-value">"25%"</output></label>
                        <input id="trails" type="range" min="0" max="100" value="25" />
                        <label for="exposure">"Exposure"<output id="exposure-value">"40%"</output></label>
                        <input id="exposure" type="range" min="0" max="100" value="40" />
                        <p class="helper" id="post-help">"Full effects require WebGPU."</p>
                    </section>
                    <details class="settings sub-panel">
                        <summary>"Capture settings"</summary>
                        <label for="record-format">"Format"<select id="record-format">
                            <option value="auto">"Auto"</option>
                            <option value="webm" id="record-format-webm">"WebM"</option>
                            <option value="mp4" id="record-format-mp4">"MP4"</option>
                        </select></label>
                        <label for="record-quality">"Video quality"<select id="record-quality">
                            <option value="compact">"Compact · 24 FPS"</option>
                            <option value="studio" selected>"Studio · 30 FPS"</option>
                            <option value="high">"High · 60 FPS"</option>
                        </select></label>
                        <label for="record-audio">"Include source audio"<input id="record-audio" type="checkbox" /></label>
                        <output id="record-mime"></output>
                        <p class="helper">"Record up to two minutes. Video is saved on this device."</p>
                    </details>
                    <section class="settings signal-settings">
                        <h3>"Audio analysis"</h3>
                        <label for="sensitivity">"Sensitivity"<output id="sensitivity-value">"50%"</output></label>
                        <input id="sensitivity" type="range" min="0" max="100" value="50" />
                        <label for="fft-size">"FFT window"<select id="fft-size"><option>"1024"</option><option selected>"2048"</option><option>"4096"</option></select></label>
                        <div class="band-meters">
                            {["Sub", "Bass", "Low mid", "Mid", "Upper mid", "Presence", "Treble"].into_iter().enumerate().map(|(i,name)| view! {
                                <div><label for=format!("band-{i}")>{name}</label><meter id=format!("band-{i}") min="0" max="1" value="0"></meter></div>
                            }).collect_view()}
                        </div>
                        <dl class="diagnostics">
                            <div><dt>"RMS"</dt><dd id="audio-rms">"0.00"</dd></div>
                            <div><dt>"Peak"</dt><dd id="audio-peak">"0.00"</dd></div>
                            <div><dt>"Centroid"</dt><dd id="audio-centroid">"0 Hz"</dd></div>
                            <div><dt>"PCM"</dt><dd id="audio-source-status">"Idle"</dd></div>
                            <div><dt>"Latency / drops"</dt><dd id="audio-latency">"—"</dd></div>
                        </dl>
                    </section>
                </div>
            </aside>
        </main>
        <footer class="transport" id="transport">
            <div class="track">
                <span class="track-icon" aria-hidden="true">"♫"</span>
                <div><strong id="track-name">"Silent preview"</strong><small id="track-kind">"LOCAL SESSION"</small></div>
            </div>
            <div class="transport-body" id="transport-body"><button id="play" class="play-button" aria-label="Play">"▶"</button>
                <div class="timeline"><canvas id="transport-wave" class="transport-wave" aria-label="Live audio waveform"></canvas><input id="seek" type="range" min="0" max="1" step="0.01" value="0" aria-label="Playback progress" title="Use the arrow keys to seek five seconds" disabled />
                <output id="clock">"00:00 / 00:00"</output></div>
                <button id="repeat-file" class="icon-button" aria-label="Repeat local file" aria-pressed="false" title="Repeat local file" disabled>"↻"</button>
            </div>
            <div class="transport-side" id="transport-side">
                <div class="tempo"><strong id="bpm">"— BPM"</strong><small><span id="confidence">"0%"</span>" confidence"</small></div>
                <div class="capture-controls">
                    <output id="record-clock" aria-label="Recording duration"></output>
                    <button id="screenshot" class="tool-button" aria-label="Export PNG" title="Export PNG">"PNG"</button>
                    <button id="record" class="icon-button" aria-label="Record video" aria-pressed="false" title="Record video">"●"</button>
                </div>
                <div class="volume">
                    <button id="mute" class="icon-button mute-button" aria-label="Mute playback" aria-pressed="false">"Mute"</button>
                    <input id="volume" type="range" min="0" max="100" value="75" aria-label="Volume" />
                </div>
            </div>
        </footer>
        <dialog id="preset-remove-dialog" class="preset-dialog" aria-labelledby="preset-remove-title" aria-describedby="preset-remove-description">
            <h2 id="preset-remove-title">"Remove saved preset?"</h2>
            <p id="preset-remove-description">"Remove “"<strong id="preset-remove-name"></strong>"” from this device?"</p>
            <div class="preset-dialog-actions">
                <button id="preset-remove-cancel" class="tool-button" autofocus>"Keep preset"</button>
                <button id="preset-remove-confirm" class="tool-button preset-danger">"Remove preset"</button>
            </div>
        </dialog>
    }
}
