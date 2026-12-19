import { useEffect, useRef, useState } from 'react'
import { noteName } from './model'

const bindings = [
  ['KeyA', 'A', 0], ['KeyW', 'W', 1], ['KeyS', 'S', 2], ['KeyE', 'E', 3], ['KeyD', 'D', 4],
  ['KeyF', 'F', 5], ['KeyT', 'T', 6], ['KeyG', 'G', 7], ['KeyY', 'Y', 8], ['KeyH', 'H', 9],
  ['KeyU', 'U', 10], ['KeyJ', 'J', 11], ['KeyK', 'K', 12], ['KeyO', 'O', 13], ['KeyL', 'L', 14],
  ['KeyP', 'P', 15], ['Semicolon', 'Ñ / ;', 16], ['Quote', '´ / ’', 17], ['BracketRight', ']', 18],
] as const
const byCode = new Map<string, number>(bindings.map(([code,, semitone]) => [code, semitone]))
const byCharacter: Readonly<Record<string, string>> = {
  'ñ': 'Semicolon', ';': 'Semicolon', '´': 'Quote', "'": 'Quote',
  ']': 'BracketRight', '+': 'BracketRight', ' ': 'Space', spacebar: 'Space',
}
function musicalCode(event: KeyboardEvent) {
  const character = event.key.toLowerCase()
  const fallback = byCharacter[character] ?? (/^[a-z]$/.test(character) ? `Key${character.toUpperCase()}` : '')
  return event.code && event.code !== 'Unidentified' && event.code !== 'Process'
    ? event.code : fallback
}
const scales = {
  chromatic: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
  minor: [0, 2, 3, 5, 7, 8, 10],
  major: [0, 2, 4, 5, 7, 9, 11],
  dorian: [0, 2, 3, 5, 7, 9, 10],
  pentatonic: [0, 3, 5, 7, 10],
} as const
type Scale = keyof typeof scales
type Send = (kind: string, fields?: Record<string, unknown>) => Promise<void>

