import { instruments } from './instruments.ts'
import { coda, tracks, type Track } from './music.ts'

export type Scene = 'home' | 'story' | 'table' | 'run' | 'ice' | 'result'
export type Soundtrack = 'cycle' | Track

export function nextTrack(last: string | null): Track {
  return last === 'theme' ? 'transit' : last === 'transit' ? 'daybreak' : 'theme'
}

const patterns = [
  [0, 1, 2, 0, 3, 1, 0, 2],
  [0, 3, 2, 0, 1, 2, 3, 1],
  [0, 2, 3, 1, 2, 1, 0, 3],
]
const picking = [0, 1, 2, 3, 1, 3, 2, 1, 0, 2, 3, 2, 3, 1, 2, 3]

// Runs and encounters change the groove on the next eighth. The chord,
// tempo and position in the piece survive scene changes.
export function createScore(ctx: BaseAudioContext, out: AudioNode, opening: () => Track = () => 'theme') {
  let band: ReturnType<typeof instruments> | undefined
  let track: Track | undefined
  let next = 0, step = 0
  let change = coda[0]

  function arrange(scene: Scene, song: Track, eighth: number, at: number) {
    const { pad, key, pulse, drive, beat, hat, backbeat, pick } = band!
    const { phrases, rest } = tracks[song]
    const part = Math.floor(step / 64), bar = Math.floor(step / 16) % 4
    const phrase = phrases[part % phrases.length]
    const i = step % 16, n = step % 8
    if (!i) {
      change = scene === 'result' ? coda[bar] : phrase[bar]
      pad(at, change[0], scene === 'story' ? 0.8 : 1)
    }
    const [chord, keys] = change
    const note = keys[i]
    const home = scene === 'home', running = scene === 'run'
    const night = song === 'transit', day = song === 'daybreak'
    const swing = night && n % 2 ? .038 : 0
    // Leave the lead out for whole passages at the table.
    if (note && !running && scene !== 'ice' && (scene !== 'table' || part % 3 === 0)) {
      const accent = i < 2 ? 1 : i > 10 ? .66 : .86
      key(at + swing, note, accent * (home ? 1 : .72))
    }
    if (scene === 'result' || scene === 'story') return

    const voice = day ? picking[i] : patterns[part % patterns.length][n]
    const pitch = chord[voice] + (voice === 0 ? 12 : 0)
    const root = chord[0] + 12
    if (scene === 'ice') {
      // Keep the dry bass as a recognizable warning in every piece.
      const accent = n === 0 || n === 3 || n === 6
      drive(at, root + (n === 6 ? 12 : 0), accent ? 1 : .53)
      if (n === 2 || n === 5 || i === 15) drive(at + eighth / 2, root, .46)
      if (n === 1 || n === 4 || n === 7) pulse(at, pitch + 12, n === 7 ? .32 : .41, true)
      if (!n || n === 4 || i === 11) beat(at, n ? .77 : 1)
      if (n % 2) hat(at + .012, n === 3 ? .45 : .8)
      return
    }
    if (!running && phrase === rest) return

    if (night) {
      // Half-time, with a swung bass pickup before the backbeat.
      if (!n || n === 3 || i === 13 || (running && n === 7))
        pulse(at + swing, root + (n === 3 ? 12 : 0), (n ? .53 : .84) * (running ? 1 : .76), false)
      if (running || home) {
        if (!n || i === 11 || (running && n === 6)) beat(at + swing, running ? .86 : .53)
        if (n === 4) backbeat(at + .02, running ? .84 : .52)
        if (n % 2) hat(at + swing, running ? .54 : .29)
      }
      if (running && n !== 0 && n !== 3) pulse(at + swing, pitch, n % 2 ? .5 : .73, true)
      if (running && n === 6) pulse(at + eighth / 2, pitch + 12, .39, true)
    } else if (day) {
      // Fingerpicked strings beneath the sustained lead. Double the
      // high notes on a run and bring in a light two-and-four backbeat.
      if (running || n === 0 || n === 2 || n === 5 || (home && n === 7)) {
        const high = i === 5 || i === 13 || (n === 7 && bar % 2 === 0)
        const accent = !n ? 1 : n === 7 ? .39 : high ? .48 : .71
        pick(at, pitch + (high ? 12 : 0), accent * (running ? .96 : home ? .79 : .62))
      }
      if (running) {
        if (!n || n === 3 || i === 12) beat(at, n ? .64 : .88)
        if (n === 2 || n === 6) backbeat(at, .62)
        if (n % 2) hat(at + .016, n === 5 ? .46 : .31)
        if (n === 1 || n === 5) pick(at + eighth / 2, chord[1] + 12, .32)
      }
    } else if (running) {
      pulse(at, pitch, n % 3 === 0 ? 1 : 0.58, true)
      if (!n || n === 4 || i === 11) beat(at, n ? 0.68 : 1)
      if (n % 2) hat(at + 0.018, n === 3 ? 0.45 : 0.8)
      if (i === 6 || i === 15) pulse(at + eighth / 2, pitch + 12, 0.4, true)
    } else {
      if (!n || n === 3 || n === 6) pulse(at, pitch, n ? 0.34 : 0.57, false)
      if (home && part % 3 !== 2) {
        if (!n || i === 11) beat(at, 0.5)
        if (n === 4) hat(at + 0.024, 0.54)
      }
    }
  }

  return {
    tick(scene: Scene, choice: Soundtrack = 'cycle') {
      const now = ctx.currentTime
      if (!track) track = choice === 'cycle' ? opening() : choice
      let eighth = 30 / tracks[track].bpm
      // Skip late beats without doubling the pad or skipping a chord change.
      if (step % 16 && next < now) {
        const missed = Math.min(16 - step % 16, Math.floor((now - next) / eighth))
        step += missed
        next += missed * eighth
      }
      next = Math.max(next, now + 0.015)
      if (next < now + 0.2) {
        const ended = step > 0 && step % (tracks[track].phrases.length * 64) === 0
        const wanted = choice === 'cycle' ? (ended ? nextTrack(track) : track) : choice
        if (wanted !== track) {
          // Bridge to the new tempo on the same downbeat. The outgoing
          // pad decays under the new one. Manual picks get a quicker fade.
          band?.stop(choice === 'cycle' ? 1.45 : .54)
          band = undefined
          track = wanted
          eighth = 30 / tracks[track].bpm
          step = 0
        }
        band ??= instruments(ctx, out, eighth, track)
        arrange(scene, track, eighth, next)
        step++
        next += eighth
      }
      // Wake once per eighth and measure from the audio clock.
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
