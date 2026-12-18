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

type Passage = {
  band: Band, at: number, scene: Scene, change: Change, i: number, eighth: number,
  pair: number, lift: number, solo: boolean, quiet: boolean,
}

// Find the length of a note, including pickups between eighths.
function noteLength(line: Change[1], i: number, count: number) {
  let end = i + .5
  while (end < count && !line[end]) end += .5
  return end - i
}

function daybreak({ band, at, scene, change, i, eighth, pair, lift, solo, quiet }: Passage) {
  const [first, line, harmony, second = first] = change
  const chord = i < 8 ? first : second
  const n = i % 8, root = chord[0], half = eighth / 2
  const ice = scene === 'ice', moving = ice || scene === 'run'
  const soft = scene === 'story' || (!moving && (quiet || (lift < .34 && pair >= 2)))
  const full = lift >= .8 || moving
  const strength = scene === 'table' ? .47 : moving ? .94 : .69 + .25 * lift
  const { key, comp, riff, beat, clap, hat, drive } = band

  // Sixteenths lean back a little. Bend into the note after a
  // pickup. When the lead rests, pass that figure to the bass.
  for (const pos of [i, i + .5]) {
    const note = line[pos]
    if (!note) continue
    const time = pos === i ? at + .02 : at + half + .039
    const span = eighth * noteLength(line, pos, 16)
    const prev = line[pos - .5]
    if (solo) {
      const accent = prev ? .92 : span < eighth ? .68 : span < 2 * eighth ? .84 : .88
      const level = scene === 'home' ? 1 : moving ? .57 : .75
      key(time, note, level * accent, moving ? Math.min(span, eighth * 1.5) : span, prev)
      const lower = harmony?.[pos]
      if (lower && !moving) band.harmony(time, lower, level * accent, span)
    } else if (!soft && i < 6 && pair % 2 === 0) {
      riff(time, note - 12, prev ? .34 : .26, Math.min(span, eighth * 1.5), prev && prev - 12)
    }
  }
  if (soft) {
    if (!n) {
      comp(at, chord, .86, eighth * 7.4)
      riff(at, root, .42, eighth * 7)
    }
    return
  }

  // Anticipate the second chord by a sixteenth. Leave the
  // downbeat of that bar clear of the kick.
  if (!i || i === 7) {
    const time = i ? at + half + .028 : at
    const next = i ? second : first
    comp(time, next, .95, eighth * (full ? 5.75 : i ? 2.64 : 2.26))
    if (!ice) riff(time, next[0], .78, eighth * (i ? 2.94 : 2.1))
    beat(time, strength * (i ? 1.02 : 1.13))
  }
  if (n === 3) {
    if (!full) comp(at + .037, chord, .74, eighth * (i < 8 ? 3.62 : pair < 3 ? 1.13 : 4.28))
    if (!ice) riff(at + .016, root, .66, eighth * 1.64)
    beat(at + .013, strength * .79)
    if ((i === 11 && pair === 1) || (i === 3 && full)) beat(at + half + .031, strength * .38)
  }
  if (i === 13 && (pair < 3 || full)) comp(at + half + .032, chord, .54, eighth * 1.86)
  if (lift > .58 && (i === 6 || (i === 9 && !full)) && pair % 2 === 1)
    comp(at + half + .031, chord, .38, half)
  if (ice) {
    drive(at, root, [1, .52, .45, .98, .53, .78, .52, .53][n], n !== 3)
    if (n !== 3 && n !== 6) drive(at + half + .02, n === 1 || n === 7 ? root + 12 : root, .55, true)
    if (n === 3 || n === 6 || n === 7) band.pulse(at + half, chord[1] + (n === 7 ? 12 : 0), .61, true)
    if (n === 5) beat(at + half + .019, strength * .87)
  } else {
    if (i === 5 || i === 13) {
      const time = i === 5 ? at + half + .032 : at + .012
      const top = i === 5 ? root + 12 : chord[1]
      if (pair % 2 === 0 && i === 13) {
        riff(time, top, .45, half)
        riff(time + half + .01, root + 12, .42, eighth, top)
      } else riff(time, top, .41, eighth * 1.43)
      beat(time, strength * .55)
    }
    if (full && n === 4) beat(at + half + .032, strength * .61)
    if (i === 15 && pair < 3) riff(at + .014, root + 12, .28, half)
    if (moving && n % 2 === 0) band.pulse(at + half, chord[n === 2 ? 3 : 1], .51, true)
  }
  const fill = lift > .51 || moving
  if (n === 2 || n === 6) {
    if (!full && (lift < .34 || (n === 2 && (!fill || pair % 2 === 1))))
      band.rim(at + .047, .42 * strength)
    else if (i !== 14 || pair < 3 || moving) clap(at + .036, strength * (n === 2 ? .51 : .62))
  }
  if (fill && i === 12) clap(at + half + .042, strength * .19)
  if (full && n % 2 === 0) hat(at, (n === 4 ? .72 : .32) * strength)
  if (n % 2) hat(at + .022, (n === 3 || n === 7 ? .5 : .77) * strength, n === 3)
  if (i === 4 || i === 9 || (fill && (i === 1 || i === 13))) hat(at + half + .033, .45 * strength)
  if (i === 7 || i === 11) hat(at + half + .03, .44 * strength, i === 7)
  if (pair === 1 && fill && (i === 4 || i === 10)) band.rim(at + half, .27 * strength)
  if (pair === 3 && fill && i === 15) {
    clap(at + .023, .36 * strength)
    hat(at + half, .43 * strength)
  }
}

