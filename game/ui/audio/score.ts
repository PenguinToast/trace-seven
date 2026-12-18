import { hz, instruments } from './instruments.ts'
import { endings, nextTrack, tracks, type Change, type Soundtrack, type Track } from './music.ts'

export type Scene = 'home' | 'story' | 'table' | 'run' | 'ice' | keyof typeof endings
type Band = ReturnType<typeof instruments>
type Ending = { first: number; changes: Change[] }

const patterns = [
  [0, 1, 2, 0, 3, 1, 0, 2],
  [0, 3, 2, 0, 1, 2, 3, 1],
  [0, 2, 3, 1, 2, 1, 0, 3],
]

function arrange(band: Band, scene: Scene, song: Track, step: number, at: number, ending?: Ending) {
  const { phrases, rests, dynamics, eighths, bpm } = tracks[song]
  const eighth = 30 / bpm
  const part = Math.floor(step / (4 * eighths))
  const section = part % phrases.length, phrase = phrases[section]
  const pair = Math.floor(step / eighths) % 4
  const i = step % eighths, n = i % (eighths / 2)
  const finale = ending ? Math.floor((step - ending.first) / eighths) : 0
  const change = ending ? ending.changes[finale % ending.changes.length] : phrase[pair]
  const lift = ending ? .41 : dynamics[section]
  const [initial, keys, inner, resolve] = change
  const chord = i >= eighths / 2 && resolve ? resolve : initial
  const note = keys[i], reply = inner?.[i]
  const home = scene === 'home', running = scene === 'run', ice = scene === 'ice'
  const swing = song === 'transit' && n % 2 ? .041 : 0

  if (!i) band.pad(at, initial, ending && !finale ? .68 : scene === 'story' ? .8 : 1, lift, resolve)

  // At the table the accompaniment takes whole phrases by itself.
  // Bring back the melody for the peak of each variation.
  const solo = ending ? Math.floor(finale / ending.changes.length) % 2 === 0
    : scene !== 'table' || part % 3 === 0 || (song !== 'theme' && lift === 1)
  if (note && !running && !ice && solo) {
    let end = i + 1
    while (end < eighths && !keys[end]) end++
    const span = Math.min(song === 'orbit' ? 2.42 : 1.62, (end - i) * eighth)
    // In the theme the struck note has the same long decay even when
    // another follows. Lean into held notes in the two variations.
    const accent = song === 'theme' ? (i < 2 ? 1 : i > 10 ? .66 : .86)
      : song === 'transit' ? (n === 3 ? .73 : i > 11 ? .59 : i === 7 ? 1 : .88)
      : (i === 1 ? .97 : .62 + .17 * Math.min(1.86, span))
    band.key(at + swing, note, accent * (home ? 1 : .72), span)
  }
  if (ending || scene === 'story') return chord

  const low = chord[0], root = low + 12
  const voice = patterns[part % patterns.length][n]
  const pitch = voice ? chord[voice] : root
  // With the melody at rest, let the pulse recall a line in a
  // lower register every other change.
  const shadow = note && !solo && pair % 2 === part % 2 ? note - 12 : undefined
  const { beat, backbeat, hat, key, pulse, drive } = band

  if (home && song === 'transit' && pair === 3 && i === eighths - 4 &&
      dynamics[(section + 1) % phrases.length] > .80) band.swell(at, chord[2] + 12)
  if (!running && !ice && rests.includes(phrase)) return chord

  if (song === 'orbit') {
    // A pulse crossing the two groups of three. On a run each
    // pair becomes a rolling six-note figure.
    const moving = running || ice
    const fast = home && lift > .72
    const tone = [root, chord[2], i < 6 ? chord[1] : chord[3], root, chord[1], i < 6 ? chord[3] : chord[2]][n]
    if (ice) {
      drive(at, low, [.94, .41, .66, .82, .59, .46][n], n !== 0 && n !== 3)
      if (n === 1 || n === 4 || n === 5) drive(at + eighth / 2, n === 5 ? root : low, .41, true)
      if (n === 2 || n === 5) pulse(at, tone + 12, .42, true)
    } else if (shadow) {
      pulse(at, shadow, .61, true)
    } else if (running || !n || i === 5 || i === 9 || n === 2 || (fast && n === 4)) {
      const accent = [.81, .44, .51, .76, .36, .52][n]
      pulse(at, tone, accent * (running ? 1 : fast ? .81 : .65), running)
      if (fast && (i === 5 || i === 8 || (i === 9 && lift === 1)))
        pulse(at + eighth / 2, tone + 12, .28, true)
    }
    if (moving) {
      if (note) key(at, note, ice ? .48 : .56, eighth)
      if (!n || n === 3 || i === 8) beat(at, n ? .78 : 1)
      if (n === 2 || n === 5) hat(at, .46, n === 5)
    } else if (home) {
      if (!i || i === 5 || i === 6 || (fast && i === 9)) beat(at, !n ? .63 : .41)
      if (i === 3 || (lift > .58 && i === 9)) hat(at + .026, i === 3 ? .38 : .32, fast && i === 3)
      if (pair % 2 === 0 && (i === 10 || i === 11)) hat(at, i === 10 ? .34 : .22)
      if (fast && n === 2) hat(at + eighth / 2, .19)
    }
  } else if (ice) {
    // Sixteenths signal rezzed ice. The rhythm keeps the song's
    // swing and lead. Thin it out at the end of a phrase.
    const day = song === 'daybreak', night = song === 'transit'
    const fast = lift > .65, last = pair === 3 && i >= 12
    const onset = at + swing * .72
    if (!last || n % 2 === 0) {
      const level = .91 + .12 * lift
      const accent = [1, .49, .73, .88, .41, .58, .86, .36][n]
      const short = n !== 3 && n !== 6
      drive(onset, i === 14 ? chord[1] - 12 : low, accent * level, short)
      if (short && !last && (fast || n < 3 || i >= 7)) {
        const echo = day && i === 7 ? chord[1] : i === 7 || i === 12 || (day && n === 1) ? root : low
        drive(at + eighth / 2 + (night ? .017 : 0), echo, (echo === low ? .4 : .57) * level, true)
      }
    }
    if (day) {
      if (note) key(at, note, i < 9 ? .59 : .48, eighth)
      if (n === 2 || n === 6) pulse(at, chord[n === 2 ? 1 : 2], .52, true)
    } else if (night) {
      if (note) key(at + swing, note, n === 3 ? .48 : .59, eighth)
      if (!last && (n === 1 || n === 5)) {
        band.rim(at, n === 1 ? .35 : .24)
        band.rim(at + eighth / 2 + .035, n === 1 ? .21 : .27)
        if (i === 13) band.rim(at + eighth * .9, .14)
      }
      if (i === 6 || i === 10 || i === 14) band.chop(at, chord, .41)
    } else {
      if (note) key(at + .014, note, .51, eighth)
      if (n === 2 || n === 5 || i === 11 || i === 14) pulse(at + eighth / 2, pitch + 12, n === 5 ? .31 : .38, true)
    }
    if (!n || i === 3 || i === 6 || i === 10 || (fast && i === 13)) beat(onset, n === 3 ? .69 : day ? .81 : .94)
    if (n === 4) backbeat(at + .012, night ? .59 : .27)
    if (n % 2 && !last) hat(onset + .007, n === 7 ? .51 : .38, n === 7)
    if (i === 10 || (last && i === 15)) hat(at + eighth / 2, .46)
  } else if (song === 'transit') {
    // Pairs of rim taps over a swung bass. Move the snare from half
    // time to two and four as the train picks up speed.
    const fast = running || lift > .8, last = pair === 3 && i >= 8
    const strength = running ? 1 : home ? .91 : .64
    if (!i || i === 3 || i === 7 || i === 11 || (fast && i === 14)) {
      const bass = i === 11 ? chord[1] - 12 : fast && (i === 3 || i === 14) ? root : low
      const accent = !i ? .87 : i === 7 ? .74 : i === 14 ? .41 : .57
      band.stride(at + swing, bass, accent * strength, !i || i === 7 ? 2 * eighth : eighth)
    }
    if (i === 13 && !last && !fast) band.stride(at + swing, root, .32 * strength, eighth)
    if (reply) key(at + swing, reply, running ? .64 : .45, eighth)
    if (running && note) key(at + swing, note, .66, eighth)
    if (i === 6 || i === 10 || (fast && n === 1) || (i === 14 && !last))
      band.chop(at + swing, chord, strength * (i === 6 || i === 14 ? .46 : .28))
    if (home || running) {
      if (!i || i === 7 || i === 11 || (fast && (i === 4 || i === 9 || i === 13)))
        beat(at + swing, (i === 11 || i === 9 ? .71 : 1) * (running ? .84 : .73))
      if (!last || running) {
        if (fast ? n === 2 || n === 6 : n === 4) backbeat(at + .017, running ? .56 : fast ? .45 : .51)
        if (n % 2) hat(at + swing, (n === 5 ? .51 : n === 7 ? .41 : .29) * (fast ? 1 : .79), fast && n === 5)
      }
      if (!last && (n === 1 || (fast && n === 5))) {
        band.rim(at + .005, i < 8 ? .22 : .29)
        band.rim(at + eighth / 2 + .038, i < 8 ? .13 : .21)
      }
      if ((pair === 1 && i === 15) || (fast && n === 3)) hat(at + eighth * .6, .27)
    }
  } else if (song === 'daybreak') {
    // Offbeat replies to the keys. Save the continuous pulse for
    // a run and let the echoes fill the gaps everywhere else.
    if (running) {
      pulse(at, pitch, !n || n === 5 ? .9 : .49, true)
      if (note) key(at, note, .51, eighth)
      if (!n || n === 5 || i === 11) beat(at, n ? .72 : 1)
      if (n % 2) hat(at + .012, n === 3 ? .6 : .37)
    } else {
      if (shadow) pulse(at, shadow, .52, true)
      else if (!i || i === 5 || i === 10 || i === 13 || (lift > .5 && !n))
        pulse(at, !n ? root : chord[i === 10 ? 2 : 1], !n ? .61 : .41, false)
      if (lift > .59 && i >= 8 && n % 2 && !note)
        pulse(at + .023, chord[n === 3 || n === 7 ? 2 : 1] + 12, (n === 5 ? .47 : .31) * lift, true)
      if (home && lift > .34) {
        if (!i || i === 8 || (i === 11 && lift > .7)) beat(at, .57)
        if (n === 4) hat(at + .018, i === 4 ? .44 : .34, i === 12 && pair !== 3)
        if (lift > .58 && (i === 5 || (i === 15 && pair % 2 === 0))) hat(at + eighth / 2, .23 * lift)
        if (lift > .79 && (i === 4 || i === 12)) beat(at, .38)
      }
    }
  } else if (running) {
    // Original run. The sequencer takes the place of the keys.
    pulse(at, pitch, n % 3 === 0 ? 1 : .58, true)
    if (!n || n === 4 || i === 11) beat(at, n ? .68 : 1)
    if (n % 2) hat(at + .018, n === 3 ? .45 : .8)
    if (i === 6 || i === 15) pulse(at + eighth / 2, pitch + 12, .4, true)
  } else {
    // Trace Seven. The sparse 3 + 3 + 2 figure underneath the
    // original theme. Let the beat and melody rest independently.
    if (!n || n === 3 || n === 6) pulse(at, pitch, n ? .34 : .57, false)
    if (home && part % 3 !== 2) {
      if (!n || i === 11) beat(at, .5)
      if (n === 4) hat(at + .024, .54)
    }
  }
  return chord
}

