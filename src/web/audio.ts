import type { Preset } from '../model'

type SynthModule = { module: WebAssembly.Module; presets: Preset[] }
type PresetExports = {
  memory: WebAssembly.Memory
  aether_json: () => number
  aether_presets: () => number
}

let loading: Promise<SynthModule> | undefined

async function load(): Promise<SynthModule> {
  const response = await fetch(new URL('../../target/web/wasm32-unknown-unknown/release/aether_engine.wasm', import.meta.url))
  if (!response.ok) throw new Error('No se pudo cargar el motor del sintetizador.')
  const module = await WebAssembly.compile(await response.arrayBuffer())
  const { exports } = new WebAssembly.Instance(module)
  const engine = exports as unknown as PresetExports
  const length = engine.aether_presets()
  if (!length) throw new Error('No se pudieron leer los presets del sintetizador.')
  const json = new Uint8Array(engine.memory.buffer, engine.aether_json(), length)
  return { module, presets: JSON.parse(new TextDecoder().decode(json)) as Preset[] }
}

export function loadSynth() {
  loading ??= load().catch(error => { loading = undefined; throw error })
  return loading
}

export type AudioSession = {
  context: AudioContext
  node: AudioWorkletNode
  gain: GainNode
  analyser: AnalyserNode
}

const encoder = new TextEncoder()

export function command(session: AudioSession | null, kind: string, fields: Record<string, unknown> = {}) {
  if (!session) return
  const bytes = encoder.encode(JSON.stringify({ kind, ...fields }))
  session.node.port.postMessage(bytes, [bytes.buffer])
}

export async function openAudio(module: WebAssembly.Module, failed: (error: Error) => void): Promise<AudioSession> {
  const context = new AudioContext({ latencyHint: 'interactive', sampleRate: 48_000 })
  try {
    if (!context.audioWorklet) throw new Error('Este navegador no ofrece audio de baja latencia en esta página.')
    await Promise.all([
      context.resume(),
      context.audioWorklet.addModule(new URL('./audio-processor.js', import.meta.url).href),
    ])
    const node = new AudioWorkletNode(context, 'aether-synth', {
      numberOfInputs: 0, numberOfOutputs: 1, outputChannelCount: [2], processorOptions: { module },
    })
    const gain = context.createGain()
    const analyser = context.createAnalyser()
    analyser.fftSize = 512
    gain.gain.value = 0
    await new Promise<void>((resolve, reject) => {
      const error = new Error('El motor de audio del navegador dejó de responder.')
      const timer = window.setTimeout(() => reject(error), 5000)
      node.addEventListener('processorerror', () => {
        window.clearTimeout(timer)
        reject(error)
        failed(error)
      }, { once: true })
      node.port.onmessage = ({ data }) => {
        if (data !== 'ready') return
        window.clearTimeout(timer)
        node.port.onmessage = null
        resolve()
      }
      node.connect(gain).connect(analyser).connect(context.destination)
    })
    return { context, node, gain, analyser }
  } catch (error) {
    await context.close()
    throw error
  }
}
