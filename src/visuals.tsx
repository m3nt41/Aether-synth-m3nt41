import { useEffect, useRef } from 'react'
import type { Patch, Telemetry } from './model'

function spectrum(samples: number[]) {
  const n = samples.length
  const real = new Float32Array(n)
  const imag = new Float32Array(n)
  for (let i = 0, j = 0; i < n; i++) {
    real[j] = samples[i] * (0.5 - 0.5 * Math.cos(2 * Math.PI * i / (n - 1)))
    let bit = n >> 1
    while (bit && (j & bit)) { j ^= bit; bit >>= 1 }
    j ^= bit
  }
  for (let length = 2; length <= n; length *= 2) {
    const half = length >> 1
    for (let j = 0; j < half; j++) {
      const phase = -2 * Math.PI * j / length
      const wr = Math.cos(phase)
      const wi = Math.sin(phase)
      for (let i = j; i < n; i += length) {
        const k = i + half
        const tr = wr * real[k] - wi * imag[k]
        const ti = wi * real[k] + wr * imag[k]
        real[k] = real[i] - tr
        imag[k] = imag[i] - ti
        real[i] += tr
        imag[i] += ti
      }
    }
  }
  return Array.from({ length: n >> 1 }, (_, i) => 2 * Math.hypot(real[i], imag[i]) / n)
}

export function Signal({ data, fft }: { data: Pick<Telemetry, 'wave'> | null; fft: boolean }) {
  const ref = useRef<HTMLCanvasElement>(null)
  useEffect(() => {
    const canvas = ref.current
    const ctx = canvas?.getContext('2d')
    if (!canvas || !ctx) return
    const draw = () => {
      const width = canvas.clientWidth
      const height = canvas.clientHeight
      if (!width || !height) return
      const scale = Math.min(window.devicePixelRatio || 1, 2)
      const pixelWidth = Math.round(width * scale)
      const pixelHeight = Math.round(height * scale)
      if (canvas.width !== pixelWidth || canvas.height !== pixelHeight) {
        canvas.width = pixelWidth
        canvas.height = pixelHeight
      }
      ctx.setTransform(scale, 0, 0, scale, 0, 0)
      ctx.clearRect(0, 0, width, height)
      ctx.strokeStyle = '#272039'
      ctx.lineWidth = 1
      ctx.beginPath()
      for (let i = 1; i < 10; i++) {
        ctx.moveTo(i * width / 10, 0); ctx.lineTo(i * width / 10, height)
      }
      for (let i = 1; i < 6; i++) {
        ctx.moveTo(0, i * height / 6); ctx.lineTo(width, i * height / 6)
      }
      ctx.stroke()
      const samples = data?.wave
      if (!samples?.length) return
      const curve = ctx.createLinearGradient(0, 0, width, 0)
      curve.addColorStop(0, '#7f80fa')
      curve.addColorStop(0.52, '#caa6ff')
      curve.addColorStop(1, '#8bf3e0')
      ctx.strokeStyle = curve
      ctx.lineWidth = 1.65
      ctx.beginPath()
      if (fft) {
        const magnitudes = spectrum(samples)
        for (let i = 0; i < width; i++) {
          const bin = Math.min(magnitudes.length - 1, Math.exp(i / width * Math.log(magnitudes.length)))
          const index = Math.floor(bin)
          const amplitude = magnitudes[index] + (magnitudes[Math.min(index + 1, magnitudes.length - 1)] - magnitudes[index]) * (bin - index)
          const normalized = Math.max(0, (20 * Math.log10(Math.max(0.0001, amplitude)) + 78) / 78)
          const y = height - 3 - normalized * (height - 8)
          if (i === 0) ctx.moveTo(i, y); else ctx.lineTo(i, y)
        }
      } else {
        for (let i = 0; i < samples.length; i++) {
          const x = i / (samples.length - 1) * width
          const y = height * (.5 - .47 * samples[i])
          if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y)
        }
      }
      ctx.stroke()
    }
    const observer = new ResizeObserver(draw)
    observer.observe(canvas)
    draw()
    return () => observer.disconnect()
  }, [data, fft])
  return <canvas ref={ref} className="signal-canvas" aria-label={fft ? 'Espectro de la salida' : 'Forma de onda de la salida'} />
}

export function Envelope({ patch }: { patch: Patch }) {
  const [attack, decay, sustain, release] = patch.values.slice(4, 8)
  const width = 290
  const total = attack + decay + release + .8
  const a = 7 + width * attack / total
  const d = a + width * decay / total
  const s = d + width * .8 / total
  const y = 79 - sustain * 67
  const points = `7,79 ${a},12 ${d},${y} ${s},${y} 297,79`
  return <svg className="envelope" viewBox="0 0 304 91" preserveAspectRatio="none" role="img" aria-label="Envolvente ADSR">
    <defs><linearGradient id="env-fill" x2="0" y2="1"><stop stopColor="#a382f2" stopOpacity=".3"/><stop offset="1" stopColor="#a382f2" stopOpacity=".03"/></linearGradient></defs>
    <path d="M7 12H297 M7 34H297 M7 56H297 M7 79H297" stroke="#302440" fill="none"/>
    <polyline points={points} fill="url(#env-fill)" stroke="#ba9ded" strokeWidth="1.7" vectorEffect="non-scaling-stroke"/>
    {[[a, 12], [d, y], [s, y]].map(([x, pos], i) => <circle key={i} cx={x} cy={pos} r="2.7" fill="#e0cdff"/>)}
  </svg>
}

export function Meter({ level }: { level: number }) {
  const db = Math.max(-54, 20 * Math.log10(Math.max(.0001, level)))
  return <div className="meter" role="meter" aria-label="Nivel de salida" aria-valuemin={-54} aria-valuemax={0} aria-valuenow={db}>
    <i style={{ width: `${Math.min(100, (db + 54) / 54 * 100)}%` }} />
  </div>
}