export function Keyboard({ send, locked, inputReset, toggleTransport }: {
  send: Send; locked: boolean; inputReset: number; toggleTransport?: () => void
}) {
  const [octave, setOctave] = useState(4)
  const [velocity, setVelocity] = useState(.78)
  const [scale, setScale] = useState<Scale>('chromatic')
  const [root, setRoot] = useState(0)
  const [chord, setChord] = useState(false)
  const [sustainKey, setSustainKey] = useState('KeyC')
  const [learn, setLearn] = useState(false)
  const [sustain, setSustain] = useState(false)
  const [bend, setBend] = useState(0)
  const [active, setActive] = useState<number[]>([])
  const pressed = useRef(new Map<string, {id: number; note: number}[]>())
  const nextId = useRef(1)
  const pedalInputs = useRef({ key: false, latch: false })
  const base = (octave + 1) * 12
  const controls = useRef({ octave, velocity, scale, root, chord, sustainKey, learn, locked, send, toggleTransport })
  controls.current = { octave, velocity, scale, root, chord, sustainKey, learn, locked, send, toggleTransport }

  function publish() { setActive([...pressed.current.values()].flat().map(hit => hit.note)) }
  function start(key: string, physical: number) {
    const current = controls.current
    if (current.locked || pressed.current.has(key)) return
    const degrees: readonly number[] = scales[current.scale]
    const source = 12 * (current.octave + 1) + physical
    let note = source
    while (!degrees.includes((note - current.root + 120) % 12)) note++
    if (note > 127) return
    const pitches = [note]
    if (current.chord) {
      const quality = current.scale === 'chromatic' ? [3, 7]
        : degrees.map(interval => (interval + current.root - note + 132) % 12).sort((a, b) => a - b).filter(interval => interval > 0).filter((_, index) => index === 1 || index === 3)
      pitches.push(...quality.map(interval => Math.min(127, note + interval)))
    }
    const hits = [...new Set(pitches)].map(pitch => ({ id: nextId.current++ % 65535, note: pitch }))
    pressed.current.set(key, hits)
    for (const hit of hits) void current.send('note_on', { ...hit, velocity: current.velocity })
    publish()
  }
  function stop(key: string) {
    const hits = pressed.current.get(key)
    if (!hits) return
    for (const { id } of hits) void controls.current.send('note_off', { id })
    pressed.current.delete(key)
    publish()
  }
  function pedal(source: 'key' | 'latch', pressed: boolean) {
    const inputs = pedalInputs.current
    const wasDown = inputs.key || inputs.latch
    inputs[source] = pressed
    const down = inputs.key || inputs.latch
    if (wasDown === down) return
    setSustain(down)
    void controls.current.send('sustain', { down })
  }
  function togglePedal() {
    if (pedalInputs.current.key || pedalInputs.current.latch) {
      pedal('key', false)
      pedal('latch', false)
    } else {
      pedal('latch', true)
    }
  }
  function clearInput() {
    pressed.current.clear()
    setActive([])
    setBend(0)
    setSustain(false)
    pedalInputs.current = { key: false, latch: false }
  }
  function release() {
    clearInput()
    void controls.current.send('release_input')
  }
  useEffect(() => {
    function down(event: KeyboardEvent) {
      const target = event.target
      if (event.metaKey || event.ctrlKey || event.altKey) return
      const code = musicalCode(event)
      if (controls.current.learn) {
        event.preventDefault()
        if (event.repeat) return
        if (event.key !== 'Escape') {
          if (!code || ['Space', 'KeyZ', 'KeyX'].includes(code)) return
          pedal('key', false)
          setSustainKey(code)
        }
        setLearn(false)
        return
      }
      const editingText = target instanceof HTMLInputElement && !['range', 'checkbox'].includes(target.type)
      if (editingText || (target instanceof HTMLElement && (/^(SELECT|TEXTAREA)$/.test(target.tagName) || target.isContentEditable))) return
      if (controls.current.locked) return
      if (code === 'Space') {
        if (!controls.current.toggleTransport) return
        event.preventDefault()
        event.stopPropagation()
        if (!event.repeat) controls.current.toggleTransport()
        return
      }
      if (event.repeat) return
      if (code === 'KeyZ' || code === 'KeyX') {
        setOctave(value => Math.min(8, Math.max(0, value + (code === 'KeyX' ? 1 : -1))))
      } else if (code === controls.current.sustainKey) {
        event.preventDefault()
        pedal('key', true)
      } else {
        const note = byCode.get(code)
        if (note !== undefined) {
          event.preventDefault()
          start(code, note)
        }
      }
    }
    function up(event: KeyboardEvent) {
      const code = musicalCode(event)
      if (code === controls.current.sustainKey) pedal('key', false)
      stop(code)
    }
    window.addEventListener('keydown', down, true)
    window.addEventListener('keyup', up, true)
    window.addEventListener('blur', release)
    return () => {
      window.removeEventListener('keydown', down, true)
      window.removeEventListener('keyup', up, true)
      window.removeEventListener('blur', release)
    }
  }, [])
  useEffect(() => { if (locked) release() }, [locked])
  useEffect(() => { clearInput() }, [inputReset])

  const keys = Array.from({ length: 25 }, (_, offset) => offset)
  const whiteKeys = keys.filter(offset => [0, 2, 4, 5, 7, 9, 11].includes(offset % 12))
  return <section className="keyboard panel" aria-label="Teclado musical">
    <div className="panel-head piano-head">
      <h2>Teclado</h2>
      <div className="piano-options">
        <div className="octaves"><button aria-label="Bajar octava" onClick={() => setOctave(Math.max(0, octave - 1))}>−</button><output>{noteName(base)}</output><button aria-label="Subir octava" onClick={() => setOctave(Math.min(8, octave + 1))}>+</button></div>
        <label>Velocity <input type="range" min=".05" max="1" step=".01" value={velocity} onChange={event => setVelocity(+event.target.value)}/></label>
        <label>Escala <select value={scale} onChange={event => setScale(event.target.value as Scale)}><option value="chromatic">Cromática</option><option value="minor">Menor</option><option value="major">Mayor</option><option value="dorian">Dórica</option><option value="pentatonic">Pentatónica</option></select></label>
        <select aria-label="Tónica" value={root} onChange={event => setRoot(+event.target.value)}>{Array.from({ length: 12 }, (_, i) => <option key={i} value={i}>{noteName(i + 60).slice(0, -1)}</option>)}</select>
        <button className={chord ? 'on' : ''} aria-pressed={chord} onClick={() => setChord(!chord)}>Acordes</button>
        <button className={learn ? 'on' : ''} onClick={() => setLearn(!learn)} title="Cambiar la tecla del pedal. Espacio controla el transporte.">{learn ? 'Pulsa una tecla' : `Sustain · ${sustainKey.replace(/^Key/, '')}`}</button>
      </div>
    </div>
    <div className="keybed">
      <div className="wheels">
        <label>Pitch<input aria-label="Pitch bend" type="range" min="-2" max="2" step=".02" value={bend} onChange={event => {
          const semitones = +event.target.value
          setBend(semitones)
          void send('bend', { semitones })
        }} onPointerUp={() => { setBend(0); void send('bend', { semitones: 0 }) }} onPointerCancel={() => { setBend(0); void send('bend', { semitones: 0 }) }}/></label>
        <button className={sustain ? 'on' : ''} onClick={togglePedal} aria-pressed={sustain} title={sustain ? 'Soltar el pedal de sustain' : 'Fijar el pedal de sustain'}>Pedal</button>
      </div>
      <div className="keys">
        {keys.map(offset => {
          const white = whiteKeys.includes(offset)
          const column = whiteKeys.filter(key => key < offset).length
          const left = 100 * (white ? column : column - .31) / whiteKeys.length
          const label = bindings.find(binding => binding[2] === offset)?.[1]
          const code = `piano${offset}`
          return <button key={offset} className={`key ${white ? 'white' : 'black'} ${active.includes(base + offset) ? 'pressed' : ''}`}
            aria-label={base + offset <= 127 ? noteName(base + offset) : 'Fuera de rango'} disabled={locked || base + offset > 127}
            style={{ left: `${left}%`, width: `${100 * (white ? 1 : .62) / whiteKeys.length}%` }}
            onPointerDown={event => { event.currentTarget.setPointerCapture(event.pointerId); start(code, offset) }}
            onLostPointerCapture={() => stop(code)} onPointerUp={() => stop(code)} onPointerCancel={() => stop(code)}
            onKeyDown={event => { if (event.key === 'Enter') { event.preventDefault(); start(code, offset) } }}
            onKeyUp={event => { if (event.key === 'Enter') { event.preventDefault(); stop(code) } }}>
              {label && <kbd>{label}</kbd>}{offset % 12 === 0 && <small>{noteName(base + offset)}</small>}
            </button>
        })}
      </div>
    </div>
  </section>
}
