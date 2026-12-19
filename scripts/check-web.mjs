import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'

const assets = new URL('../dist-web/assets/', import.meta.url)
const binaries = readdirSync(assets).filter(name => name.endsWith('.wasm'))
assert.equal(binaries.length, 1)
const wasm = readFileSync(new URL(binaries[0], assets))
const { instance: { exports: engine } } = await WebAssembly.instantiate(wasm)
const length = engine.aether_presets()
const json = new Uint8Array(engine.memory.buffer, engine.aether_json(), length)
const presets = JSON.parse(new TextDecoder().decode(json))
assert.equal(presets.length, 15)
assert.equal(new Set(presets.map(preset => preset.name)).size, presets.length)

engine.aether_start(48_000)
const encoder = new TextEncoder()

function send(message) {
  const bytes = encoder.encode(JSON.stringify(message))
  new Uint8Array(engine.memory.buffer, engine.aether_json(), bytes.length).set(bytes)
  engine.aether_command(bytes.length)
}

function peak(blocks = 1) {
  let value = 0
  for (let i = 0; i < blocks; i++) {
    const address = engine.aether_render(128)
    const samples = new Float32Array(engine.memory.buffer, address, 256)
    for (const sample of samples) {
      assert.ok(Number.isFinite(sample) && Math.abs(sample) <= .961)
      value = Math.max(value, Math.abs(sample))
    }
  }
  return value
}

assert.equal(peak(), 0)
for (const preset of presets) {
  send({ kind: 'patch', track: 8, patch: preset.patch })
  send({ kind: 'note_on', note: 60, velocity: .8, id: 1 })
  assert.ok(peak(192) > .001, `Sin señal para ${preset.name}`)
  send({ kind: 'sustain', down: true })
  send({ kind: 'note_off', id: 1 })
  assert.ok(peak(16) > .001, `Sustain sin señal para ${preset.name}`)
  send({ kind: 'panic' })
  assert.equal(peak(4), 0, `Panic dejó señal para ${preset.name}`)
}

const quick = { ...presets[0].patch, bypass: true, values: presets[0].patch.values.slice() }
quick.values[4] = .002
quick.values[7] = .004
send({ kind: 'patch', track: 8, patch: quick })
send({ kind: 'note_on', note: 60, velocity: .8, id: 2 })
send({ kind: 'note_off', id: 2 })
assert.ok(peak(8) > .01, 'La pulsación breve debe sonar')
peak(256)
assert.equal(peak(8), 0, 'La pulsación breve debe apagarse')
console.log(`Motor web verificado con los ${presets.length} presets, sustain, notas breves y Panic`)
