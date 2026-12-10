import { recordingStream } from '/audio.js';
import { download } from '/studio-interop.js';

const LIMIT_MS = 120_000;
const LIMIT_BYTES = 128 * 1024 * 1024;
const formats = {
  webm: ['video/webm;codecs=vp9,opus', 'video/webm;codecs=vp8,opus', 'video/webm'],
  mp4: ['video/mp4;codecs=avc1.42E01E,mp4a.40.2', 'video/mp4'],
};
const profiles = {
  compact: { fps: 24, bitrate: 2_000_000 },
  studio: { fps: 30, bitrate: 6_000_000 },
  high: { fps: 60, bitrate: 12_000_000 },
};

let session;
let outcome = '';

function canvas() {
  return document.querySelector('#visual-gpu:not([hidden]), #visual:not([hidden])');
}

function supported(format) {
  if (!globalThis.MediaRecorder) return [];
  return formats[format].filter(type => MediaRecorder.isTypeSupported(type));
}

export function capabilities() {
  const source = canvas();
  const recordable = source && typeof source.captureStream === 'function';
  return [
    Boolean(source && source.toBlob),
    Boolean(recordable && supported('webm').length),
    Boolean(recordable && supported('mp4').length),
    Boolean(navigator.mediaDevices?.getDisplayMedia),
  ];
}

export async function screenshot() {
  const source = canvas();
  if (!source?.toBlob) throw new Error('PNG capture is unavailable.');
  const image = await new Promise((resolve, reject) => {
    requestAnimationFrame(() => {
      if (!source.isConnected || source.hidden) {
        reject(new Error('Rendering changed before capture. Try again.'));
        return;
      }
      try { source.toBlob(resolve, 'image/png'); } catch (error) { reject(error); }
    });
  });
  if (!image || image.size < 64) throw new Error('The canvas could not export a PNG.');
  download('resonance-frame.png', image, 'image/png');
}

export async function record(format, profile, includeAudio) {
  if (session) throw new Error('A recording is already in progress.');
  const source = canvas();
  if (typeof source?.captureStream !== 'function') throw new Error('Canvas recording is unavailable.');
  const types = format === 'auto' ? [...supported('webm'), ...supported('mp4')] : supported(format);
  if (!types.length) throw new Error('This browser has no supported encoder for the selected format.');
  const audio = includeAudio ? recordingStream()?.getAudioTracks().filter(track => track.readyState === 'live') : [];
  if (includeAudio && !audio?.length) throw new Error('Start an audio source before recording with audio.');
  const config = profiles[profile] ?? profiles.studio;
  const video = source.captureStream(config.fps).getVideoTracks();
  if (!video.length) throw new Error('The active renderer did not provide a video track.');
  const stream = new MediaStream([...video, ...audio]);
  let recorder;
  try {
    for (const mimeType of types) {
      try {
        recorder = new MediaRecorder(stream, { mimeType, videoBitsPerSecond: config.bitrate });
        break;
      } catch {}
    }
    if (!recorder) throw new Error('The browser could not initialize a video encoder.');
    const recording = {
      recorder, video, source, dimensions: [source.width, source.height], parts: [], bytes: 0, start: performance.now(), timer: null, reason: '',
    };
    recorder.ondataavailable = ({ data }) => {
      if (!data.size) return;
      if (recording.bytes + data.size > LIMIT_BYTES) {
        stopRecording('Recording reached its 128 MiB memory limit.');
        return;
      }
      recording.parts.push(data);
      recording.bytes += data.size;
    };
    recorder.onerror = () => stopRecording('The browser interrupted recording.');
    recorder.onstop = () => finish(recording);
    for (const track of video) track.addEventListener('ended', () => stopRecording('Canvas capture ended.'), { once: true });
    recorder.start(500);
    session = recording;
    recording.timer = setTimeout(() => stopRecording('Recording reached the two-minute limit.'), LIMIT_MS);
    outcome = '';
  } catch (error) {
    video.forEach(track => track.stop());
    throw error;
  }
}

export function stopRecording(reason = '') {
  const current = session;
  if (!current) return;
  if (reason && !current.reason) current.reason = reason;
  if (current.recorder.state !== 'inactive') current.recorder.stop();
}

function finish(current) {
  if (session !== current) return;
  session = undefined;
  clearTimeout(current.timer);
  current.video.forEach(track => track.stop());
  const type = current.recorder.mimeType || current.parts[0]?.type || '';
  const extension = type.startsWith('video/mp4') ? 'mp4' : type.startsWith('video/webm') ? 'webm' : '';
  if (current.bytes && extension) {
    download('resonance-capture.' + extension, new Blob(current.parts, { type }), type);
    outcome = current.reason || 'Recording exported.';
  } else {
    outcome = current.reason || 'The encoder did not return video.';
  }
  current.parts.length = 0;
}

export function recordingDimensions() {
  return session?.dimensions;
}

export function recordingState() {
  const current = session;
  if (current && (!current.source.isConnected || current.source.hidden)) {
    stopRecording('Recording ended because the renderer changed.');
  } else if (current && (current.source.width !== current.dimensions[0] || current.source.height !== current.dimensions[1])) {
    stopRecording('Recording ended because the canvas size changed.');
  }
  const message = outcome;
  outcome = '';
  return [
    Boolean(current),
    current ? (performance.now() - current.start) / 1000 : 0,
    current?.recorder.mimeType ?? '',
    message,
  ];
}

globalThis.addEventListener('pagehide', () => {
  if (!session) return;
  session.video.forEach(track => track.stop());
  stopRecording();
});
