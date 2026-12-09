use leptos::prelude::*;

const SCENES: [(&str, &str, &str); 8] = [
    ("Singularity", "Gravity & particles", "orbit"),
    ("Spectrum", "Frequency & waveform", "spectrum"),
    ("Fluidity", "Dye & motion", "fluid"),
    ("Horizon", "Procedural terrain", "terrain"),
    ("Infinity", "Fractal tunnel", "tunnel"),
    ("Synapse", "Reactive networks", "network"),
    ("Morphosis", "Shifting sculpture", "morph"),
    ("Aurora", "Atmospheric light", "aurora"),
];

pub fn studio() -> impl IntoView {
    view! {
        <header class="top">
            <div class="brand"><span class="brand-mark" aria-hidden="true"><i></i><i></i><i></i><i></i><i></i></span><div><strong>"RESONANCE"</strong><small>"AUDIOVISUAL STUDIO"</small></div></div>
            <div class="top-right">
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
                        <button class="scene" data-scene=index disabled={index != 0} aria-pressed={if index == 0 { "true" } else { "false" }}>
                            <span class=format!("scene-icon {icon}") aria-hidden="true"></span>
                            <span class="scene-label"><strong>{name}</strong><small>{detail}</small></span>
                        </button>
                    }).collect_view()}
                </nav>
                <div class="rail-end" id="library-tools"></div>
            </aside>
            <section class="stage" id="stage" aria-label="Live visualization">
                <div class="stage-head">
                    <div class="stage-label"><span class="live-mark" aria-hidden="true"></span>"VIEWPORT"</div>
                    <div class="view-buttons">
                        <button id="toggle-library" class="icon-button" title="Toggle library" aria-label="Toggle scene library" aria-controls="library" aria-expanded="true">"◧"</button>
                        <button id="cinema" class="icon-button" title="Cinema mode (H)" aria-label="Cinema mode" aria-pressed="false">"□"</button>
                        <button id="toggle-inspector" class="icon-button" title="Toggle controls" aria-label="Toggle controls" aria-controls="inspector" aria-expanded="true">"◨"</button>
                    </div>
                </div>
                <div class="viewport" id="viewport">
                    <canvas id="visual" aria-label="Audio-reactive scene"></canvas>
                    <div class="frame-corners" aria-hidden="true"><i></i><i></i><i></i><i></i></div>
                    <div class="viewport-hud"><span id="viewport-state"><i></i>"SILENT PREVIEW"</span><span id="resolution">"—"</span></div>
                    <div class="scene-overlay">
                        <h1 id="scene-name">"Singularity"</h1>
                        <p id="scene-detail">"A particle field in orbit around a central attractor."</p>
                        <div id="stage-actions"></div>
                    </div>
                </div>
                <div class="stage-foot"><span><span class="signal-mark" aria-hidden="true">"∿"</span> " LIVE SIGNAL"</span><output id="message" aria-live="polite">"Development preview"</output><span id="stage-diagnostic"></span></div>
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
                    </section>
                </div>
            </aside>
        </main>
        <footer class="transport" id="transport">
            <div class="track">
                <span class="track-icon" aria-hidden="true">"♫"</span>
                <div><strong id="track-name">"Silent preview"</strong><small id="track-kind">"LOCAL SESSION"</small></div>
            </div>
            <div class="transport-body" id="transport-body"><span class="transport-empty">"Audio input will appear here"</span></div>
            <div class="transport-side" id="transport-side"></div>
        </footer>
    }
}
