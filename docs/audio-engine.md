# Audio engine

The source feeds independent analysis, recording and playback paths. The
output gain adjusts monitoring volume. Microphone and display audio feed
analysis and recording only. Local files are decoded by the browser from
object URLs, which are revoked when playback is replaced or stopped.

An AudioWorklet downmixes the analysis feed and transfers 1,024-sample PCM
blocks from a fixed buffer pool. The main thread accepts up to four pending
blocks, returns transferred buffers, and tracks dropped batches and latency.
Where worklets are unavailable, an AnalyserNode provides time-domain samples.
No audio data is uploaded.

Rust removes DC from each window, applies a periodic Hann taper and executes
a reused FFT plan. One-sided FFT power compensates for FFT length and window
energy. Bin power is distributed across the overlapping frequency-band edges
and cropped at Nyquist. The analyzer also measures RMS, peak, centroid,
rolloff, spectral flatness and positive spectral flux.

A smoothed flux baseline and deviation give an adaptive onset threshold.
The tracker enforces a 230 ms refractory interval. The latest inter-onset
interval anchors a cluster of up to eight intervals, weighted by recency.
Tempo stays unknown until the cluster has adequate support, and the tracker
resets after prolonged absence of onsets. This is an onset-based estimate and
can report a rhythmic subdivision for some material.

The built-in synth generates an eight-second phrase in Rust at the active
audio context's sample rate. Sub bass uses additive harmonics, Glass bells
uses phase modulation, and Pulse reed combines odd harmonics. Each voice
can play alone or in the ensemble. All four choices use the same looping
transport, analysis, recording, and playback paths as the demo.

Scene cycling counts detected onsets from the active source. The count survives
multiple PCM blocks per animation frame. Changing the source, FFT size, cycle
interval, or current scene starts a fresh count. The cycle is off by default.
