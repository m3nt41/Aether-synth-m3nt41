import { useEffect, useRef, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { Keyboard } from '../keyboard'
import { LIVE, parameters } from '../model'
import type { Patch, Preset } from '../model'
import { SoundControls, Switch } from '../sound-controls'
import { Envelope, Meter, Signal } from '../visuals'
import { command, loadSynth, openAudio } from './audio'
import type { AudioSession } from './audio'
import '../styles.css'
import './web.css'

function Demo() {
  const [synth, setSynth] = useState<Awaited<ReturnType<typeof loadSynth>>>()
  const [preset, setPreset] = useState<Preset>()
  const [patch, setPatch] = useState<Patch>()
  const [query, setQuery] = useState('')
  const [session, setSession] = useState<AudioSession | null>(null)
  const [starting, setStarting] = useState(false)
  const [volume, setVolume] = useState(.65)
  const [fft, setFft] = useState(false)
  const [signal, setSignal] = useState<{ wave: number[]; peak: number } | null>(null)
  const [reset, setReset] = useState(0)
  const [retry, setRetry] = useState(0)
  const [error, setError] = useState('')
  const stage = useRef<HTMLElement>(null)
  const audio = useRef<AudioSession | null>(null)
  const sound = useRef({ patch, volume })
  sound.current = { patch, volume }

  useEffect(() => {
    let alive = true
    loadSynth().then(found => {
      if (!alive) return
      setSynth(found)
      setPreset(found.presets[0])
      setPatch(found.presets[0].patch)
    }).catch(error => { if (alive) setError(String(error.message)) })
    return () => { alive = false }
  }, [retry])

  useEffect(() => {
    if (!session) return
    const samples = new Float32Array(session.analyser.fftSize)
    const interval = window.setInterval(() => {
      session.analyser.getFloatTimeDomainData(samples)
      let peak = 0
      for (const sample of samples) peak = Math.max(peak, Math.abs(sample))
      setSignal({ wave: Array.from(samples), peak })
    }, 50)
    return () => window.clearInterval(interval)
  }, [session])

  useEffect(() => () => { void audio.current?.context.close() }, [])

  function audioFailed(error: Error) {
    setError(error.message)
    if (audio.current) void audio.current.context.close()
    audio.current = null
    setSession(null)
    setSignal(null)
    setReset(value => value + 1)
  }

  async function activate() {
    if (!synth || starting || audio.current) return
    setStarting(true)
    setError('')
    try {
      const started = await openAudio(synth.module, audioFailed)
      audio.current = started
      command(started, 'patch', { track: LIVE, patch: sound.current.patch })
      started.gain.gain.setTargetAtTime(sound.current.volume, started.context.currentTime, .015)
      setSession(started)
      stage.current?.focus({ preventScroll: true })
    } catch (error) {
      audioFailed(error instanceof Error ? error : new Error(String(error)))
    } finally { setStarting(false) }
  }

  async function send(kind: string, fields: Record<string, unknown> = {}) {
    command(audio.current, kind, fields)
  }

  function changeParam(index: number, value: number) {
    if (!patch) return
    const values = patch.values.slice()
    values[index] = value
    setPatch({ ...patch, values })
    void send('param', { track: LIVE, param: parameters[index].key, value })
  }

  function applyPatch(next: Patch) {
    setPatch(next)
    void send('patch', { track: LIVE, patch: next })
  }

  function changePatch<K extends keyof Patch>(key: K, value: Patch[K]) {
    if (patch) applyPatch({ ...patch, [key]: value })
  }

  function changeVolume(value: number) {
    setVolume(value)
    if (audio.current) audio.current.gain.gain.setTargetAtTime(value, audio.current.context.currentTime, .015)
  }

  const visible = synth?.presets.filter(item => item.name.toLowerCase().includes(query.toLowerCase())) ?? []

  return <main ref={stage} tabIndex={-1} className="instrument web-demo">
    <header className="topbar">
      <div className="wordmark"><span className="brand-mark" aria-hidden="true"><i/><i/><i/></span><div><h1>AETHER <span>SYNTH</span></h1><p>m3nt41</p></div></div>
      <div className="web-actions">
        {session ? <span className="engine-strip" role="status"><i className="led ready"/> Audio activo</span> :
          <button className="primary" disabled={starting || (!synth && !error)} onClick={() => {
            if (synth) void activate()
            else { setError(''); setRetry(value => value + 1) }
          }}>{starting ? 'Activando sonido…' : synth ? 'Activar sonido' : error ? 'Volver a cargar' : 'Cargando motor…'}</button>}
        <button className="panic" disabled={!session} onClick={() => { void send('panic'); setReset(value => value + 1) }} title="Silenciar de inmediato">PANIC</button>
      </div>
    </header>

    {error && <p role="alert" className="notification">{error}</p>}

    <div className="workbench">
      <aside className="presets panel">
        <div className="panel-head"><h2>Presets</h2></div>
        <div className="preset-filters"><input aria-label="Buscar presets" placeholder="Buscar sonido…" value={query} onChange={event => setQuery(event.target.value)}/></div>
        <div className="preset-list">
          {visible.map(item => <button key={item.name} aria-pressed={preset === item} className={preset === item ? 'chosen' : ''}
            onClick={() => { setPreset(item); applyPatch(item.patch) }}><span className="preset-dot"/><span>{item.name}</span></button>)}
          {synth && !visible.length && <p>Sin resultados</p>}
        </div>
      </aside>

      <section className="designer panel">
        <div className="designer-title">
          <div><span className="eyebrow">Demo web</span><h2>{preset?.name ?? 'Instrumento'}</h2><p>{preset?.description}</p></div>
        </div>
        <SoundControls patch={patch} presetBase={preset?.patch} changePatch={changePatch} changeParam={changeParam}/>
      </section>

      <section className="monitor panel">
        <div className="panel-head"><h2>Salida</h2><div className="segmented"><Switch on={!fft} toggle={() => setFft(false)}>Onda</Switch><Switch on={fft} toggle={() => setFft(true)}>FFT</Switch></div></div>
        <div className="signal"><Signal data={signal} fft={fft}/><div className="signal-caption"><span>{fft ? 'Hz' : 'Muestras'}</span><span>{session ? `${(session.context.sampleRate / 1000).toLocaleString('es')} kHz` : '—'}</span></div></div>
        <div className="metering"><div><span>Nivel</span><Meter level={signal?.peak ?? 0}/></div></div>
        <div className="master"><label>Master <input type="range" min="0" max="1" step=".01" value={volume} onChange={event => changeVolume(+event.target.value)}/></label></div>
        {patch && <div className="envelope-view"><span className="eyebrow">ADSR</span><Envelope patch={patch}/></div>}
      </section>
    </div>

    <Keyboard send={send} locked={!session} inputReset={reset}/>

    <footer className="web-footer">
      <p><strong>A S D F G H J</strong> toca notas · <strong>Z / X</strong> cambia de octava · <strong>C</strong> sostiene las notas</p>
      <a href="https://github.com/m3nt41/Aether-synth-m3nt41/releases/latest">Versión para Windows ↗</a>
    </footer>
  </main>
}

createRoot(document.getElementById('root')!).render(<Demo/>)
