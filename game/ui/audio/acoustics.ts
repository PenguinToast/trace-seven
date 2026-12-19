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
