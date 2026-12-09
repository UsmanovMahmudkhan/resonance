class PcmBatcher extends AudioWorkletProcessor {
  constructor() {
    super();
    this.pool = Array.from({ length: 5 }, () => new Float32Array(1024));
    this.buffer = this.pool.pop();
    this.offset = 0;
    this.dropped = 0;
    this.port.onmessage = ({ data }) => {
      if (data instanceof ArrayBuffer && data.byteLength === 4096) {
        this.pool.push(new Float32Array(data));
      }
    };
  }

  process(inputs) {
    const channels = inputs[0];
    const frames = channels?.[0]?.length ?? 0;
    if (!frames) return true;
    for (let i = 0; i < frames; i++) {
      if (!this.buffer && this.offset === 0) this.buffer = this.pool.pop();
      if (this.buffer) {
        let sum = 0;
        for (const channel of channels) sum += channel[i];
        this.buffer[this.offset] = sum / channels.length;
      }
      if (++this.offset === 1024) {
        if (this.buffer) {
          const payload = this.buffer.buffer;
          this.port.postMessage({ buffer: payload, end: currentFrame + i + 1, dropped: this.dropped }, [payload]);
          this.buffer = undefined;
        } else {
          this.dropped++;
        }
        this.offset = 0;
      }
    }
    return true;
  }
}

registerProcessor('resonance-pcm', PcmBatcher);
