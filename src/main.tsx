import { StrictMode, useCallback, useEffect, useRef, useState } from 'react'
import type { CSSProperties, ReactNode } from 'react'
import { createRoot } from 'react-dom/client'
import { invoke } from '@tauri-apps/api/core'
import { open, save } from '@tauri-apps/plugin-dialog'
import { Keyboard } from './keyboard'
import { Envelope, Meter, Signal } from './visuals'
import { LENGTHS, LIVE, WAVES, parameters, send, waveLabels } from './model'
import type { Library, Mode, Note, Param, Patch, Preset, Telemetry, Track } from './model'
import './styles.css'

const projectFilter = [{ name: 'Proyecto AETHER', extensions: ['json'] }]
const wavFilter = [{ name: 'WAV estéreo · 24 bit', extensions: ['wav'] }]
const tabs = ['Síntesis', 'Modulación', 'Efectos'] as const
const meterColor = ['#b194f3', '#7dbad8', '#dc92cb', '#91b9f3', '#a6b3ed', '#baa4ef', '#80d1cd', '#e0a5a0']
type Tab = typeof tabs[number]
type Dialog = 'audio' | 'preset' | 'export' | 'rename' | 'clear' | 'duplicate' | null
type RecordExit = 'finish' | 'stop' | 'panic'

function Knob({ param, value, presetValue, disabled, onChange }: {
  param: Param; value: number; presetValue?: number; disabled: boolean; onChange: (value: number) => void
}) {
  const { logarithmic: log, min, max, step, label, unit } = param
  const drag = useRef<{ y: number; normalized: number } | null>(null)
  const normalized = log ? Math.log(value / min) / Math.log(max / min) : (value - min) / (max - min)
  const percent = Math.max(0, Math.min(1, normalized))
  const angle = -136 + 272 * percent
  const formatted = value.toLocaleString('es-ES', { maximumFractionDigits: unit === 'Hz' && value >= 20 ? 0 : 2 })
  const changed = presetValue !== undefined && Math.abs(value - presetValue) > .000001
  function reset() { if (!disabled && changed && presetValue !== undefined) onChange(presetValue) }
  return <div className="knob" style={{ '--sweep': `${272 * percent}deg` } as CSSProperties}>
    <button type="button" className="knob-reset" aria-label={`Restablecer ${label}`} title="Restablecer al valor del preset" disabled={disabled || !changed} onClick={reset}>↶</button>
    <span className="knob-dial" title="Arrastra para ajustar · doble clic para restablecer" onDoubleClick={reset} onPointerDown={event => {
      if (disabled || event.button !== 0) return
      event.preventDefault()
      event.currentTarget.setPointerCapture(event.pointerId)
      drag.current = { y: event.clientY, normalized: percent }
    }} onPointerMove={event => {
      if (disabled || !drag.current) return
      const speed = event.shiftKey ? 650 : 135
      const next = Math.min(1, Math.max(0, drag.current.normalized + (drag.current.y - event.clientY) / speed))
      const raw = log ? min * Math.pow(max / min, next) : min + next * (max - min)
      onChange(Math.min(max, Math.max(min, +(Math.round(raw / step) * step).toFixed(4))))
    }} onLostPointerCapture={() => { drag.current = null }}><i style={{ transform: `rotate(${angle}deg)` }} /></span>
    <span>{label}</span>
    <output>{formatted}{unit}</output>
    <input type="range" disabled={disabled} aria-label={label} aria-valuetext={`${formatted}${unit}`} min={log ? 0 : min} max={log ? 1000 : max}
      step={log ? 1 : step} value={log ? 1000 * percent : value}
      onChange={event => {
        const position = +event.target.value
        onChange(log ? +(min * Math.pow(max / min, position / 1000)).toFixed(4) : position)
      }} />
  </div>
}

function Switch({ children, on, disabled, toggle }: { children: ReactNode; on: boolean; disabled?: boolean; toggle: () => void }) {
  return <button type="button" className={`switch ${on ? 'on' : ''}`} aria-pressed={on} disabled={disabled} onClick={toggle}>{children}</button>
}

