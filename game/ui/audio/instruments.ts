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

  const master = bus(out, theme ? 1.19 : orbit ? 1.14 : 1.27)
  const melody = bus(master), drums = bus(master)
  const backdrop = bus(master), wash = bus(backdrop)
  // The original keys ring into two tape delays. The other pieces
  // keep that space around the keys and add a little room to the tails.
  const verb = theme ? undefined : room(ctx, 'music')
  if (verb) {
    verb.connect(master)
    melody.connect(bus(verb, night ? .39 : orbit ? .89 : .79))
    drums.connect(bus(verb, .23))
    wash.connect(bus(verb, night ? .21 : day ? .5 : .45))
  }
  const riffSend = verb && !night ? bus(verb, day ? .25 : .27) : undefined
  // Low Orbit echoes after two and three eighths. In Daybreak
  // the right echo lands in the short gap before a pickup.
  const offsets = orbit ? [2, 3.01] : [1.5, day ? .42 : 2.01]
  const space = offsets.map((delay, i) => {
    const pan = ctx.createStereoPanner()
    pan.pan.value = (i ? 1 : -1) * (theme ? .72 : .78)
    pan.connect(wash)
    const tape = ctx.createDelay(orbit ? 1.1 : 1)
    tape.delayTime.value = eighth * delay
    const echo = bus(pan, theme ? .31 : night ? .29 : orbit ? .48 : i ? .35 : .49)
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
    : day ? wave(1, .26, -.24, -.09, .068, .047, .082, .021, -.062, -.013, .026, .041)
    : wave(1, .29, -.33, -.13, .19, -.04, .083, .035, -.064, .013, .04, .019, -.032, -.017)
  const body = night ? wave(1, .11, -.23, -.04, .09, .025, -.035) : wave(1, .16, -.07, .022)
  let edge: PeriodicWave | undefined, pluck: PeriodicWave | undefined
  let sub: PeriodicWave | undefined, kick: PeriodicWave | undefined
  let grit: PeriodicWave | undefined, sweep: BiquadFilterNode | undefined
  let stopped = false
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
  const high = theme ? brush(5600, 1.1) : brush(night ? 8500 : day ? 7200 : 6500, 1.6)
  const snare = brush(night ? 2800 : day ? 3320 : 4100, .74)

  return {
    pad(at: number, chord: number[], level: number, lift: number, resolve?: number[]) {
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
    key(at: number, pitch: number, level: number, span: number, from?: number) {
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
      } else if (day) {
        // Sing through the short notes. A close pair shares a
        // pitch bend and the vibrato only arrives on held notes.
        edge ??= wave(1, -.071, .168, .171, -.096, .125, -.084, .061, .082, -.037, -.046, .028)
        const sustain = Math.min(1.49, span * .84)
        const crest = level * (pitch >= 74 ? .79 : 1)
        const filter = ctx.createBiquadFilter()
        filter.frequency.setValueAtTime(710, at)
        filter.frequency.exponentialRampToValueAtTime(1790 + 2310 * crest, at + .096)
        filter.frequency.exponentialRampToValueAtTime(1080, at + sustain + .053)
        filter.Q.value = -.5
        filter.connect(melody)
        for (const side of [-1, 1]) {
          const osc = tone(side < 0 ? edge : body, pitch)
          const bend = (from ? 100 * (from - pitch) : -28) + side * 21
          osc.detune.setValueAtTime(bend, at)
          osc.detune.linearRampToValueAtTime(side * 6, at + Math.min(sustain * .5, .089))
          for (let v = 0; v * .107 + .26 < sustain + .32; v++)
            osc.detune.linearRampToValueAtTime(side * 9 + Math.min(17, 6 * v) * (v % 2 ? -1 : 1), at + .26 + v * .107)
          start(osc, filter, at, (side < 0 ? .056 : .026) * crest, from ? .025 : .062, sustain, sustain + .93)
        }
        if (span > .45) {
          const breath = ctx.createBufferSource()
          breath.buffer = noise
          breath.loop = true
          start(breath, filter, at, .021 * crest, .088, sustain * .71, sustain + .24)
          const haze = tone(body, pitch + 12)
          haze.detune.setValueAtTime(24, at)
          haze.detune.linearRampToValueAtTime(-12, at + sustain)
          start(haze, space[1].tape, at, .029 * crest, sustain * .77, sustain, sustain + 2.36)
        }
      } else {
        // A metallic attack followed by two softer voices. They
        // drift apart in stereo above the low, centered riff.
        edge ??= wave(.38, .36, -.16, .073, .21, .064, -.017, -.024, .094, .015)
        const crest = (pitch >= 74 ? .78 : 1) * level
        const carrier = tone(body, pitch)
        carrier.detune.setValueAtTime(-12, at)
        carrier.detune.linearRampToValueAtTime(-2, at + .21)
        start(carrier, melody, at, .08 * crest, .14, .23, 1.48 + span)
        start(tone(edge, pitch + 12.17), melody, at, .025 * crest, .047, 0, 1.66)
        const shine = tone(body, pitch + 28.4)
        shine.detune.setValueAtTime(74, at)
        shine.detune.exponentialRampToValueAtTime(7, at + .39)
        start(shine, melody, at, .017 * crest, .014, 0, .64)
        for (const [i, { pan }] of space.entries()) {
          const trail = tone(edge, pitch)
          trail.detune.setValueAtTime((i ? 1 : -1) * 29, at)
          trail.detune.linearRampToValueAtTime((i ? 1 : -1) * 6, at + .72)
          trail.detune.linearRampToValueAtTime(-29, at + 3.2)
          start(trail, pan, at, .041 * crest, i ? .54 : .24, .89, 3.5 + span)
        }
      }
    },
    harmony(at: number, pitch: number, level: number, span: number) {
      const voice = tone(body, pitch)
      voice.detune.setValueAtTime(-33, at)
      voice.detune.linearRampToValueAtTime(0, at + .179)
      const hold = Math.min(span * .61, .715)
      start(voice, melody, at, .036 * level, Math.min(.1, hold * .44), hold, hold + 1.36)
    },
    comp(at: number, chord: number[], level: number, span: number) {
      // Short, rolled chords. On a held chord the two sides
      // gradually detune and the filter closes behind the lead.
      space.forEach(({ pan }, j) => {
        const filter = ctx.createBiquadFilter()
        filter.frequency.setValueAtTime(780, at)
        filter.frequency.exponentialRampToValueAtTime(860 + 1760 * level, at + .094)
        filter.frequency.exponentialRampToValueAtTime(672, at + .14 + span)
        filter.Q.value = -1.8
        filter.connect(pan)
        filter.connect(bus(space[j].tape, span < 1.5 ? .36 : .18))
        for (let i = 1; i < chord.length; i++) {
          const osc = tone(string, chord[i])
          osc.detune.setValueAtTime((j ? 1 : -1) * 4 - 15, at)
          osc.detune.linearRampToValueAtTime((j ? 1 : -1) * (11 - i), at + .16)
          osc.detune.linearRampToValueAtTime((j ? 1 : -1) * 5, at + .22 + span)
          const hold = span + .12 * (i - 1)
          start(osc, filter, at + i * .016, (.037 - i * .002) * level, Math.min(.19, span * .28), hold, hold + 2.33)
        }
      })
    },
    riff(at: number, pitch: number, level: number, span: number, from?: number) {
      // The resonant, sliding line in Low Orbit and the rounded
      // bass tucked into the gaps between Daybreak's kick drums.
      sub ??= day ? wave(1, .52, .21, .12, -.07, .053, .04, -.02)
        : wave(1, -.47, .39, -.21, .25, -.16, .118, -.128, .15, -.093, .08, -.07, .098, -.074, .072, -.042, .048, -.047, .041)
      const osc = tone(sub, pitch)
      osc.detune.setValueAtTime(from ? (from - pitch) * 100 : 19, at)
      osc.detune.linearRampToValueAtTime(0, at + (from ? Math.min(span * .52, .065) : .031))
      const filter = ctx.createBiquadFilter()
      filter.Q.value = day ? -.8 : pitch <= 45 ? 1.5 : -.9
      filter.frequency.setValueAtTime(day ? 360 : 970, at)
      const cutoff = day ? 580 + 960 * level : 760 + 1430 * level
      filter.frequency.exponentialRampToValueAtTime(cutoff, at + (day ? .023 : .007))
      filter.frequency.exponentialRampToValueAtTime(hz(pitch) * (day ? 2.8 : 2.12), at + .08 + span * (day ? .74 : .28))
      filter.connect(backdrop)
      if (riffSend) filter.connect(riffSend)
      const gain = day ? .16 : pitch <= 45 ? .143 : .084
      if (orbit && pitch >= 46) {
        const low = tone(bass, pitch - 12)
        start(low, backdrop, at, .062 * level, .024, span * .52, span + .55)
        const harmonic = tone(sub, pitch + 11.88)
        start(harmonic, space[0].tape, at, .086 * level, .021, 0, span + .76)
      }
      start(osc, filter, at, gain * level, from ? .019 : .011, span * (day ? .82 : .44), span + (day ? .36 : .47))
    },
    clap(at: number, level: number) {
      start(tap(ctx, 'snap', .53 + .09 * level), drums, at, .27 * level, .002, .055, .29)
      snare(at, .09 * level, .18)
      snare(at + .024, .096 * level, .56, .008, .061)
      const body = ctx.createOscillator()
      body.frequency.setValueAtTime(312, at)
      body.frequency.exponentialRampToValueAtTime(194, at + .047)
      start(body, drums, at, .078 * level, .005, .036, .41)
    },
    tom(at: number, pitch: number, level: number) {
      const head = tone(bass, pitch)
      head.frequency.setValueAtTime(3 * hz(pitch), at)
      head.frequency.exponentialRampToValueAtTime(hz(pitch), at + .051)
      start(head, drums, at, .134 * level, .004, .022, .56)
      snare(at + .003, .056 * level, .37)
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
        wash.gain.linearRampToValueAtTime(day ? .51 : .37, at + span * .68)
        wash.gain.linearRampToValueAtTime(1, at + span * (day ? .86 : .99))
      }
      const gain = day ? .115 : night ? .079 : orbit ? .088 : .076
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
        start(drum, master, at, (theme ? .16 : .2) * level, .009, .08, orbit ? .83 : .65)
        if (theme) return
      } else {
        kick ??= wave(1, .27, .112, .024, .013)
        const drum = tone(kick, 53)
        drum.frequency.setValueAtTime(178, at)
        drum.frequency.exponentialRampToValueAtTime(53, at + .035)
        start(drum, master, at, .255 * level, .003, .069, .75)
      }
      backdrop.gain.setValueAtTime(1, at)
      backdrop.gain.linearRampToValueAtTime(1 - (day ? .49 : .39) * level, at + (orbit ? .042 : .021))
      // Recover in time for a second kick on a Daybreak sixteenth.
      const release = day ? eighth * .48 : orbit ? eighth : Math.min(.29, eighth)
      backdrop.gain.linearRampToValueAtTime(1, at + release)
    },
    hat(at: number, level: number, open = false) {
      if (theme) high(at, .046 * level, .26, .021)
      else high(at, (night ? .079 : orbit ? .055 : .046) * level, open ? .56 : .215, .007, open ? .045 : 0)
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