function lowOrbit({ band, at, scene, change, i, eighth, pair, lift, solo, quiet }: Passage) {
  const [chord, line, bass = {}] = change
  const n = i % 6, low = chord[0], half = eighth / 2
  const ice = scene === 'ice', moving = ice || scene === 'run'
  const story = scene === 'story', soft = quiet && !moving
  const strength = scene === 'table' ? .6 : moving ? 1 : .8 + .17 * lift
  const { pad, riff, key, beat, tom, hat, drive } = band

  if (!i) pad(at, chord, soft ? .71 : story ? .68 : .53 + .23 * lift, lift)
  for (const pos of [i, i + .5]) {
    const time = pos === i ? at : at + half
    const note = bass[pos]
    if (note) {
      const gap = noteLength(bass, pos, 12)
      const grace = bass[pos - .5]
      const prev = grace && Math.abs(grace - note) <= 2 ? grace : undefined
      const level = story ? .49 : ice ? .65 : .77 + .17 * lift
      const accent = !pos ? 1 : gap < 1 ? .68 : grace ? 1 : .72
      riff(time, note, level * accent, eighth * Math.min(gap, soft ? 3.7 : 1.7), prev)
    }
    const answer = line[pos]
    if (answer && solo) {
      const span = eighth * noteLength(line, pos, 12)
      const level = story ? .55 : moving ? .61 : scene === 'table' ? .64 : .58 + .33 * lift
      key(time, answer, level * (span > eighth ? 1 : .72), Math.min(span, 1.78))
    }
  }
  if (soft || story) return
  // Two kicks against the toms on alternating eighths. At the
  // lift the kick joins the toms for three beats to the bar.
  const cross = !ice && (lift > .75 || (pair === 2 && i >= 6))
  if (!n || (cross ? n === 2 || n === 4 : n === 3)) beat(at, (!n ? 1.12 : .85) * strength)
  if (!cross && (i === 10 || (moving && i === 4))) beat(at + half, .65 * strength)
  if (n === 2 || n === 4) tom(at, low + (n === 2 ? 19 : 12), (n === 2 ? .51 : .78) * strength)
  if (n === 1 || n === 4) hat(at + half, .71 * strength, n === 4)
  if (n === 3) band.backbeat(at + .008, (i === 3 ? .33 : .54) * strength)
  if (n === 5 || n === 0) hat(at + half, .33 * strength)
  if (n === 3 && pair % 2 === 1) tom(at + half, low + 24, .44 * strength)
  if (lift > .55 || moving) {
    if (n === 2 || n === 5) hat(at, .53 * strength)
    if (n === 2 || n === 3) hat(at + half, .35 * strength)
    if (n === 5 && cross) hat(at + half * 1.49, .23 * strength)
    if (pair % 2 && i === 11) {
      tom(at, low + 12, .55 * strength)
      tom(at + half, low + 7, .4 * strength)
    }
  }
  if (ice) {
    drive(at, low, [.86, .51, .64, .72, .47, .56][n], n !== 3)
    if (n !== 3) drive(at + half, n === 2 || n === 5 ? low + 12 : low, n === 1 ? .35 : .53, true)
    if (n === 1 || n === 4 || n === 5) band.pulse(at, chord[1] + 12, n === 5 ? .57 : .36, true)
  } else if (moving && (n === 0 || n === 2 || n === 5)) {
    band.pulse(at + half, chord[n === 5 ? 3 : 1], .37, true)
  }
}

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

  // At the table the accompaniment takes whole phrases by itself.
  // The newer pieces bring the lead back at their peak.
  const solo = ending ? Math.floor(finale / ending.changes.length) % 2 === 0
    : scene !== 'table' || part % 3 === 0 || (song !== 'theme' && lift === 1)
  if (!ending && (song === 'daybreak' || song === 'orbit')) {
    const play = song === 'daybreak' ? daybreak : lowOrbit
    play({ band, at, scene, change, i, eighth, pair, lift, solo, quiet: rests.includes(phrase) })
    return chord
  }

  const note = keys[i], reply = inner?.[i]
  const home = scene === 'home', running = scene === 'run', ice = scene === 'ice'
  const swing = song === 'transit' && n % 2 ? .041 : 0
  if (!i) band.pad(at, initial, ending && !finale ? .68 : scene === 'story' ? .8 : 1, lift, resolve)
  if (note && !running && !ice && solo) {
    const span = Math.min(song === 'orbit' ? 2.42 : 1.62, noteLength(keys, i, eighths) * eighth)
    // In the theme the struck note has the same long decay even when
    // another follows. Let the new leads linger on the result.
    const accent = song === 'theme' ? (i < 2 ? 1 : i > 10 ? .66 : .86)
      : song === 'transit' ? (n === 3 ? .73 : i > 11 ? .59 : i === 7 ? 1 : .88)
      : (i === 1 ? .97 : .62 + .17 * Math.min(1.86, span))
    band.key(at + swing, note, accent * (home ? 1 : .72), span)
  }
  if (ending || scene === 'story') return chord

  const low = chord[0], root = low + 12
  const voice = patterns[part % patterns.length][n]
  const pitch = voice ? chord[voice] : root
  const { beat, backbeat, hat, key, pulse, drive } = band

  if (home && song === 'transit' && pair === 3 && i === eighths - 4 &&
      dynamics[(section + 1) % phrases.length] > .80) band.swell(at, chord[2] + 12)
  if (!running && !ice && rests.includes(phrase)) return chord

  if (ice) {
    // Sixteenths signal rezzed ice. The rhythm keeps the song's
    // swing and lead. Thin it out at the end of a phrase.
    const night = song === 'transit'
    const fast = lift > .65, last = pair === 3 && i >= 12
    const onset = at + swing * .72
    if (!last || n % 2 === 0) {
      const level = .91 + .12 * lift
      const accent = [1, .49, .73, .88, .41, .58, .86, .36][n]
      const short = n !== 3 && n !== 6
      drive(onset, i === 14 ? chord[1] - 12 : low, accent * level, short)
      if (short && !last && (fast || n < 3 || i >= 7)) {
        const echo = i === 7 || i === 12 ? root : low
        drive(at + eighth / 2 + (night ? .017 : 0), echo, (echo === low ? .4 : .57) * level, true)
      }
    }
    if (night) {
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
    if (!n || i === 3 || i === 6 || i === 10 || (fast && i === 13)) beat(onset, n === 3 ? .69 : .94)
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
