import { invoke } from '@tauri-apps/api/core'

export const LIVE = 8
export const WAVES = ['sine', 'triangle', 'square', 'saw', 'white', 'pink'] as const
export const waveLabels = ['Seno', 'Triángulo', 'Cuadrada', 'Sierra', 'Ruido blanco', 'Ruido rosa']
export const LENGTHS = [1, 2, 4, 8, 16]
export type Wave = typeof WAVES[number]
export type Mode = 'notes' | 'overdub' | 'audio'
export type Patch = {
  wave_a: Wave; wave_b: Wave; filter: 'low' | 'high' | 'band'; glide: 'off' | 'legato' | 'always';
  linear: boolean; mono: boolean; unison: number; ping_pong: boolean; freeze: boolean;
  bypass: boolean; values: number[]
}
export type Preset = { name: string; description: string; patch: Patch }
export type Library = {
  factory: Preset[]; custom: Preset[]; track_names: string[]; track_presets: string[];
  track_preset_bases: (Patch | null)[]; live_preset: string; live_preset_base: Patch | null
}
export type Track = {
  patch: Patch; bars: number; mute: boolean; solo: boolean; volume: number; pan: number;
  notes: number; automation: number; audio_frames: number; audio_bpm: number; audio_rate: number; undo: boolean; level: number
}
export type Note = { note: number; beat: number; duration: number; velocity: number }
export type Transport = {
  beat: number; bpm: number; playing: boolean; metronome: boolean;
  recording: number | null; count_in: number; record_mode: Mode | null; record_full: boolean; copying: boolean
  recording_audio_beats: number
}
export type Telemetry = {
  status: { transport: Transport; live: Patch; tracks: Track[]; volume: number; voices: number; polyphony: number; peak: [number, number] };
  wave: number[]; timeline: Note[][]; recording_preview: Note[];
  device: { name: string; backend: string; sample_rate: number; input: boolean; error: string | null };
  metrics: { cpu: number; worst_ms: number; late_blocks: number; processing_overruns: number; delivery_gaps: number; stream_errors: number; latency_ms: number; frames: number }
}
export type Param = {
  key: string; label: string; min: number; max: number; step: number; unit: string; logarithmic: boolean;
}
function parameter(key: string, label: string, min: number, max: number, step: number, unit = '', logarithmic = false): Param {
  return { key, label, min, max, step, unit, logarithmic }
}
export const parameters = [
  parameter('osc_mix', 'Mezcla A/B', 0, 1, .01),
  parameter('detune', 'Detune', 0, 50, .1, '¢'),
  parameter('sub', 'Sub', 0, 1, .01),
  parameter('spread', 'Apertura', 0, 1, .01),
  parameter('attack', 'Attack', .002, 12, .001, 's', true),
  parameter('decay', 'Decay', .003, 12, .001, 's', true),
  parameter('sustain', 'Sustain', 0, 1, .01),
  parameter('release', 'Release', .004, 18, .001, 's', true),
  parameter('cutoff', 'Corte', 25, 18000, 1, 'Hz', true),
  parameter('resonance', 'Resonancia', 0, .95, .01),
  parameter('lfo_rate', 'Velocidad LFO', .018, 16, .001, 'Hz', true),
  parameter('lfo_pitch', 'Afinación', 0, 2, .01, ' st'),
  parameter('lfo_amp', 'Amplitud', 0, 1, .01),
  parameter('lfo_filter', 'Filtro', 0, 5, .01, ' oct'),
  parameter('lfo_pan', 'Panorama', 0, 1, .01),
  parameter('fm', 'Índice FM', 0, 5, .01),
  parameter('fm_ratio', 'Relación FM', .25, 8, .01),
  parameter('glide_time', 'Portamento', 0, 5, .01, 's'),
  parameter('drift', 'Deriva', 0, .75, .01, ' st'),
  parameter('pitch_env', 'Envolvente pitch', -24, 24, .1, ' st'),
  parameter('pitch_decay', 'Caída pitch', .01, 6, .01, 's', true),
  parameter('reverb', 'Reverb', 0, 1, .01),
  parameter('size', 'Tamaño', 0, 1, .01),
  parameter('shimmer', 'Shimmer', 0, .7, .01),
  parameter('delay', 'Delay', 0, 1, .01),
  parameter('delay_beats', 'División', .125, 2, .125, ' b'),
  parameter('feedback', 'Feedback', 0, .86, .01),
  parameter('chorus', 'Chorus', 0, 1, .01),
  parameter('phaser', 'Phaser', 0, 1, .01),
  parameter('drive', 'Saturación', 0, 1, .01),
  parameter('tremolo', 'Trémolo', 0, 1, .01),
  parameter('width', 'Estéreo', 0, 1.7, .01),
  parameter('out_cutoff', 'Filtro salida', 40, 20000, 1, 'Hz', true),
  parameter('fx_mix', 'Wet/Dry', 0, 1, .01),
  parameter('arp', 'Arpegio', 0, 1, 1),
  parameter('arp_beats', 'Paso', .125, 2, .125, ' b'),
]

export function send(kind: string, fields: Record<string, unknown> = {}) {
  return invoke<void>('event', { event: { kind, ...fields } })
}
export function noteName(note: number) {
  const names = ['C', 'C♯', 'D', 'D♯', 'E', 'F', 'F♯', 'G', 'G♯', 'A', 'A♯', 'B']
  return names[note % 12] + (Math.floor(note / 12) - 1)
}
