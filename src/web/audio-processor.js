class AetherProcessor extends AudioWorkletProcessor {
  constructor(options) {
    super()
    const { exports } = new WebAssembly.Instance(options.processorOptions.module)
    this.engine = exports
    exports.aether_start(sampleRate)
    this.outputAddress = exports.aether_render(0)
    this.jsonAddress = exports.aether_json()
    this.bindMemory()
    this.port.onmessage = ({ data }) => {
      this.bindMemory()
      if (data.length <= this.json.length) {
        this.json.set(data)
        exports.aether_command(data.length)
        this.bindMemory()
      }
    }
    this.port.postMessage('ready')
  }

  bindMemory() {
    const buffer = this.engine.memory.buffer
    if (this.buffer === buffer) return
    this.buffer = buffer
    this.json = new Uint8Array(buffer, this.jsonAddress, 16 * 1024)
    this.stereo = new Float32Array(buffer, this.outputAddress, 2 * 512)
  }

  process(_inputs, outputs) {
    const [left, right] = outputs[0]
    if (!left || !right) return true
    for (let offset = 0; offset < left.length; offset += 512) {
      const frames = Math.min(512, left.length - offset)
      this.engine.aether_render(frames)
      for (let i = 0; i < frames; ++i) {
        left[offset + i] = this.stereo[2 * i]
        right[offset + i] = this.stereo[2 * i + 1]
      }
    }
    return true
  }
}

registerProcessor('aether-synth', AetherProcessor)