function Tempo({ bpm, disabled, onChange }: { bpm: number; disabled: boolean; onChange: (bpm: number) => void }) {
  const label = useRef<HTMLLabelElement>(null)
  const requested = useRef<number | null>(null)
  const timeout = useRef(0)
  const [preview, setPreview] = useState<number | null>(null)
  const [draft, setDraft] = useState<string | null>(null)
  useEffect(() => {
    if (requested.current === bpm) {
      requested.current = null
      setPreview(null)
    }
  }, [bpm])
  useEffect(() => () => window.clearTimeout(timeout.current), [])
  useEffect(() => {
    const target = label.current
    if (!target || disabled) return
    function wheel(event: WheelEvent) {
      if (event.ctrlKey || event.metaKey || !event.deltaY) return
      event.preventDefault()
      const typed = Number(draft)
      const current = requested.current ?? (typed >= 35 && typed <= 250 ? typed : bpm)
      const next = Math.min(250, Math.max(35, Math.round(current) - Math.sign(event.deltaY)))
      if (next === current) return
      setDraft(null)
      requested.current = next
      setPreview(next)
      window.clearTimeout(timeout.current)
      timeout.current = window.setTimeout(() => {
        requested.current = null
        setPreview(null)
      }, 300)
      onChange(next)
    }
    target.addEventListener('wheel', wheel, { passive: false })
    return () => target.removeEventListener('wheel', wheel)
  }, [bpm, draft, disabled, onChange])
  return <label ref={label} className="bpm" title="Gira la rueda aquí para ajustar el BPM">
    <input aria-label="Tempo BPM" type="number" min="35" max="250" step="1" disabled={disabled}
      value={draft ?? preview ?? bpm} onChange={event => setDraft(event.target.value)}
      onBlur={() => {
        const value = Number(draft)
        if (value >= 35 && value <= 250) onChange(value)
        setDraft(null)
      }}
      onKeyDown={event => { if (event.key === 'Enter') event.currentTarget.blur() }}/>
    <span>BPM</span>
  </label>
}

function ClipNotes({ notes, beats, preview = false }: { notes: Note[]; beats: number; preview?: boolean }) {
  return notes.filter(note => note.beat < beats).flatMap((note, index) => {
    const tail = Math.max(0, note.beat + note.duration - beats)
    const y = 82 - (note.note % 24) * 2.9
    const segment = (key: string, beat: number, duration: number) =>
      <span className={`note-event${preview ? ' note-in-progress' : ''}`} key={key}
        style={{ left: `${beat / beats * 100}%`, width: `${duration / beats * 100}%`, top: `${y}%`, opacity: .48 + note.velocity * .52 }}/>
    return [segment(`${index}a`, note.beat, Math.min(note.duration, beats - note.beat)), ...(tail ? [segment(`${index}b`, 0, tail)] : [])]
  })
}

