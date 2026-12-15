let graph;
let source;
let request = 0;
let revision = 0;
let pendingFile;
let outputLevel = 0.75;
let repeatFile = false;

function audioGraph() {
  if (graph) return graph;
  const Context = globalThis.AudioContext ?? globalThis.webkitAudioContext;
  if (!Context) throw new Error('Web Audio is unavailable.');
  const context = new Context();
  const analysis = context.createAnalyser();
  analysis.fftSize = 2048;
  analysis.smoothingTimeConstant = 0;
  const output = context.createGain();
  output.gain.value = outputLevel;
  output.connect(context.destination);
  const recording = context.createMediaStreamDestination();
  graph = { context, analysis, output, recording };
  void installWorklet(graph);
  return graph;
}

export async function activate() {
  const { context } = audioGraph();
  await context.resume();
  return context.sampleRate;
}

function beginRequest() {
  const ticket = ++request;
  pendingFile?.();
  pendingFile = undefined;
  return ticket;
}

function dispose(item) {
  if (!item) return;
  item.node?.disconnect();
  if (item.media) {
    item.media.pause();
    item.media.removeAttribute('src');
    item.media.load();
    URL.revokeObjectURL(item.url);
  }
  item.stream?.getTracks().forEach(track => track.stop());
  if (item.voice) {
    item.voice.onended = null;
    try { item.voice.stop(); } catch {}
    item.voice.disconnect();
  }
}

function select(item) {
  const old = source;
  source = item;
  revision++;
  const pcm = graph?.worklet;
  if (pcm) {
    for (const item of pcm.queue) pcm.node.port.postMessage(item.buffer, [item.buffer]);
    pcm.queue.length = 0;
  }
  dispose(old);
}

function route(node, audible) {
  node.connect(graph.analysis);
  node.connect(graph.recording);
  if (audible) node.connect(graph.output);
}

export async function loadFile(file) {
  const ticket = beginRequest();
  let item;
  try {
    if (file.size === 0) throw new Error('The selected audio file is empty.');
    const { context } = audioGraph();
    const userActive = navigator.userActivation?.isActive ?? true;
    const autoplay = context.state === 'running' || userActive;
    if (autoplay) await activate();
    if (ticket !== request) return false;
    const media = new Audio();
    const url = URL.createObjectURL(file);
    item = { kind: 'file', name: file.name, media, url };
    media.preload = 'auto';
    media.src = url;
    item.node = graph.context.createMediaElementSource(media);
    const cancellation = new Promise((_, reject) => {
      pendingFile = () => reject(new DOMException('Source replaced', 'AbortError'));
    });
    const failure = new Promise((_, reject) => {
      const fail = () => reject(new Error('This browser could not decode the selected audio file.'));
      media.addEventListener('error', fail, { once: true });
    });
    if (autoplay) {
      await Promise.race([media.play(), failure, cancellation]);
    } else if (media.readyState < HTMLMediaElement.HAVE_METADATA) {
      const metadata = new Promise(resolve => media.addEventListener('loadedmetadata', resolve, { once: true }));
      await Promise.race([metadata, failure, cancellation]);
    }
    if (ticket !== request) {
      dispose(item);
      return false;
    }
    media.loop = repeatFile;
    route(item.node, true);
    select(item);
  } catch (error) {
    dispose(item);
    if (ticket === request) throw error;
    return false;
  } finally {
    if (ticket === request) pendingFile = undefined;
  }
}

function startBuffer(item) {
  const node = graph.context.createBufferSource();
  node.buffer = item.buffer;
  node.loop = true;
  route(node, true);
  node.start(0, item.offset);
  item.started = graph.context.currentTime;
  item.voice = node;
}

export async function prepareLoop() {
  const ticket = beginRequest();
  try {
    const rate = await activate();
    return ticket === request ? [ticket, rate] : false;
  } catch (error) {
    if (ticket === request) throw error;
    return false;
  }
}

export async function playLoop(ticket, name, kind, pcm) {
  if (ticket !== request) return false;
  const buffer = graph.context.createBuffer(1, pcm.length, graph.context.sampleRate);
  buffer.copyToChannel(pcm, 0);
  const item = { kind, name, buffer, offset: 0 };
  startBuffer(item);
  select(item);
}

export async function capture(display) {
  const kind = display ? 'display' : 'microphone';
  const ticket = beginRequest();
  const media = navigator.mediaDevices;
  if (!media || (display ? !media.getDisplayMedia : !media.getUserMedia)) {
    if (display) throw new Error('Display capture is unavailable in this browser.');
    if (!globalThis.isSecureContext) throw new Error('Microphone capture requires a secure browser context. You can still play a local file or the demo.');
    throw new Error('Microphone capture is unavailable in this browser. You can still play a local file or the demo.');
  }
  const pending = display
    ? media.getDisplayMedia({ video: true, audio: true })
    : media.getUserMedia({ audio: { echoCancellation: false, noiseSuppression: false, autoGainControl: false }, video: false });
  const resume = activate();
  let stream;
  try {
    [stream] = await Promise.all([pending, resume]);
    if (ticket !== request) {
      stream.getTracks().forEach(track => track.stop());
      return false;
    }
    const track = stream.getAudioTracks()[0];
    if (!track) throw new Error('The selected display does not provide audio. Enable tab audio in the sharing dialog.');
    const item = {
      kind, stream, name: display ? 'Display audio' : 'Microphone',
      node: graph.context.createMediaStreamSource(stream),
    };
    for (const track of stream.getTracks()) {
      track.addEventListener('ended', () => {
        if (source === item) select(undefined);
      }, { once: true });
    }
    route(item.node, false);
    select(item);
  } catch (error) {
    if (stream) stream.getTracks().forEach(track => track.stop());
    else pending.then(value => value.getTracks().forEach(track => track.stop()), () => {});
    if (ticket !== request) return false;
    if (error.name === 'NotAllowedError' || error.name === 'PermissionDeniedError') {
      throw new Error(display ? 'Display sharing was canceled or denied.' : 'Microphone access was denied. You can still play a local file or the demo.');
    }
    if (!display && error.name === 'NotFoundError') {
      throw new Error('No microphone was found. Connect a microphone, play a local file, or start the demo.');
    }
    throw error;
  }
}