// A short action phrase can borrow a note and its open fifth from
// the chord, including inversions. Fold the root into D3 through C♯4.
function cuePitch(chord: number[]) {
  const root = chord.find(p => chord.some(n => n % 12 === (p + 7) % 12))
  return root === undefined ? 220 : hz(50 + (root - 2) % 12)
}

export function createScore(ctx: BaseAudioContext, out: AudioNode, opening: () => Track = () => 'theme') {
  let band: Band | undefined, track: Track | undefined
  let ending: Ending | undefined, chord: number[] | undefined
  let next = 0, step = 0

  return {
    harmony: () => chord ? cuePitch(chord) : 220,
    tick(scene: Scene, choice: Soundtrack = 'cycle') {
      const now = ctx.currentTime
      if (!track) track = choice === 'cycle' ? opening() : choice
      const { bpm, eighths, phrases } = tracks[track]
      let eighth = 30 / bpm
      // Skip late beats without doubling the pad or skipping a chord change.
      if (step % eighths && next < now) {
        const missed = Math.min(eighths - step % eighths, Math.floor((now - next) / eighth))
        step += missed
        next += missed * eighth
      }
      next = Math.max(next, now + .015)
      if (next < now + .2) {
        const ended = step > 0 && step % (phrases.length * 4 * eighths) === 0
        const wanted = choice === 'cycle' ? (ended ? nextTrack(track) : track) : choice
        const result = scene === 'win' || scene === 'loss' ? endings[scene] : undefined
        if (wanted !== track || result !== ending?.changes) {
          // A result changes the harmony on the next eighth. Runs and
          // encounters change only the rhythm and preserve the downbeat.
          band?.stop(result ? .42 : choice === 'cycle' && ended ? 1.45 : .54)
          band = undefined
          step = wanted !== track ? 0 : step - step % eighths
          ending = result ? { first: step, changes: result } : undefined
          track = wanted
          eighth = 30 / tracks[track].bpm
        }
        if (!band) {
          band = instruments(ctx, out, eighth, track)
          // If first-time setup was slow, give input a turn before
          // scheduling the first bar.
          if (ctx.currentTime - now > .008) return 0
          next = Math.max(next, ctx.currentTime + .015)
        }
        chord = arrange(band, scene, track, step, next, ending)
        step++
        next += eighth
      }
      return (next - ctx.currentTime - .15) * 1000
    },
    stop() {
      band?.stop()
      band = undefined
      chord = undefined
      if (track) step -= step % tracks[track].eighths
      next = 0
    },
  }
}
