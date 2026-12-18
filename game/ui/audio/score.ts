import { instruments } from './instruments.ts'

export type Scene = 'home' | 'story' | 'table' | 'run' | 'ice' | 'result'

// A two-bar change at 94 BPM. Chords are MIDI pitches, low bass then
// three sustained voices. Keys enter on numbered eighth notes (0–15).
const eighth = 30 / 94
const amAdd9 = [33, 48, 52, 59], dAdd9 = [38, 54, 57, 64], cMaj7 = [36, 52, 55, 59]
const gAdd9 = [31, 50, 57, 59], em7 = [40, 50, 55, 59], bm7 = [35, 50, 54, 57]
const dSus2 = [38, 50, 57, 64], aSus2 = [33, 52, 57, 59]

type Change = [chord: number[], keys: Partial<Record<number, number>>]
const theme: Change[] = [
  [amAdd9, { 1: 64, 4: 71, 6: 69, 13: 64 }],
  [dAdd9,  { 1: 66, 7: 62 }],
  [cMaj7,  { 1: 64, 4: 71, 6: 72, 13: 74 }],
  [em7,    { 0: 71, 7: 67, 10: 62 }],
]
const answer: Change[] = [
  [amAdd9, { 1: 64, 4: 71, 6: 69, 11: 76, 14: 74 }],
  [gAdd9,  { 1: 71, 7: 69, 10: 67 }],
  [bm7,    { 3: 62, 5: 66, 7: 69, 13: 66 }],
  [dSus2,  { 0: 64 }],
]
const bridge: Change[] = [
  [cMaj7,  { 0: 67, 7: 64, 9: 59, 14: 62 }],
  [gAdd9,  { 4: 69, 7: 67, 10: 59 }],
  [dAdd9,  { 0: 66, 6: 64, 11: 57 }],
  [em7,    { 3: 62, 6: 64, 12: 67 }],
]
const rise: Change[] = [
  [dAdd9,  { 0: 69, 5: 76, 9: 74, 13: 69 }],
  [em7,    { 1: 71, 10: 67, 13: 74 }],
  [cMaj7,  { 1: 79, 7: 76, 11: 71, 14: 67 }],
  [amAdd9, { 0: 69, 10: 64 }],
]
const coda: Change[] = [
  [aSus2,  { 4: 64, 9: 71 }],
  [amAdd9, { 0: 69 }],
  [dSus2,  { 4: 57, 9: 64 }],
  [aSus2,  {}],
]
const score = [theme, answer, bridge, rise, coda, theme, rise, answer]
const patterns = [
  [0, 1, 2, 0, 3, 1, 0, 2],
  [0, 3, 2, 0, 1, 2, 3, 1],
  [0, 2, 3, 1, 2, 1, 0, 3],
]

// Keep one clock through all scene changes. Alter the rhythm immediately,
// but let the harmony finish its phrase so short runs don't restart the tune.
export function createScore(ctx: BaseAudioContext, out: AudioNode) {
  let band: ReturnType<typeof instruments> | undefined
  let next = 0, step = 0
  let change = theme[0]

  function arrange(scene: Scene, at: number) {
    const { pad, key, pulse, drive, beat, hat } = band!
    const part = Math.floor(step / 64), bar = Math.floor(step / 16) % 4
    const phrase = score[part % score.length]
    const i = step % 16, n = step % 8
    if (!i) {
      change = scene === 'result' ? coda[bar] : phrase[bar]
      pad(at, change[0], scene === 'story' ? 0.8 : 1)
    }
    const [chord, keys] = change
    const note = keys[i]
    // Let the melody drop out for whole passages during long matches.
    if (note && scene !== 'run' && scene !== 'ice' && (scene !== 'table' || part % 3 === 0)) {
      const accent = i < 2 ? 1 : i > 10 ? 0.66 : 0.86
      key(at, note, accent * (scene === 'home' ? 1 : 0.72))
    }
    if (scene === 'result' || scene === 'story') return

    const pattern = patterns[part % patterns.length]
    const voice = pattern[n]
    const pitch = chord[voice] + (voice === 0 ? 12 : 0)
    if (scene === 'ice') {
      // A dry, syncopated bass against fragments of the run arpeggio.
      // Short notes leave room for the break and drop out as the ice passes.
      const root = chord[0] + 12, accent = n === 0 || n === 3 || n === 6
      drive(at, root + (n === 6 ? 12 : 0), accent ? 1 : 0.53)
      if (n === 2 || n === 5 || i === 15) drive(at + eighth / 2, root, 0.46)
      if (n === 1 || n === 4 || n === 7) pulse(at, pitch + 12, n === 7 ? 0.32 : 0.41, true)
      if (!n || n === 4 || i === 11) beat(at, n ? 0.77 : 1)
      if (n % 2) hat(at + 0.012, n === 3 ? 0.45 : 0.8)
    } else if (scene === 'run') {
      pulse(at, pitch, n % 3 === 0 ? 1 : 0.58, true)
      if (!n || n === 4 || i === 11) beat(at, n ? 0.68 : 1)
      if (n % 2) hat(at + 0.018, n === 3 ? 0.45 : 0.8)
      if (i === 6 || i === 15) pulse(at + eighth / 2, pitch + 12, 0.4, true)
    } else if (phrase !== coda) {
      if (!n || n === 3 || n === 6) pulse(at, pitch, n ? 0.34 : 0.57, false)
      if (scene === 'home' && part % 3 !== 2) {
        if (!n || i === 11) beat(at, 0.5)
        if (n === 4) hat(at + 0.024, 0.54)
      }
    }
  }

  return {
    tick(scene: Scene) {
      if (!band) band = instruments(ctx, out, eighth)
      const now = ctx.currentTime
      // Skip late beats without doubling the pad or skipping a chord change.
      if (step % 16 && next < now) {
        const missed = Math.min(16 - step % 16, Math.floor((now - next) / eighth))
        step += missed
        next += missed * eighth
      }
      next = Math.max(next, now + 0.015)
      if (next < now + 0.2) {
        arrange(scene, next)
        step++
        next += eighth
      }
      // Wake once per eighth, with time for the main thread to get busy.
      // Always measure from the audio clock so late timers don't accumulate.
      return (next - now - 0.15) * 1000
    },
    stop() {
      band?.stop()
      band = undefined
      step -= step % 16
      next = 0
    },
  }
}
