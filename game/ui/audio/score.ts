import { hz, instruments } from './instruments.ts'
import { endings, nextTrack, tracks, type Change, type Soundtrack, type Track } from './music.ts'

export type Scene = 'home' | 'story' | 'table' | 'run' | 'ice' | keyof typeof endings
type Band = ReturnType<typeof instruments>
type Ending = { first: number; changes: Change[] }

const patterns = [
  [0, 1, 2, 0, 3, 1, 0, 2],
  [0, 3, 2, 0, 1, 2, 3, 1],
  [0, 2, 3, 0, 3, 1, 0, 3],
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
  // Always bring back the melody at the high point of the piece.
  const solo = ending ? Math.floor(finale / ending.changes.length) % 2 === 0
    : scene !== 'table' || part % 3 === 0 || lift === 1
  if (note && !running && !ice && solo) {
    let end = i + 1
    while (end < eighths && !keys[end]) end++
    const span = Math.min(song === 'orbit' ? 2.42 : 1.62, (end - i) * eighth)
    let accent = i < 2 ? .98 : i > 10 ? .67 : .87, offset = swing
    if (song === 'daybreak') {
      accent = (.60 + .227 * span) * (i >= 12 || (!i && pair === 3) ? .82 : 1)
      // Let the right hand trail the bass, especially on held notes.
      offset = !n ? .07 : i === 13 ? .092 : i === 3 ? .031 : .013
    } else if (song === 'transit') {
      accent = n === 3 ? .73 : i > 11 ? .59 : i === 7 ? 1 : .88
    } else if (song === 'orbit') {
      accent = Math.min(.99, .65 + .22 * span)
    }
    band.key(at + offset, note, accent * (home ? 1 : .72), span)
  }
  if (ending || scene === 'story') {
    // Keep the pickup into Daybreak's melody even behind dialogue.
    if (song === 'daybreak' && !keys[0] && i < 3 && reply) band.piano(at + .018, reply, .31 + .06 * i)
    return chord
  }

  const low = chord[0], root = low + 12
  const voice = patterns[part % patterns.length][n]
  const pitch = voice ? chord[voice] : root
  const { beat, backbeat, hat, key, pulse, drive } = band

  if (home && song !== 'daybreak' && pair === 3 && i === eighths - 4 &&
      dynamics[(section + 1) % phrases.length] > .80) band.swell(at, chord[2] + 12)
  if (!running && !ice && rests.includes(phrase)) return chord

  if (song === 'orbit') {
    // The same pulse in groups of three, even at a rezzed piece of ice.
    const moving = running || ice, full = moving || (home && lift > .75)
    if (ice) {
      drive(at, low, [.97, .41, .66, .83, .59, .46][n], n !== 0 && n !== 3)
      if (n === 1 || n === 4 || n === 5) drive(at + eighth / 2, n === 5 ? root : low, .41, true)
      if (note) band.bow(at, note, .36 + .13 * lift)
      else if (!n || n === 5) band.bow(at, pitch, n ? .29 : .41)
    } else if (running || lift > .75 || (lift > .5 && (n % 3 === 0 || n === 5))) {
      const accent = [.66, .34, .45, .56, .36, .41][n]
      const voice = [root, chord[1], chord[2], chord[1], chord[2], chord[3]][n]
      band.bow(at, voice, accent * (full ? .94 : home ? .61 : .49))
    }
    if (moving || (home && (lift > .49 || !pair))) {
      if (!i || (i === 9 && !pair)) band.tom(at, i ? .42 : .91)
      else if (full && (i === 5 || i === 6 || i === 8 || i === 9))
        band.tom(at, i === 6 ? .72 : i === 9 ? .42 : .26)
      if (moving && n === 3) backbeat(at, .41)
      if (moving && (n === 2 || n === 5)) hat(at, .38, n === 5)
    }
    if (reply) band.signal(at + .025, reply, (i % 6 ? .4 : .54) * (scene === 'table' ? .76 : 1))
    if (running && note) key(at, note, .69, eighth)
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
      if (note) key(at + .019, note, i < 9 ? .64 : .52, eighth)
      else if (reply) band.piano(at, reply, i < 3 ? .51 : .39, eighth)
      else if (n === 2 || n === 6) band.piano(at, chord[1], .49, eighth)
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
    if (n === 4) backbeat(at + .012, day ? .51 : .59)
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
    if (!running && (!i || (i === 8 && lift > .72))) band.piano(at, root, home ? (i ? .44 : .56) : .38, 1.53)
    if (reply) {
      const accent = i <= 2 && !keys[0] ? [.51, .61, .67][i] : i === 14 ? .37 : .44 + .034 * (n % 4)
      band.piano(at + (!i ? .057 : i > 7 ? .036 : .012), reply, accent * (scene === 'table' && solo ? .77 : 1))
    }
    if (running) {
      if (note) band.piano(at, note, .63)
      else if (!reply && n !== 7) band.piano(at, n % 2 ? chord[1] : root, n ? .45 : .69, eighth)
      if (!n || n === 3) beat(at, n ? .59 : .82)
      if (n === 2 || n === 6) backbeat(at + .012, n === 6 ? .55 : .42)
      if (n % 2) hat(at + .018, n === 5 ? .38 : .25)
    }
  } else {
    // The theme's sequencer in groups of 3 + 3 + 2.
    const fast = running || lift > .8
    if (!n || n === 3 || n === 6) {
      const voice = n === 3 ? chord[1] : n === 6 ? chord[fast ? 3 : 2] : root
      pulse(at, voice, (!n ? .6 : n === 3 ? .51 : .41) * (running ? 1.25 : home ? 1 : .78), running)
    }
    if (fast || (home && (i >= 8 || lift > .45))) {
      if (n === 1 || n === 4 || n === 7) pulse(at, root, .36, running)
      if (n === 2 || n === 5 || (fast && n === 7)) pulse(at + .013, pitch + 12, (fast ? .49 : .28) * (note ? .55 : 1), true)
      if (fast && (n === 3 || n === 5 || n === 6)) pulse(at + eighth / 2, chord[n === 3 ? 3 : 2] + 12, .33, true)
    }
    if (running && note) key(at, note, .59, eighth)
    if (running || (home && lift >= .45)) {
      if (!n || i === 11 || (fast && !(n % 2))) beat(at, running ? .8 : fast ? .61 : .57)
      if (fast ? n === 2 || n === 6 : i === 12) backbeat(at + .021, fast ? .39 : .27)
      if (n % 2 && (fast || lift > .6)) hat(at + .026, n === 5 ? .41 : .24, (n === 1 || n === 5) && fast)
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
          // building the piano strings and scheduling the first bar.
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