function App() {
  const [data, setData] = useState<Telemetry | null>(null)
  const [library, setLibrary] = useState<Library | null>(null)
  const [selection, setSelection] = useState(LIVE)
  const [tab, setTab] = useState<Tab>('Síntesis')
  const [fft, setFft] = useState(false)
  const [query, setQuery] = useState('')
  const [onlyCustom, setOnlyCustom] = useState(false)
  const [mode, setMode] = useState<Mode>('notes')
  const [countIn, setCountIn] = useState(1)
  const [grid, setGrid] = useState(.25)
  const [dialog, setDialog] = useState<Dialog>(null)
  const [name, setName] = useState('')
  const [description, setDescription] = useState('')
  const [error, setError] = useState('')
  const [message, setMessage] = useState('')
  const [busy, setBusy] = useState(false)
  const [devices, setDevices] = useState<string[]>([])
  const [device, setDevice] = useState('')
  const [sampleRate, setSampleRate] = useState(0)
  const [buffer, setBuffer] = useState(0)
  const [capture, setCapture] = useState(false)
  const [midi, setMidi] = useState<number | null>(null)
  const [midiList, setMidiList] = useState<string[]>([])
  const [barsOut, setBarsOut] = useState(4)
  const [stem, setStem] = useState<number | null>(null)
  const [destination, setDestination] = useState(0)
  const [draft, setDraft] = useState<{ track: number; patch: Patch; presetBase?: Patch; name?: string } | null>(null)
  const [inputReset, setInputReset] = useState(0)
  const [arming, setArming] = useState(false)
  const draftTimeout = useRef<number>(0)
  const recordRequest = useRef<{ exit?: RecordExit } | null>(null)

  const syncLibrary = useCallback(async () => setLibrary(await invoke<Library>('library')), [])
  const tellError = useCallback((error: unknown) => { setError(String(error)); setMessage('') }, [])
  const event = useCallback(async (kind: string, fields: Record<string, unknown> = {}) => {
    try { await send(kind, fields) } catch (error) { tellError(error) }
  }, [tellError])
  const changeTempo = useCallback((bpm: number) => { void event('bpm', { bpm }) }, [event])

  useEffect(() => {
    let alive = true
    let timeout = 0
    async function poll() {
      try {
        const snapshot = await invoke<Telemetry>('telemetry')
        if (alive) setData(snapshot)
      } catch (error) {
        if (alive) tellError(error)
      } finally {
        if (alive) timeout = window.setTimeout(poll, 46)
      }
    }
    void poll()
    void syncLibrary().catch(tellError)
    return () => { alive = false; window.clearTimeout(timeout); window.clearTimeout(draftTimeout.current) }
  }, [syncLibrary, tellError])

  const status = data?.status
  const transport = status?.transport
  const recording = transport?.recording != null
  const soundTrack = transport?.record_mode === 'audio' ? LIVE : transport?.recording ?? LIVE
  const observed = soundTrack === LIVE ? status?.live : status?.tracks[soundTrack]?.patch
  const soundDraft = draft?.track === soundTrack ? draft : undefined
  const patch = soundDraft?.patch ?? observed
  const selectedName = soundDraft?.name ?? (soundTrack === LIVE ? library?.live_preset : library?.track_presets[soundTrack])
  const activePreset = [...(library?.factory ?? []), ...(library?.custom ?? [])].find(item => item.name === selectedName)
  const presetBase = soundDraft?.presetBase
    ?? (soundTrack === LIVE ? library?.live_preset_base : library?.track_preset_bases[soundTrack])
    ?? activePreset?.patch
  const patchLocked = arming || soundTrack !== LIVE
  const paramsLocked = arming || (soundTrack !== LIVE && (transport?.count_in ?? 0) > 0)
  const editingClip = arming || recording || !!transport?.copying
  const trackNames = library?.track_names ?? []
  const focusTrack = selection < LIVE ? selection : 0
  const recordTrack = selection < LIVE ? selection :
    (status?.tracks.findIndex(track => !track.notes && !track.audio_frames && !track.automation) ?? -1)

  function optimistic(patch: Patch, presetBase?: Patch, name = selectedName) {
    window.clearTimeout(draftTimeout.current)
    setDraft({ track: soundTrack, patch, presetBase, name })
    draftTimeout.current = window.setTimeout(() => setDraft(null), 225)
  }
  function changeParam(index: number, value: number) {
    if (!patch || paramsLocked) return
    const values = patch.values.slice()
    values[index] = value
    optimistic({ ...patch, values }, presetBase)
    void event(soundTrack === LIVE ? 'param' : 'record_param', { track: soundTrack, param: parameters[index].key, value })
  }
  function changePatch<K extends keyof Patch>(key: K, value: Patch[K]) {
    if (!patch || patchLocked) return
    const next = { ...patch, [key]: value }
    optimistic(next, presetBase)
    void event('patch', { track: LIVE, patch: next })
  }
  function controls(indices: number[]) {
    if (!patch) return null
    return <div className="knobs">{indices.map(i => <Knob key={i} param={parameters[i]} value={patch.values[i]} presetValue={presetBase?.values[i]} disabled={paramsLocked} onChange={value => changeParam(i, value)}/>)}</div>
  }
  async function selectPreset(preset: Preset) {
    if (patchLocked) return
    try {
      optimistic(preset.patch, preset.patch, preset.name)
      await invoke('select_preset', { name: preset.name, patch: preset.patch, presetBase: preset.patch })
      await syncLibrary()
    } catch (error) { tellError(error) }
  }
  async function task(action: () => Promise<void>) {
    setBusy(true)
    setError('')
    setMessage('')
    try { await action() } catch (error) { tellError(error) } finally { setBusy(false) }
  }
  async function fileAction(action: 'save' | 'open') {
    if (action === 'open') {
      const path = await open({ filters: projectFilter, directory: false, multiple: false })
      if (typeof path === 'string') {
        await invoke('open_project', { path })
        setDraft(null)
        setSelection(LIVE)
        await syncLibrary()
        setMessage('Proyecto abierto')
      }
    } else {
      const path = await save({ defaultPath: 'Composición.aether.json', filters: projectFilter })
      if (path) {
        await invoke('save_project', { path })
        setMessage('Proyecto guardado')
      }
    }
  }
  async function openAudio() {
    setDialog('audio')
    const found = await Promise.allSettled([invoke<string[]>('audio_devices'), invoke<string[]>('midi_devices')])
    if (found[0].status === 'fulfilled') setDevices(found[0].value)
    if (found[1].status === 'fulfilled') setMidiList(found[1].value)
    for (const outcome of found) if (outcome.status === 'rejected') tellError(outcome.reason)
  }
  function mix(track: Track, index: number, next: Partial<Track>) {
    const { volume, pan, mute, solo } = { ...track, ...next }
    void event('mix', { track: index, volume, pan, mute, solo })
  }
  async function startRecord() {
    if (recordRequest.current || recording) {
      exitRecording('finish')
      return
    }
    if (recordTrack < 0) { tellError('Selecciona una capa para grabar. Las ocho capas ya tienen contenido.'); return }
    const request: { exit?: RecordExit } = {}
    recordRequest.current = request
    setArming(true)
    try {
      if (transport?.playing) setInputReset(value => value + 1)
      await invoke('record_take', { track: recordTrack, mode, countIn, grid })
      if (request.exit) await sendRecordExit(request.exit)
      await syncLibrary()
    } catch (error) { tellError(error) } finally { recordRequest.current = null; setArming(false) }
  }
  function sendRecordExit(exit: RecordExit) {
    if (exit === 'stop') return event('play', { enabled: false })
    return event(exit === 'panic' ? 'panic' : 'end_record')
  }
  function exitRecording(exit: RecordExit) {
    const request = recordRequest.current
    if (request && (request.exit === undefined || exit !== 'finish')) request.exit = exit
    setInputReset(value => value + 1)
    void sendRecordExit(exit)
  }
  function playLive() {
    setSelection(LIVE)
    if (recording || recordRequest.current) exitRecording('finish')
  }
  function toggleTransport() {
    if (!data?.metrics.frames) return
    if (recordRequest.current) { exitRecording('stop'); return }
    if (transport?.playing) setInputReset(value => value + 1)
    void event('toggle_playback')
  }
  const presetList = (onlyCustom ? library?.custom ?? [] : [...(library?.factory ?? []), ...(library?.custom ?? [])])
    .filter(item => item.name.toLowerCase().includes(query.toLowerCase()))

  return <main className="instrument">
    <header className="topbar">
      <div className="wordmark"><span className="brand-mark"><i /><i /><i /></span><div><h1>AETHER <span>SYNTH</span></h1><p>m3nt41</p></div></div>
      <div className="header-actions">
        <button disabled={busy || editingClip} onClick={() => void task(() => fileAction('open'))}>Abrir</button>
        <button disabled={busy || editingClip} onClick={() => void task(() => fileAction('save'))}>Guardar</button>
        <button disabled={busy || editingClip} onClick={() => { setStem(null); setDialog('export') }}>Exportar WAV</button>
        <button onClick={() => void openAudio()} disabled={busy}>Audio / MIDI</button>
      </div>
      <div className="engine-strip" title={data ? `${data.device.name} · ${data.device.sample_rate} Hz · ${data.metrics.frames} muestras · pico ${data.metrics.worst_ms.toFixed(2)} ms · ${data.metrics.late_blocks} callbacks tardíos · ${data.metrics.stream_errors} errores de dispositivo` : 'Audio'}>
        <span className={`led ${data?.device.error && !data.metrics.frames ? 'fault' : data?.metrics.frames ? 'ready' : ''}`} />
        <span>{data?.metrics.frames ? data.device.backend.toUpperCase() : 'Audio sin salida'}</span>
        <strong>{data?.metrics.frames ? `${data.metrics.cpu.toFixed(1)}% CPU` : '—'}</strong>
        <strong>{data?.metrics.frames ? `${data.metrics.latency_ms.toFixed(1)} ms` : '—'}</strong>
      </div>
      <button className="panic" onClick={() => exitRecording('panic')} title="Detener y silenciar de inmediato">PANIC</button>
    </header>

    {(error || message || data?.device.error || transport?.record_full) && <div className="notification" role="status">
      <span>{error || message || (transport?.record_full ? 'La grabación alcanzó el límite del clip.' : data?.device.error)}</span>
      {(error || message) && <button aria-label="Cerrar aviso" onClick={() => { setError(''); setMessage('') }}>×</button>}
    </div>}

    <div className="workbench">
      <aside className="presets panel">
        <div className="panel-head"><h2>Presets</h2><button className="icon-button" title="Guardar preset" aria-label="Guardar preset" disabled={!patch} onClick={() => { setName(''); setDescription(''); setDialog('preset') }}>+</button></div>
        <div className="preset-filters"><input aria-label="Buscar presets" placeholder="Buscar sonido…" value={query} onChange={event => setQuery(event.target.value)}/>
          <div className="segmented"><Switch on={!onlyCustom} toggle={() => setOnlyCustom(false)}>Todos</Switch><Switch on={onlyCustom} toggle={() => setOnlyCustom(true)}>Mis presets</Switch></div>
        </div>
        <div className="preset-list">
          {presetList.map(item => <button key={item.name} disabled={patchLocked} className={selectedName === item.name ? 'chosen' : ''} onClick={() => void selectPreset(item)}><span className="preset-dot"/><span>{item.name}</span></button>)}
          {presetList.length === 0 && <p>{library ? 'Sin resultados' : 'Cargando…'}</p>}
        </div>
      </aside>

      <section className="designer panel">
        <div className="designer-title">
          <div><span className="eyebrow">{soundTrack === LIVE ? 'Instrumento en vivo' : `Toma · ${trackNames[soundTrack] ?? `Capa ${soundTrack + 1}`}`}</span><h2>{selectedName ?? 'Instrumento'}</h2>
            <p>{activePreset?.description}</p>
          </div>
          <button className={selection === LIVE && !recording ? 'on' : ''} onClick={playLive}
            title={recording || arming ? 'Finalizar la toma y volver a tocar libremente' : 'Quitar la selección de capa para grabar en la primera libre'}>Tocar en vivo</button>
        </div>
        <div className="designer-tabs">{tabs.map(item => <button key={item} aria-pressed={tab === item} className={tab === item ? 'active' : ''} onClick={() => setTab(item)}>{item}</button>)}</div>
        {patch && tab === 'Síntesis' && <div className="modules synthesis">
          <section><h3>Osciladores</h3>
            <div className="module-options">
              <label>A <select disabled={patchLocked} value={patch.wave_a} onChange={event => changePatch('wave_a', event.target.value as Patch['wave_a'])}>{WAVES.map((wave, i) => <option value={wave} key={wave}>{waveLabels[i]}</option>)}</select></label>
              <label>B <select disabled={patchLocked} value={patch.wave_b} onChange={event => changePatch('wave_b', event.target.value as Patch['wave_b'])}>{WAVES.map((wave, i) => <option value={wave} key={wave}>{waveLabels[i]}</option>)}</select></label>
              <label>Unison <select disabled={patchLocked} value={patch.unison} onChange={event => changePatch('unison', +event.target.value)}>{[1, 2, 3, 4].map(count => <option key={count}>{count}</option>)}</select></label>
            </div>
            {controls([0, 1, 2, 3, 15, 16])}
          </section>
          <section><h3>Filtro y envolvente</h3>
            <div className="module-options">
              <label>Modo <select disabled={patchLocked} value={patch.filter} onChange={event => changePatch('filter', event.target.value as Patch['filter'])}><option value="low">Pasa bajos</option><option value="high">Pasa altos</option><option value="band">Pasa banda</option></select></label>
              <Switch disabled={patchLocked} on={patch.mono} toggle={() => changePatch('mono', !patch.mono)}>{patch.mono ? 'Mono' : 'Poli'}</Switch>
            </div>{controls([8, 9, 4, 5, 6, 7])}
          </section>
        </div>}
        {patch && tab === 'Modulación' && <div className="modules">
          <section><h3>Matriz LFO</h3><p>Onda senoidal · profundidad por destino</p>{controls([10, 11, 12, 13, 14])}</section>
          <section><h3>Transición de pitch</h3>
            <div className="module-options">
              <label>Glide <select disabled={patchLocked} value={patch.glide} onChange={event => changePatch('glide', event.target.value as Patch['glide'])}><option value="off">Desactivado</option><option value="legato">Legato</option><option value="always">Siempre</option></select></label>
              <Switch disabled={patchLocked} on={patch.linear} toggle={() => changePatch('linear', !patch.linear)}>{patch.linear ? 'Lineal' : 'Exponencial'}</Switch>
              <Switch disabled={paramsLocked} on={patch.values[34] >= .5} toggle={() => changeParam(34, patch.values[34] >= .5 ? 0 : 1)}>Arpegio</Switch>
            </div>
            {controls([17, 18, 19, 20, 35])}
          </section>
        </div>}
        {patch && tab === 'Efectos' && <div className="modules">
          <section><h3>Espacio</h3><div className="module-options"><Switch disabled={patchLocked} on={patch.freeze} toggle={() => changePatch('freeze', !patch.freeze)}>Freeze</Switch><Switch disabled={patchLocked} on={patch.ping_pong} toggle={() => changePatch('ping_pong', !patch.ping_pong)}>Ping-pong</Switch></div>
            {controls([21, 22, 23, 24, 25, 26])}
          </section>
          <section><h3>Color y salida</h3><div className="module-options"><Switch disabled={patchLocked} on={patch.bypass} toggle={() => changePatch('bypass', !patch.bypass)}>Bypass</Switch></div>
            {controls([27, 28, 29, 30, 31, 32, 33])}
          </section>
        </div>}
      </section>

      <section className="monitor panel">
        <div className="panel-head"><h2>Salida</h2><div className="segmented"><Switch on={!fft} toggle={() => setFft(false)}>Onda</Switch><Switch on={fft} toggle={() => setFft(true)}>FFT</Switch></div></div>
        <div className="signal"><Signal data={data} fft={fft}/><div className="signal-caption"><span>{fft ? 'Hz' : 'Muestras'}</span><span>{data?.device.sample_rate ? `${(data.device.sample_rate / 1000).toFixed(1)} kHz` : '—'}</span></div></div>
        <div className="metering">
          <div><span>L</span><Meter level={status?.peak[0] ?? 0}/></div>
          <div><span>R</span><Meter level={status?.peak[1] ?? 0}/></div>
        </div>
        <div className="master"><label>Master <input type="range" min="0" max="1" step=".01" value={status?.volume ?? 0} onChange={event => void send('master', { volume: +event.target.value }).catch(tellError)}/></label>
          <span>{status?.voices ?? 0}/{status?.polyphony ?? 16} voces</span>
        </div>
        {patch && <div className="envelope-view"><span className="eyebrow">ADSR</span><Envelope patch={patch}/></div>}
      </section>
    </div>

    <section className="station panel">
      <div className="panel-head station-head"><h2>Loop station</h2>
        <div className="transport">
          <button className={transport?.playing ? 'on' : 'play'} title="Reproducir desde el inicio · Espacio alterna reproducir y detener" aria-label="Reproducir" aria-pressed={!!transport?.playing}
            disabled={!data?.metrics.frames} onClick={() => void event('play', { enabled: true })}>▶</button>
          <button title="Detener, silenciar y volver al inicio" aria-label="Detener"
            disabled={!data?.metrics.frames} onClick={() => exitRecording('stop')}>■</button>
          <button className={`record ${recording || arming ? 'recording' : ''}`} disabled={!!transport?.copying || !data?.metrics.frames}
            title={recording || arming ? 'Finalizar grabación' : recordTrack < 0 ? 'Selecciona la capa donde quieres grabar' : `Grabar en ${trackNames[recordTrack] ?? `Capa ${recordTrack + 1}`}`}
            onKeyDown={key => { if (key.repeat && key.key === 'Enter') key.preventDefault() }}
            onClick={() => void startRecord()} aria-label={recording || arming ? 'Finalizar grabación' : 'Grabar en pista seleccionada'}><i />{recording || arming ? 'Finalizar' : 'Grabar'}</button>
          <Tempo bpm={transport?.bpm ?? 80} disabled={recording && transport?.record_mode === 'audio'} onChange={changeTempo}/>
          <Switch on={!!transport?.metronome} toggle={() => void event('metronome', { enabled: !transport?.metronome })}>Metrónomo</Switch>
        </div>
        <div className="record-options">
          <label>Modo <select disabled={recording || arming} value={mode} onChange={event => setMode(event.target.value as Mode)}><option value="notes">Notas</option><option value="overdub">Overdub</option><option value="audio">Audio</option></select></label>
          <label>Entrada <select disabled={recording || arming} value={countIn} onChange={event => setCountIn(+event.target.value)}>{[0, 1, 2, 3, 4].map(value => <option key={value} value={value}>{value} compás{value !== 1 ? 'es' : ''}</option>)}</select></label>
          <label>Rejilla <select disabled={recording || arming || mode === 'audio'} value={grid} onChange={event => setGrid(+event.target.value)}><option value="0">Libre</option><option value={.25}>1/16</option><option value={.5}>1/8</option><option value="1">1/4</option></select></label>
        </div>
      </div>
      <div className="timeline">
        <div className="timeline-labels"><span>Pista / instrumento</span><span>Compases</span><span>Mezcla</span></div>
        {status?.tracks.map((track, i) => {
          const beats = track.bars * 4
          const time = transport && transport.playing ? (Math.max(0, transport.beat) % beats) / beats : 0
          const trackRecording = transport?.recording === i
          return <div className={`track ${i === selection ? 'selected' : ''} ${trackRecording ? 'armed' : ''}`} key={i} style={{ '--track': meterColor[i] } as CSSProperties}>
            <button className="track-select" disabled={arming || recording} aria-pressed={i === selection} title="Seleccionar capa para grabar" onClick={() => setSelection(i)}>
              <span className="track-number">{(i + 1).toString().padStart(2, '0')}</span>
              <span><strong>{trackNames[i] ?? `Capa ${i + 1}`}</strong><small>{library?.track_presets[i]}</small></span>
            </button>
            <div className="clip" style={{ '--bars': track.bars } as CSSProperties} aria-label={`Clip de ${track.bars} compases, ${track.notes} notas`}>
              <div className="beat-lines"/>
              {track.audio_frames > 0 && <div className="audio-clip" style={{ width: `${Math.min(100, track.audio_frames / track.audio_rate * track.audio_bpm / 60 / beats * 100)}%` }}>Audio</div>}
              <ClipNotes notes={data?.timeline[i] ?? []} beats={beats}/>
              {trackRecording && <ClipNotes notes={data?.recording_preview ?? []} beats={beats} preview/>}
              {trackRecording && transport.recording_audio_beats > 0 &&
                <div className="audio-clip recording-audio" style={{ width: `${Math.min(100, transport.recording_audio_beats / beats * 100)}%` }}/>}
              {transport?.playing && <span className="playhead" style={{ left: `${time * 100}%` }}/>}
              {trackRecording && <strong className="clip-status">{transport.count_in > .001 ? `Entrada en ${Math.ceil(transport.count_in)} pulsos` : transport.record_mode === 'overdub' ? 'Overdub' : 'Grabando'}</strong>}
              {!trackRecording && track.automation > 0 && <span className="automation-flag" title={`${track.automation} cambios de parámetros`}>AUTO</span>}
            </div>
            <div className="track-mix">
              <select aria-label={`Compases de la pista ${i + 1}`} value={track.bars} disabled={editingClip}
                onChange={event => void send('length', { track: i, bars: +event.target.value }).catch(tellError)}>
                {LENGTHS.map(length => <option key={length} value={length}>{length} c.</option>)}
              </select>
              <Switch on={track.mute} toggle={() => mix(track, i, { mute: !track.mute })}>M</Switch>
              <Switch on={track.solo} toggle={() => mix(track, i, { solo: !track.solo })}>S</Switch>
              <label title="Volumen"><input aria-label={`Volumen de pista ${i + 1}`} type="range" min="0" max="1.5" step=".01" value={track.volume} onChange={event => mix(track, i, { volume: +event.target.value })}/></label>
              <label title="Panorama"><input aria-label={`Panorama de pista ${i + 1}`} type="range" min="-1" max="1" step=".01" value={track.pan} onChange={event => mix(track, i, { pan: +event.target.value })}/></label>
              <span className={`track-led ${track.level > .015 ? 'lit' : ''}`} />
            </div>
          </div>
        })}
      </div>
      <div className="track-actions">
        <span>{trackNames[focusTrack] ?? `Capa ${focusTrack + 1}`}</span>
        <button onClick={() => { setName(trackNames[focusTrack] ?? ''); setDialog('rename') }}>Renombrar</button>
        <button disabled={editingClip || !status?.tracks[focusTrack]?.undo} onClick={() => void event('undo', { track: focusTrack })}>Deshacer toma</button>
        <button disabled={editingClip} onClick={() => { setDestination((focusTrack + 1) % LIVE); setDialog('duplicate') }}>Duplicar</button>
        <button disabled={editingClip} onClick={() => setDialog('clear')}>Vaciar</button>
      </div>
    </section>
    <Keyboard send={event} locked={!!dialog || busy} inputReset={inputReset} toggleTransport={toggleTransport}/>

    {dialog && <div className="overlay" onClick={event => { if (event.target === event.currentTarget && !busy) setDialog(null) }}>
      <section className="dialog panel" role="dialog" aria-modal="true" aria-labelledby="dialog-title" onKeyDown={event => { if (event.key === 'Escape' && !busy) setDialog(null) }}>
        <div className="panel-head"><h2 id="dialog-title">{{ audio: 'Audio y MIDI', preset: 'Guardar preset', export: 'Exportar WAV', rename: 'Renombrar pista', clear: 'Vaciar pista', duplicate: 'Duplicar pista' }[dialog]}</h2>
          <button aria-label="Cerrar" disabled={busy} onClick={() => setDialog(null)}>×</button></div>
        <div className="dialog-content">
          {dialog === 'audio' && <>
            <label>Salida <select autoFocus value={device} onChange={event => setDevice(event.target.value)}><option value="">Predeterminada del sistema</option>{devices.map(item => <option value={item} key={item}>{item}</option>)}</select></label>
            <label>Frecuencia <select value={sampleRate} onChange={event => setSampleRate(+event.target.value)}>{[0, 44100, 48000, 88200, 96000, 192000].map(rate => <option key={rate} value={rate}>{rate ? `${rate} Hz` : 'Predeterminada'}</option>)}</select></label>
            <label>Búfer <select value={buffer} onChange={event => setBuffer(+event.target.value)}>{[0, 128, 256, 512, 1024, 2048].map(frames => <option key={frames} value={frames}>{frames ? `${frames} muestras` : 'Predeterminado'}</option>)}</select></label>
            <label>Entrada para loops de audio <input type="checkbox" checked={capture} onChange={event => setCapture(event.target.checked)}/></label>
            <label>Polifonía <select value={status?.polyphony ?? 16} onChange={event => void send('polyphony', { voices: +event.target.value }).catch(tellError)}><option>16</option><option>32</option></select></label>
            <label>Entrada MIDI <select value={midi ?? ''} onChange={event => {
              const port = event.target.value === '' ? null : +event.target.value
              void task(async () => { await invoke('midi_select', { port }); setMidi(port) })
            }}><option value="">Desconectada</option>{midiList.map((item, i) => <option key={i} value={i}>{item}</option>)}</select></label>
            {data && <small>{data.device.name} · {data.device.sample_rate} Hz · pico del callback {data.metrics.worst_ms.toFixed(2)} ms · {data.metrics.processing_overruns} sobre presupuesto · {data.metrics.delivery_gaps} pausas entre callbacks · {data.metrics.stream_errors} errores</small>}
            <button className="primary" disabled={busy || editingClip} onClick={() => void task(async () => {
              await invoke('audio_settings', { settings: { rate: sampleRate || null, buffer: buffer || null, device: device || null, input: capture } })
              setMidi(null)
              setDialog(null)
            })}>Aplicar y reiniciar dispositivo</button>
          </>}
          {(dialog === 'preset' || dialog === 'rename') && <label>Nombre <input autoFocus type="text" maxLength={72} value={name} onChange={event => setName(event.target.value)}/></label>}
          {dialog === 'preset' && <><label>Carácter sonoro <textarea value={description} maxLength={280} onChange={event => setDescription(event.target.value)}/></label>
            <button className="primary" disabled={!name.trim() || busy || !patch} onClick={() => void task(async () => {
              await invoke('save_preset', { name, description, patch })
              await syncLibrary()
              setDialog(null)
              setMessage('Preset guardado')
            })}>Guardar preset</button></>}
          {dialog === 'rename' && <button className="primary" disabled={!name.trim() || busy} onClick={() => void task(async () => {
            await invoke('name_track', { track: focusTrack, name })
            await syncLibrary()
            setDialog(null)
          })}>Cambiar nombre</button>}
          {dialog === 'export' && <>
            <label>Contenido <select autoFocus value={stem ?? ''} onChange={event => setStem(event.target.value === '' ? null : +event.target.value)}><option value="">Mezcla completa</option>{trackNames.map((item, i) => <option key={i} value={i}>{item}</option>)}</select></label>
            <label>Duración (compases) <input type="number" min="1" max="128" value={barsOut} onChange={event => setBarsOut(+event.target.value)} /></label>
            <small>48 kHz, estéreo, 24 bit. Incluye las colas de efectos.</small>
            <button className="primary" disabled={busy || barsOut < 1 || barsOut > 128 || !Number.isInteger(barsOut)} onClick={() => void task(async () => {
              const path = await save({ defaultPath: 'Aether.wav', filters: wavFilter })
              if (!path) return
              await invoke('render', { path, bars: barsOut, track: stem })
              setDialog(null)
              setMessage('WAV exportado')
            })}>{busy ? 'Renderizando…' : 'Elegir destino'}</button>
          </>}
          {dialog === 'clear' && <><p>Se eliminarán las notas, automatizaciones y el audio de {trackNames[focusTrack] ?? 'la pista'}.</p>
            <button className="primary danger" onClick={() => { void event('clear', { track: focusTrack }); setDialog(null) }}>Vaciar pista</button></>}
          {dialog === 'duplicate' && <><label>Destino <select autoFocus value={destination} onChange={event => setDestination(+event.target.value)}>
            {trackNames.map((item, i) => i !== focusTrack && <option key={i} value={i}>{item}</option>)}
          </select></label><p>El clip y el instrumento reemplazarán los de la pista de destino.</p>
            <button className="primary" disabled={busy || destination === focusTrack} onClick={() => void task(async () => {
              await send('duplicate', { from: focusTrack, to: destination })
              await syncLibrary()
              setDialog(null)
            })}>Duplicar</button></>}
          {error && <p className="error">{error}</p>}
        </div>
      </section>
    </div>}
  </main>
}

createRoot(document.getElementById('root')!).render(<StrictMode><App /></StrictMode>)
