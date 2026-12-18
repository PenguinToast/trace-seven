import taps from './taps.json' with { type: 'json' }

// Four short, dry Foley hits (24 kHz mono, signed 16-bit little
// endian). No request or asynchronous decoding at the first tap.
export type Tap = keyof typeof taps
const hits: Partial<Record<Tap, AudioBuffer>> = {}
export function tap(ctx: BaseAudioContext, hit: Tap, speed: number) {
  let buffer = hits[hit]
  if (!buffer) {
    const data = new DataView(Uint8Array.from(atob(taps[hit]), c => c.charCodeAt(0)).buffer)
    buffer = hits[hit] = ctx.createBuffer(1, data.byteLength / 2, 24000)
    const pcm = buffer.getChannelData(0)
    for (let i = 0; i < pcm.length; i++) pcm[i] = data.getInt16(2 * i, true) / 32768
  }
  const source = ctx.createBufferSource()
  source.buffer = buffer
  source.playbackRate.value = speed
  return source
}

// Let a chord and a solo note ring in the same room. The two ears
// hear different reflections. Roll off low rumble and let highs die
// first. The shorter version leaves room for the next game action.
const rooms = new WeakMap<BaseAudioContext, Partial<Record<'music' | 'effect', AudioBuffer>>>()
export function room(ctx: BaseAudioContext, kind: 'music' | 'effect') {
  let spaces = rooms.get(ctx)
  if (!spaces) rooms.set(ctx, spaces = {})
  let impulse = spaces[kind]
  if (!impulse) {
    const rate = ctx.sampleRate, length = Math.ceil((kind === 'music' ? 2.33 : 1.04) * rate)
    // The final quarter is below -45 dB. Leave it out of the convolution.
    const stop = Math.ceil(length * .75)
    const high = 23000 / rate, rollOff = 17800 / (rate * length), bass = 1200 / rate
    impulse = spaces[kind] = ctx.createBuffer(2, stop, rate)
    const decay = Math.exp(-6.9 / length)
    for (let ch = 0; ch < 2; ch++) {
      const data = impulse.getChannelData(ch)
      let seed = 6931 + ch, level = Math.sqrt(42 / length), low = 0, air = 0
      for (let i = Math.floor(.024 * rate); i < stop; i++) {
        seed = Math.imul(seed, 1664525) + 1013904223 | 0
        air += (seed / 0x80000000 - air) * Math.min(1, high - i * rollOff)
        low += (air - low) * bass
        data[i] = (air - low) * level
        level *= decay
      }
    }
  }
  const reverb = ctx.createConvolver()
  reverb.normalize = false
  reverb.buffer = impulse
  return reverb
}

// Synthesize two piano samples on first use. Detuned strings beat
// against each other. Stiffness stretches their upper partials,
// which ring much more briefly than the fundamental.
const keys: Partial<Record<60 | 75, AudioBuffer>> = {}
export function pianoString(ctx: BaseAudioContext, pitch: number) {
  const key = pitch < 68 ? 60 : 75
  const source = ctx.createBufferSource()
  source.buffer = keys[key] ??= strike(ctx, key)
  source.playbackRate.value = 2 ** ((pitch - key) / 12)
  return source
}

function strike(ctx: BaseAudioContext, pitch: number) {
  const rate = 24000, high = pitch > 60
  const buffer = ctx.createBuffer(1, rate * 4.72, rate)
  const data = buffer.getChannelData(0)
  // Rotate and damp a phasor instead of computing sin and exp per sample.
  function ring(hz: number, level: number, decay: number, phase: number) {
    const angle = 2 * Math.PI * hz / rate, damp = Math.exp(-1 / (decay * rate))
    const c = Math.cos(angle) * damp, s = Math.sin(angle) * damp
    let x = Math.cos(phase) * level, y = Math.sin(phase) * level
    const end = Math.min(data.length, Math.ceil(rate * decay * 7))
    for (let i = 0; i < end; i++) {
      data[i] += y
      const next = x * c - y * s
      y = y * c + x * s
      x = next
    }
  }

  const fundamental = 440 * 2 ** ((pitch - 69) / 12)
  const partials = high ? [.96, .59, .32, .18, .078, .045, .017, .011, .009, .008, .009, .004]
    : [.91, .69, .39, .29, .18, .14, .032, .073, .048, .034, .021, .02, .014, .01, .007, .009, .006, .004]
  partials.forEach((gain, i) => {
    const n = i + 1, phase = .17 * n * i
    const f = fundamental * n * Math.sqrt(1 + (high ? .00088 : .00024) * (n * n - 1))
    const decay = (high ? 2.51 : 3.34) * n ** -1.17
    ring(f * .99954, gain * .68, decay * 1.62, phase)
    ring(f * 1.00054, gain * .32, decay * .77, phase + .21)
    ring(f * 1.0047, gain * (.11 + .066 * i), .106 / n ** .2, phase + .64)
  })
  ring(182, .077, .044, .35)
  ring(731, .055, .018, .9)
  ring(1477, .069, .014, 0)
  ring(2674, .044, .017, .6)
  for (let i = 0; i < rate; i++) data[data.length - 1 - i] *= i / rate
  return buffer
}