export function stop() {
  beginRequest();
  select(undefined);
}

function position(item) {
  if (item.kind === 'file') return item.media.currentTime;
  if (item.buffer) {
    const elapsed = item.voice ? graph.context.currentTime - item.started : 0;
    return (elapsed + item.offset) % item.buffer.duration;
  }
  return 0;
}

function pauseBuffer(item) {
  item.offset = position(item);
  item.voice.stop();
  item.voice.disconnect();
  item.voice = undefined;
}

export async function toggle() {
  const item = source;
  if (!item) return;
  if (item.kind === 'file') {
    if (playing(item)) item.media.pause();
    else {
      await activate();
      if (source !== item) return;
      if (item.media.ended) item.media.currentTime = 0;
      await item.media.play();
    }
  } else if (item.buffer) {
    if (item.voice) pauseBuffer(item);
    else {
      await activate();
      if (source === item && !item.voice) startBuffer(item);
    }
  } else {
    stop();
  }
}

export function seek(seconds) {
  const item = source;
  if (!item || !Number.isFinite(seconds)) return;
  if (item.kind === 'file' && Number.isFinite(item.media.duration)) {
    item.media.currentTime = Math.max(0, Math.min(item.media.duration, seconds));
  } else if (item.buffer) {
    const playing = Boolean(item.voice);
    if (playing) pauseBuffer(item);
    item.offset = Math.max(0, Math.min(item.buffer.duration - 0.001, seconds));
    if (playing) startBuffer(item);
  }
}

export function volume(level) {
  if (Number.isFinite(level)) {
    outputLevel = Math.max(0, Math.min(1, level));
    if (graph) graph.output.gain.setTargetAtTime(outputLevel, graph.context.currentTime, 0.02);
  }
}

export function setFileRepeat(enabled) {
  repeatFile = enabled;
  if (source?.media) source.media.loop = enabled;
}

function playing(item) {
  if (item.kind === 'file') return !item.media.paused && !item.media.ended;
  return !item.buffer || Boolean(item.voice);
}

export function state() {
  const item = source;
  if (!item) return ['silent', 'Silent preview', false, 0, 0, false];
  const duration = item.kind === 'file' ? item.media.duration : (item.buffer?.duration ?? 0);
  return [item.kind, item.name, playing(item), position(item), Number.isFinite(duration) ? duration : 0, Boolean(item.media?.ended)];
}

export function analyserSamples(buffer) {
  if (!source || !playing(source)) return 0;
  if (graph.analysis.fftSize !== buffer.length) graph.analysis.fftSize = buffer.length;
  graph.analysis.getFloatTimeDomainData(buffer);
  return graph.context.sampleRate;
}

export function recordingStream() {
  return source && playing(source) ? graph?.recording.stream ?? null : null;
}

globalThis.addEventListener('pagehide', stop);
async function installWorklet(active) {
  if (!active.context.audioWorklet || !globalThis.AudioWorkletNode) return;
  try {
    await active.context.audioWorklet.addModule('/pcm-worklet.js');
    const node = new AudioWorkletNode(active.context, 'resonance-pcm', {
      numberOfInputs: 1, numberOfOutputs: 1, outputChannelCount: [1],
      channelCount: 2, channelCountMode: 'clamped-max',
    });
    const silent = active.context.createGain();
    silent.gain.value = 0;
    active.analysis.connect(node);
    node.connect(silent).connect(active.context.destination);
    active.worklet = { node, silent, queue: [], skipped: 0, dropped: 0, latency: 0 };
    node.port.onmessage = ({ data }) => {
      const pcm = active.worklet;
      if (!pcm) return;
      if (pcm.queue.length >= 4) {
        const old = pcm.queue.shift().buffer;
        node.port.postMessage(old, [old]);
        pcm.skipped++;
      }
      pcm.queue.push(data);
    };
    node.onprocessorerror = () => {
      active.analysis.disconnect(node);
      node.disconnect();
      silent.disconnect();
      node.port.close();
      active.worklet = undefined;
    };
  } catch {
    // The analyser remains connected to the input.
  }
}

export function sourceRevision() {
  return revision;
}

export function sampleStatus() {
  if (!source || !playing(source)) return 0;
  return graph.context.sampleRate * (graph.worklet ? 1 : -1);
}

export function workletSamples(output) {
  const pcm = graph?.worklet;
  const item = pcm?.queue.shift();
  if (!item) return false;
  output.set(new Float32Array(item.buffer));
  pcm.node.port.postMessage(item.buffer, [item.buffer]);
  pcm.dropped = item.dropped;
  pcm.latency = Math.max(0, graph.context.currentTime - item.end / graph.context.sampleRate) * 1000;
  return true;
}

export function sampleMetrics() {
  const pcm = graph?.worklet;
  return pcm ? [pcm.latency, pcm.dropped + pcm.skipped] : [0, 0];
}
