import { room, tap } from './acoustics.ts'
import { tracks, type Track } from './music.ts'

export const hz = (pitch: number) => 440 * 2 ** ((pitch - 69) / 12)

export function instruments(ctx: BaseAudioContext, out: AudioNode, eighth: number, track: Track) {
  const theme = track === 'theme'
  const day = track === 'daybreak', night = track === 'transit', orbit = track === 'orbit'
  function bus(output: AudioNode, level = 1) {
    const node = ctx.createGain()
    node.gain.value = level
    node.connect(output)
    return node
  }

  const master = bus(out, theme ? 1.19 : 1.27)
  const melody = bus(master), drums = bus(master)
  const backdrop = bus(master), wash = bus(backdrop)
  // The original keys ring into two tape delays. The other pieces
  // keep that space around the keys and add a little room to the tails.
  const verb = theme ? undefined : room(ctx, 'music')
  if (verb) {
    verb.connect(master)
    melody.connect(bus(verb, night ? .39 : orbit ? .47 : .53))
    drums.connect(bus(verb, .23))
    wash.connect(bus(verb, .21))
  }
  // Low Orbit spaces the two echoes two and three eighths apart.
  const offsets = orbit ? [2, 3.01] : [1.5, day ? 2.51 : 2.01]
  const space = offsets.map((delay, i) => {
    const pan = ctx.createStereoPanner()
    pan.pan.value = (i ? 1 : -1) * (theme ? .72 : .78)
    pan.connect(wash)
    const tape = ctx.createDelay(orbit ? 1.1 : 1)
    tape.delayTime.value = eighth * delay
    const echo = bus(pan, theme ? .31 : night ? .29 : orbit ? .53 : .37)
    const filter = ctx.createBiquadFilter()
    filter.frequency.value = night ? 2200 : orbit ? 1230 : 1600
    filter.Q.value = -5
    melody.connect(tape).connect(filter).connect(echo)
    echo.connect(tape)
    return { pan, echo, tape }
  })

  function wave(...partials: number[]) {
    return ctx.createPeriodicWave(new Float32Array(partials.length + 1), [0, ...partials],
      { disableNormalization: true })
  }
  const bass = night ? wave(1, .43, .29, .1, .067, .036, .02) : wave(1, .39, .19, .06)
  const string = theme ? wave(1, .38, .24, .13, .1, .08, .03, .06, .02)
    : night ? wave(1, .27, -.39, -.08, .183, .027, -.076, -.02, .033, .012, -.017)
    : day ? wave(1, .37, .21, .15, .17, .091, .074, .12, .034, .054, .04, .06, .01, .026, .021, .013)
    : wave(1, .29, -.33, -.13, .19, -.04, .083, .035, -.064, .013, .04, .019, -.032, -.017)
  const body = night ? wave(1, .11, -.23, -.04, .09, .025, -.035) : wave(1, .16, -.07, .022)
  let edge: PeriodicWave | undefined, pluck: PeriodicWave | undefined
  let sub: PeriodicWave | undefined, kick: PeriodicWave | undefined
  let grit: PeriodicWave | undefined, sweep: BiquadFilterNode | undefined
  let lift = 0, stopped = false
  const sources = new Set<AudioScheduledSourceNode>()

  function start(
    source: AudioScheduledSourceNode, output: AudioNode, at: number,
    level: number, attack: number, hold: number, length: number,
  ) {
    const gain = ctx.createGain()
    // A source may round its start to the sample just before the attack.
    // A noise burst at the default gain of one would click there.
    gain.gain.value = 0
    gain.gain.setValueAtTime(0, at)
    gain.gain.linearRampToValueAtTime(level, at + attack)
    if (hold > attack) gain.gain.linearRampToValueAtTime(level * (theme ? .77 : .74), at + hold)
    gain.gain.exponentialRampToValueAtTime(level * .001, at + length)
    source.connect(gain).connect(output)
    sources.add(source)
    source.onended = () => {
      sources.delete(source)
      source.disconnect()
      gain.disconnect()
      if (stopped && !sources.size) master.disconnect()
    }
    source.start(at)
    source.stop(at + length)
    return gain.gain
  }

  function tone(shape: PeriodicWave, pitch: number) {
    const osc = ctx.createOscillator()
    osc.setPeriodicWave(shape)
    osc.frequency.value = hz(pitch)
    return osc
  }

  const noise = ctx.createBuffer(1, Math.ceil(ctx.sampleRate * (theme ? .27 : .6)), ctx.sampleRate)
  const samples = noise.getChannelData(0)
  for (let i = 0; i < samples.length; i++) samples[i] = Math.random() * 2 - 1
  function brush(frequency: number, q: number, output = drums) {
    const filter = ctx.createBiquadFilter()
    filter.type = 'bandpass'
    filter.frequency.value = frequency
    filter.Q.value = q
    filter.connect(output)
    return (at: number, peak: number, length: number, attack = .004, hold = 0) => {
      const hit = ctx.createBufferSource()
      hit.buffer = noise
      if (!theme) hit.playbackRate.value = .95 + Math.random() * .1
      start(hit, filter, at, peak, attack, hold, length)
    }
  }
  const high = theme ? brush(5600, 1.1) : brush(night ? 8500 : day ? 5700 : 6400, 1.6)
  const snare = brush(night ? 2800 : 4100, .74)

  return {
    pad(at: number, chord: number[], level: number, dynamics: number, resolve?: number[]) {
      lift = dynamics
      const length = eighth * tracks[track].eighths
      const low = tone(bass, chord[0])
      if (theme) start(low, backdrop, at, .083 * level, .31, length, length + 1)
      else start(low, backdrop, at, (night ? .036 : .08) * level, .27, length, length + 1.24)
      const color = night ? 2400 : orbit ? 610 + 1150 * lift : 1190 + 2330 * lift
      const volume = level * (night ? .86 : theme ? 1 : .93 + .21 * lift)
      space.forEach(({ pan }, j) => {
        let output: AudioNode = pan
        if (!theme) {
          const filter = ctx.createBiquadFilter()
          filter.frequency.setValueAtTime(orbit ? 470 : 770, at)
          if (orbit) {
            filter.frequency.exponentialRampToValueAtTime(color, at + length * .29)
            filter.frequency.exponentialRampToValueAtTime(470, at + length / 2)
          }
          filter.frequency.exponentialRampToValueAtTime(color, at + length * .68)
          filter.frequency.exponentialRampToValueAtTime(670, at + length + .42)
          filter.Q.value = orbit ? 2 : -5
          filter.connect(pan)
          output = filter
        }
        for (let i = 1; i < chord.length; i++) {
          const drift = (j ? 1 : -1) * (theme ? 7 - i : 11 - i * 1.8)
          const osc = tone(string, chord[i])
          osc.detune.setValueAtTime(drift * (theme ? 1 : 1.4), at)
          osc.detune.linearRampToValueAtTime(drift / 2, at + (theme ? i : .92 * i))
          osc.detune.linearRampToValueAtTime(drift * (theme ? 1.2 : 1.35), at + length)
          const peak = (theme ? .041 : .041 - .003 * i) * volume
          // In Trace Seven the chord swells into the next downbeat.
          let env: AudioParam
          if (theme) env = start(osc, pan, at, peak, .46 + .39 * i, length + .17, length + 3.6)
          else {
            env = start(osc, output, at, peak, .52 * i, length - .29, length + 3.31)
            env.linearRampToValueAtTime(peak * .7, at + length * .44)
            env.linearRampToValueAtTime(peak, at + length * (.55 + .07 * i))
          }
          if (resolve && resolve[i] !== chord[i]) {
            // Stagger the two sides. Take a breath before a large leap.
            const change = at + length / 2 + (j ? .039 : -.038)
            if (Math.abs(resolve[i] - chord[i]) > 2) {
              env.linearRampToValueAtTime(0, change)
              osc.frequency.setValueAtTime(hz(resolve[i]), change)
              env.linearRampToValueAtTime(peak * .79, change + .32)
            } else {
              osc.frequency.setValueAtTime(hz(chord[i]), change - .037)
              osc.frequency.exponentialRampToValueAtTime(hz(resolve[i]), change + .017)
            }
          }
        }
      })
    },
    key(at: number, pitch: number, level: number, span: number) {
      if (theme) {
        edge ??= wave(0, .68, .05, .52, 0, 0, .33, 0, -.2, 0, .09)
        start(tone(body, pitch), melody, at, .084 * level, .027, .29, 4.3)
        start(tone(edge, pitch + .055), melody, at, .031 * level, .008, 0, 1.7)
      } else if (night) {
        edge ??= wave(.84, .27, -.05, .08, -.16, .19, .08, .02, .03, .07)
        const strike = level ** 2 * (pitch > 70 ? .75 : 1)
        start(tone(body, pitch), melody, at, .089 * level, .007, .078, 2.72 + span)
        start(tone(edge, pitch + 24.22), melody, at, .031 * strike, .002, 0, .93)
        start(tone(body, pitch + .066), space[1].pan, at, .036 * level, .13, 0, 3.18 + span)
      } else {
        // Both variations use the body of the original key.
        // Daybreak rings above it. Low Orbit answers an octave below.
        edge ??= day ? wave(.15, .62, -.09, .38, -.07, .08, .27, -.043, -.16, .11, .12, .07)
          : wave(.18, -.21, .72, -.095, -.1, -.36, -.124, .043, .13, -.11, -.022, -.067)
        const crest = level * (pitch > 72 ? .85 : 1)
        const base = tone(body, pitch)
        base.detune.setValueAtTime(orbit ? 22 : -11, at)
        base.detune.linearRampToValueAtTime(orbit ? -5 : 6, at + .14)
        base.detune.linearRampToValueAtTime(0, at + .62)
        start(base, melody, at, .071 * crest, orbit ? .055 : .022, .19, (day ? 2.76 : 1.48) + span)
        const tine = tone(edge, pitch + (orbit ? -.084 : .081))
        start(tine, melody, at, (.027 + (day ? .011 : .017) * lift) * crest, .009, .026, day ? 2 : 1.19)
        if (day) {
          const shine = tone(body, pitch + 24.22)
          shine.detune.setValueAtTime(-17, at)
          shine.detune.linearRampToValueAtTime(11, at + .66)
          const brilliance = pitch >= 72 ? .71 : 1
          start(shine, melody, at, .016 * crest * level * brilliance, .011, .08, 1.08)
          start(tone(edge, pitch - .093), melody, at, .017 * crest * brilliance, .26, .57, 2.8 + span)
          // On longer notes, trace the tail of the first echo an octave up.
          if (span > 1.21 && level > .5) {
            const octave = tone(body, pitch + 12)
            octave.detune.setValueAtTime(-19, at)
            octave.detune.linearRampToValueAtTime(3, at + span)
            octave.detune.linearRampToValueAtTime(-12, at + span + 1)
            start(octave, melody, at + .12, (.017 + .018 * lift) * crest,
              eighth * 1.5, span * .76, 2.9 + span)
          }
        } else {
          const lower = tone(body, pitch - 12)
          lower.detune.setValueAtTime(-28, at)
          lower.detune.linearRampToValueAtTime(10, at + .36)
          start(lower, melody, at, .048 * crest, .27, .42, 2.79 + span)
          const overtone = tone(body, pitch + 31.62)
          overtone.detune.setValueAtTime(97, at)
          overtone.detune.linearRampToValueAtTime(-27, at + .08)
          start(overtone, melody, at, (pitch >= 72 ? .01 : .014) * crest, .009, 0, .64)
        }
      }
    },
    pulse(at: number, pitch: number, level: number, bright: boolean) {
      pluck ??= wave(1, -.44, .22, -.27, .19, -.16, .11, -.12, .1, -.08)
      if (theme) {
        start(tone(bright ? pluck : bass, pitch), melody, at, .085 * level, .015, .09, bright ? .79 : 1.7)
        return
      }
      const filter = ctx.createBiquadFilter()
      filter.frequency.setValueAtTime(bright ? 920 + 1840 * level : 310 + 1140 * level, at)
      filter.frequency.exponentialRampToValueAtTime(275, at + .32)
      filter.Q.value = orbit ? 4.8 : .8
      filter.connect(melody)
      const osc = tone(bright || orbit ? pluck : bass, pitch)
      start(osc, filter, at, (orbit ? .067 : .087) * level, .014, .097, bright ? .94 : 1.6)
    },
    stride(at: number, pitch: number, level: number, span: number) {
      sub ??= wave(1, .61, -.45, .059, -.055, .097, .036, .036, .016)
      const osc = tone(sub, pitch)
      osc.detune.setValueAtTime(47, at)
      osc.detune.linearRampToValueAtTime(0, at + .041)
      start(osc, backdrop, at, .163 * level, .017, span * .68, span + .59)
    },
    chop(at: number, chord: number[], level: number) {
      for (let i = 1; i < chord.length; i++)
        start(tone(string, chord[i] + .045), melody, at + .008 * i, .068 * level, .012, .06, 1.62)
    },
    rim(at: number, level: number) {
      start(tap(ctx, 'key', .62 + .18 * level), drums, at, .52 * level, .007, .06, .21)
    },
    backbeat(at: number, level: number) {
      const head = ctx.createOscillator()
      head.frequency.setValueAtTime(298, at)
      head.frequency.exponentialRampToValueAtTime(177, at + .044)
      start(head, drums, at, .119 * level, .003, .026, .42)
      start(tap(ctx, 'snap', night ? .62 : .72), drums, at, (night ? .44 : .29) * level, .002, .056, .31)
      snare(at, .095 * level, .48, .006, .024)
      snare(at + .024, .064 * level, .29, .007, .031)
    },
    drive(at: number, pitch: number, level: number, short = false) {
      // The encounter bass picks up the articulation of the lead.
      grit ??= day
        ? wave(.93, .42, .39, .23, .16, .2, .15, .1, .064, .12, .081, .11, .08, .04, .06, .06, .03)
        : night ? wave(.91, .51, -.58, -.35, .26, .17, -.29, -.17, .16, .09, -.094, -.082, .07)
        : wave(.75, -.51, .81, -.54, .32, -.36, .13, -.24, .4, -.1, .29, -.15, .23,
          -.24, .19, -.15, .11, -.097, .12, -.078, .01, -.09, .042, -.04, .08, -.036)
      if (!sweep) {
        sweep = ctx.createBiquadFilter()
        sweep.Q.value = night ? 4 : -2.2
        sweep.connect(master)
        if (verb) sweep.connect(bus(verb, .19))
      }
      const span = eighth * (short ? .5 : 1)
      const accent = level * (1 + Math.sin(at * 1.2))
      sweep.frequency.setTargetAtTime(night ? 300 + 420 * accent : 500 + 610 * accent, at, .12)
      const osc = tone(grit, pitch)
      if (night || day) {
        osc.detune.setValueAtTime(night ? 57 : -21, at)
        osc.detune.linearRampToValueAtTime(0, at + .047)
      }
      if (day || orbit) {
        wash.gain.setValueAtTime(1, at)
        wash.gain.linearRampToValueAtTime(1.27, at + .039)
        wash.gain.linearRampToValueAtTime(.37, at + span * .68)
        wash.gain.linearRampToValueAtTime(1, at + span * .99)
      }
      const gain = day ? .091 : night ? .079 : orbit ? .062 : .076
      start(osc, sweep, at, gain * level, day ? .022 : .014, span * .58, span * 1.4)
    },
    swell(at: number, pitch: number) {
      const rise = eighth * 4
      start(tone(body, pitch - .046), melody, at, .025, rise, 0, rise + .39)
      snare(at + rise - .445, .013, .54, .44)
    },
    beat(at: number, level: number) {
      if (!night) {
        const drum = orbit ? tone(bass, 28) : ctx.createOscillator()
        drum.frequency.setValueAtTime(orbit ? 108 : 142, at)
        drum.frequency.exponentialRampToValueAtTime(orbit ? 40 : 50, at + .09)
        start(drum, master, at, .16 * level, .009, .08, orbit ? 1.16 : .65)
        if (!orbit) return
      } else {
        kick ??= wave(1, .27, .112, .024, .013)
        const drum = tone(kick, 53)
        drum.frequency.setValueAtTime(178, at)
        drum.frequency.exponentialRampToValueAtTime(53, at + .035)
        start(drum, master, at, .255 * level, .003, .069, .75)
      }
      backdrop.gain.setValueAtTime(1, at)
      backdrop.gain.linearRampToValueAtTime(1 - (orbit ? .35 : .39) * level, at + (orbit ? .042 : .021))
      backdrop.gain.linearRampToValueAtTime(1, at + (orbit ? eighth : Math.min(.29, eighth)))
    },
    hat(at: number, level: number, open = false) {
      if (theme) high(at, .046 * level, .26, .021)
      else high(at, (night ? .079 : .046) * level, open ? .56 : .215, .007, open ? .045 : 0)
    },
    stop(release = .04) {
      stopped = true
      const now = ctx.currentTime
      master.gain.setValueAtTime(master.gain.value, now)
      master.gain.linearRampToValueAtTime(0, now + release)
      for (const source of sources) source.stop(now + release)
      // Break the loops and let the buffered reflections fade with the notes.
      for (const { echo, tape } of space) echo.disconnect(tape)
      if (!sources.size) master.disconnect()
    },
  }
}
