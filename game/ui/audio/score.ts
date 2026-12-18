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

// Runs and encounters change the groove on the next eighth. The chord,
// tempo and position in the piece survive scene changes.
export function createScore(ctx: BaseAudioContext, out: AudioNode, opening: () => Track = () => 'theme') {
  let band: ReturnType<typeof instruments> | undefined
  let track: Track | undefined
  let next = 0, step = 0
  let change = coda[0]

  function arrange(scene: Scene, song: Track, eighth: number, at: number) {
    const { pad, key, pulse, drive, beat, hat, backbeat, pick, stride } = band!
    const { phrases, rests } = tracks[song]
    const part = Math.floor(step / 64), bar = Math.floor(step / 16) % 4
    const phrase = phrases[part % phrases.length]
    const i = step % 16, n = step % 8
    if (!i) {
      change = scene === 'result' ? coda[bar] : phrase[bar]
      pad(at, change[0], scene === 'story' ? 0.8 : 1)
    }
    const [chord, keys, inner] = change
    const note = keys[i]
    const home = scene === 'home', running = scene === 'run'
    const night = song === 'transit', day = song === 'daybreak'
    const swing = night && n % 2 ? .038 : 0
    // At the table the inner line carries entire passages by itself.
    const solo = scene !== 'table' || part % 3 === 0
    if (note && !running && scene !== 'ice' && solo) {
      let end = i + 1
      while (end < 16 && !keys[end]) end++
      const span = Math.min(1.62, (end - i) * eighth)
      // Lean into the long notes. Ease up on a pickup or a high note
      // so the crest of a phrase doesn't jump out of the accompaniment.
      const accent = day ? (.57 + .26 * span) * (note >= 77 ? .82 : 1)
        : night ? (i % 8 === 3 ? .76 : i > 10 ? .68 : .96)
        : i < 2 ? 1 : i > 10 ? .66 : .86
      key(at + swing, note, accent * (home ? 1 : .72), span)
    }
    if (scene === 'result' || scene === 'story') return

    const voice = patterns[part % patterns.length][n]
    const pitch = chord[voice] + (voice === 0 ? 12 : 0)
    const root = chord[0] + 12
    if (scene === 'ice') {
      // Keep the dry bass as a recognizable warning in every piece.
      const accent = n === 0 || n === 3 || n === 6
      drive(at, root + (n === 6 ? 12 : 0), accent ? 1 : .53)
      if (n === 2 || n === 5 || i === 15) drive(at + eighth / 2, root, .46)
      if (n === 1 || n === 4 || n === 7) {
        const strength = n === 7 ? .32 : .41
        if (day) pick(at, inner?.[i] ?? pitch + 12, strength)
        else if (night) key(at, inner?.[i] ?? pitch + 12, strength, eighth)
        else pulse(at, pitch + 12, strength, true)
      }
      if (!n || n === 4 || i === 11) beat(at, n ? .77 : 1)
      if (n % 2) hat(at + .012, n === 3 ? .45 : .8)
      return
    }
    if (!running && rests.includes(phrase)) return

    const reply = inner?.[i]
    if (night) {
      // The same 3 + 4 + 1 rhythm as the descending mallet figure.
      // Let the bass answer in the second bar, leaving the high notes bare.
      const lift = part % 8 === 2 || part % 8 === 5
      if (!n || i === 3 || i === 7 || i === 11 || (running && i === 14)) {
        const bass = i === 11 ? chord[1] : root
        const accent = !n ? .82 : n === 7 || reply === bass ? .37 : .61
        stride(at + swing, bass, accent * (running ? 1 : home ? .85 : .65))
      }
      if (reply) key(at + swing, reply, running ? .62 : .48, eighth)
      if (running || home) {
        if (!n || i === 11 || (running && n === 6)) beat(at + swing, running ? .88 : .58)
        if (n === 4 && (running || bar !== 3 || i < 8)) backbeat(at + .024, running ? .76 : .41)
        if (n % 2 && (running || (bar !== 3 && (lift || i >= 8))))
          hat(at + swing, (n === 3 ? .5 : 1) * (running ? .54 : .29))
      }
      if (running && !reply) {
        if (note) key(at + swing, note, .63, eighth)
        else if (n === 1 || n === 5 || n === 6) pulse(at + swing, pitch, .49, true)
      }
    } else if (day) {
      if (reply) {
        const accent = i === 0 ? .49 : i === 1 ? .56 : i === 2 ? .65 : .45
        pick(at, reply, accent * (scene === 'table' && solo ? .77 : 1))
      }
      if (running) {
        // Play the tune as shorter strokes. The thumb fills the gaps
        // on the lower strings while the original pickups stay in place.
        if (note) pick(at, note, .63)
        else if (!reply && n !== 7) pick(at, n % 2 ? chord[1] : root, n ? .45 : .69)
        if (!n || i === 3 || i === 11) beat(at, n ? .59 : .82)
        if (n === 2 || n === 6) backbeat(at + .012, n === 6 ? .55 : .42)
        if (n % 2) hat(at + .018, n === 5 ? .38 : .25)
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
