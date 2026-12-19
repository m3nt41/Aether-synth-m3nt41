import { useRef, useState } from 'react'
import type { CSSProperties, ReactNode } from 'react'
import { WAVES, parameters, waveLabels } from './model'
import type { Param, Patch } from './model'

const tabs = ['Síntesis', 'Modulación', 'Efectos'] as const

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

export function Switch({ children, on, disabled, toggle }: { children: ReactNode; on: boolean; disabled?: boolean; toggle: () => void }) {
  return <button type="button" className={`switch ${on ? 'on' : ''}`} aria-pressed={on} disabled={disabled} onClick={toggle}>{children}</button>
}

export function SoundControls({ patch, presetBase, patchLocked = false, paramsLocked = false, changePatch, changeParam }: {
  patch: Patch | undefined
  presetBase?: Patch
  patchLocked?: boolean
  paramsLocked?: boolean
  changePatch: <K extends keyof Patch>(key: K, value: Patch[K]) => void
  changeParam: (index: number, value: number) => void
}) {
  const [tab, setTab] = useState<typeof tabs[number]>('Síntesis')
  function controls(indices: number[]) {
    if (!patch) return null
    return <div className="knobs">{indices.map(i => <Knob key={i} param={parameters[i]} value={patch.values[i]} presetValue={presetBase?.values[i]} disabled={paramsLocked} onChange={value => changeParam(i, value)}/>)}</div>
  }
  return <>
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
  </>
}
