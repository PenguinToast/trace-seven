import { pianoString, room, tap } from './acoustics.ts'
import { tracks, type Track } from './music.ts'

export const hz = (pitch: number) => 440 * 2 ** ((pitch - 69) / 12)

export function instruments(ctx: BaseAudioContext, out: AudioNode, eighth: number, track: Track) {
  const day = track === 'daybreak', night = track === 'transit', orbit = track === 'orbit'
  function bus(output: AudioNode, level = 1) {
    const node = ctx.createGain()
    node.gain.value = level
    node.connect(output)
    return node
  }

  const master = bus(out, orbit ? 1.21 : 1.27), verb = room(ctx, 'music')
  verb.connect(master)
  const melody = bus(master), drums = bus(master)
  // Ease the accompaniment back on each kick. Keep the bass centered
  // and dry. The other parts share a room but sit at different depths.
  const backdrop = bus(master), wash = bus(backdrop)
  melody.connect(bus(verb, orbit || day ? .68 : night ? .39 : .53))
  drums.connect(bus(verb, .23))
  wash.connect(bus(verb, .21))
  const space = [-1, 1].map(side => {
    const pan = ctx.createStereoPanner()
    pan.pan.value = side * .78
    pan.connect(wash)
    const tape = ctx.createDelay()
    // Short reflections keep Daybreak's piano strokes together.
    tape.delayTime.value = day ? (side < 0 ? .113 : .169) : eighth * (side < 0 ? 1.5 : 2.01)
    const echo = bus(pan, day ? .16 : orbit ? .27 : .29)
    const filter = ctx.createBiquadFilter()
    filter.frequency.value = 2200
    filter.Q.value = -5
    melody.connect(tape).connect(filter).connect(echo)
    echo.connect(tape)
    return { pan, echo, tape }
  })

  function wave(...partials: number[]) {
    return ctx.createPeriodicWave(new Float32Array(partials.length + 1), [0, ...partials],
      { disableNormalization: true })
  }
  const bass = wave(1, .43, .29, .1, .067, .036, .02)
  const string = orbit ? wave(1, .44, -.19, .31, .091, -.093, .055, .11, .1, .063, .068, .018, .049, .032)
    : night ? wave(1, .27, -.39, -.08, .183, .027, -.076, -.02, .033, .012, -.017)
    : day ? wave(1, .29, .23, .153, .13, .091, .098, .077, .05, .044, .036, .025, .027, .027, .015, .013)
    : wave(1, .46, .14, .27, .17, .055, .115, .066, .021, .05, .034, .007, .023, .018, .007, .011)
  const body = night ? wave(1, .11, -.23, -.04, .09, .025, -.035) : wave(1, .22, -.07, -.023, .018)
  let edge: PeriodicWave | undefined, pluck: PeriodicWave | undefined
  let sub: PeriodicWave | undefined, kick: PeriodicWave | undefined
  let grit: PeriodicWave | undefined, sweep: BiquadFilterNode | undefined
  let bowed: PeriodicWave | undefined, previous: { pitch: number, until: number } | undefined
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
    if (hold > attack) gain.gain.linearRampToValueAtTime(level * .74, at + hold)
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

  const noise = ctx.createBuffer(1, Math.ceil(ctx.sampleRate * .6), ctx.sampleRate)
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
      hit.playbackRate.value = .95 + Math.random() * .1
      start(hit, filter, at, peak, attack, hold, length)
    }
  }
  const high = brush(8500, 1.6), snare = brush(night ? 2800 : 4100, .74)
  const hammer = brush(1580, 1.5, melody)

  function piano(at: number, pitch: number, level: number, span = .74) {
    const string = pianoString(ctx, pitch)
    const damper = ctx.createBiquadFilter()
    damper.frequency.value = (1750 + 3100 * level ** 2) * 2 ** ((pitch - 66) / 17)
    damper.Q.value = -6
    damper.connect(melody)
    const strength = level * (pitch >= 77 ? .82 : pitch > 69 ? .94 : 1)
    start(string, damper, at, .077 * strength, .017, .25 + span * .86, 3.77 + span)
    hammer(at, .042 * level, .083)
  }

  function bow(pitch: number) {
    bowed ??= wave(.88, -.84, .61, -.62, .411, -.19, .21, -.27, .42, -.33, .31, -.21, .18,
      -.11, .081, -.095, .089, -.061, .042, -.044, .029, -.028, .028)
    return tone(bowed, pitch)
  }

  let bridge: BiquadFilterNode | undefined
  function soundboard() {
    if (!bridge) {
      bridge = ctx.createBiquadFilter()
      bridge.type = 'peaking'
      bridge.frequency.value = 510
      bridge.Q.value = 1.22
      bridge.gain.value = 2.6
      bridge.connect(melody)
    }
    return bridge
  }

  // Slide between connected notes. On the ascent the solo becomes
  // an ensemble, with a player arriving a little late on each side.
  function cello(at: number, pitch: number, level: number, span: number) {
    const filter = ctx.createBiquadFilter()
    filter.frequency.setValueAtTime(pitch > 65 ? 1580 : 995, at)
    filter.frequency.exponentialRampToValueAtTime((1050 + 2260 * lift) * level, at + span * .59)
    filter.frequency.exponentialRampToValueAtTime(580, at + span + .37)
    filter.Q.value = -3
    filter.connect(soundboard())
    const lead = bow(pitch)
    const slide = previous && at < previous.until + .24
      ? Math.max(-400, Math.min(400, (previous.pitch - pitch) * 100)) : -41
    lead.detune.setValueAtTime(slide, at)
    lead.detune.linearRampToValueAtTime(slide * .15, at + .087)
    const period = .182 + .012 * Math.sin(pitch * 1.7 + at)
    for (let j = 0; j < span * 23; j++) {
      const depth = Math.min(1, j * .135) * (29 + 7 * Math.sin(j * .37))
      lead.detune.linearRampToValueAtTime(.72 * (j % 4 < 2 ? depth : -depth), at + .15 + j * period / 4)
    }
    hammer(at, .0068 * level, .43, .054)
    const peak = .034 * level * (1.26 - .47 * lift)
    const env = start(lead, filter, at, peak, Math.min(.22, span * .31), span * .91, span + 1.07)
    if (span > .35) {
      env.linearRampToValueAtTime(peak * .71, at + span * .37)
      env.linearRampToValueAtTime(peak * 1.13, at + span * .67)
    }
    space.forEach(({ pan }, j) => {
      const unison = tone(string, pitch)
      const side = j ? 1 : -1
      unison.detune.setValueAtTime(side * 16 + (span > .35 ? slide * .74 : -19), at)
      unison.detune.linearRampToValueAtTime(side * 9, at + .117)
      unison.detune.linearRampToValueAtTime(side * 24, at + span + .19)
      start(unison, pan, at, (.004 + .026 * lift) * level, .24 * span, span * .84, span + 1.68)
    })
    previous = { pitch, until: at + span }
  }

  return {
    piano,
    pad(at: number, chord: number[], level: number, dynamics: number, resolve?: number[]) {
      lift = dynamics
      const length = eighth * tracks[track].eighths
      const depth = night ? .036 : day ? .052 + lift * .026 : .074
      start(tone(bass, chord[0]), backdrop, at, depth * level, .27, length, length + 1.24)
      const color = orbit ? 550 + 1210 * lift : day ? 1320 + 2300 * lift : night ? 2400 : 3200
      const volume = level * (day ? .62 + .5 * lift : night ? .86 : orbit ? .69 : .71 + .33 * lift)
      space.forEach(({ pan }, j) => {
        const filter = ctx.createBiquadFilter()
        filter.frequency.setValueAtTime(770, at)
        filter.frequency.exponentialRampToValueAtTime(color, at + length * .68)
        filter.frequency.exponentialRampToValueAtTime(670, at + length + .42)
        filter.Q.value = -5
        filter.connect(pan)
        for (let i = 1; i < chord.length; i++) {
          const drift = (j ? 1 : -1) * (11 - i * 1.8)
          const osc = tone(string, chord[i])
          osc.detune.setValueAtTime(drift * 1.4, at)
          osc.detune.linearRampToValueAtTime(drift / 2, at + .92 * i)
          osc.detune.linearRampToValueAtTime(drift * 1.35, at + length)
          const peak = (.041 - .003 * i) * volume
          const attack = (day ? .33 + .34 * lift : .52) * i
          const env = start(osc, filter, at, peak, attack, length - .29, length + 3.31)
          env.linearRampToValueAtTime(peak * .7, at + length * .44)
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
          env.linearRampToValueAtTime(peak, at + length * (.55 + .07 * i))
        }
      })
    },
    key(at: number, pitch: number, level: number, span: number) {
      if (orbit) cello(at, pitch, level, span)
      else if (day) {
        piano(at, pitch, level, span)
        if (pitch >= 74 && lift > .73) piano(at - .007, pitch - 12, level * .46, span)
        if (span < 1.36 || lift < .6) return
        const lead = tone(string, pitch >= 72 ? pitch - 12 : pitch)
        lead.detune.setValueAtTime(-15, at)
        for (let j = 0; j < span * 9; j++)
          lead.detune.linearRampToValueAtTime((j % 2 ? -1 : 1) * Math.min(9, j * 2) + 3, at + .37 + j * .104)
        start(lead, melody, at, .014 * lift * level, span * .36, span * .84, span + 2)
      } else if (night) {
        edge ??= wave(.84, .27, -.05, .08, -.16, .19, .08, .02, .03, .07)
        const strike = level ** 2 * (pitch > 70 ? .75 : 1)
        start(tone(body, pitch), melody, at, .089 * level, .007, .078, 2.72 + span)
        start(tone(edge, pitch + 24.22), melody, at, .031 * strike, .002, 0, .93)
        start(tone(body, pitch + .066), space[1].pan, at, .036 * level, .13, 0, 3.18 + span)
      } else {
        edge ??= wave(.05, .65, .18, .55, .03, .013, .39, .02, -.25, 0, .17, .1, .06)
        const ringing = tone(body, pitch)
        ringing.detune.setValueAtTime(12, at)
        ringing.detune.linearRampToValueAtTime(-4, at + .12)
        const crest = pitch > 70 ? .78 : 1
        start(ringing, melody, at, .087 * level * Math.sqrt(crest), .014, .13, 2.68 + span)
        if (span >= 1.05) start(tone(string, pitch + .06), melody, at, .021 * level * crest, .37, span * .64, 1.97 + span)
        start(tone(edge, pitch + .081), melody, at, .037 * level * crest, .007, 0, 1.43)
        start(tone(edge, pitch - .057), space[0].pan, at + .02, .024 * level * crest, .047, .13, 2.05)
      }
    },
    signal(at: number, pitch: number, level: number) {
      start(tone(body, pitch - .032), melody, at, .059 * level, .036, .06, 2.85)
      start(tone(body, pitch + 19.14), melody, at, .021 * level, .01, 0, .96)
    },
    bow(at: number, pitch: number, level: number) {
      const filter = ctx.createBiquadFilter()
      filter.frequency.value = 430 + 1970 * level
      filter.Q.value = -4
      filter.connect(melody)
      const strike = bow(pitch)
      strike.detune.setValueAtTime(-33, at)
      strike.detune.linearRampToValueAtTime(5, at + .128)
      start(strike, filter, at, .113 * level, .054, .128, .66)
    },
    pulse(at: number, pitch: number, level: number, bright: boolean) {
      pluck ??= wave(.92, -.68, .48, -.24, .17, -.13, .11, -.078, .079, -.08, .072, -.066, .06, -.057, .047, -.036)
      const filter = ctx.createBiquadFilter()
      filter.frequency.setValueAtTime(bright ? 1600 + 1900 * level : 215 + 1510 * level, at)
      filter.frequency.exponentialRampToValueAtTime(232, at + .26)
      filter.Q.value = 2.1
      filter.connect(melody)
      start(tone(pluck, pitch), filter, at, (bright ? .067 : .062) * level, .005, .077, .88)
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
      if (!orbit) grit ??= day
        ? wave(.93, .42, .39, .23, .16, .2, .15, .1, .064, .12, .081, .11, .08, .04, .06, .06, .03)
        : night ? wave(.91, .51, -.58, -.35, .26, .17, -.29, -.17, .16, .09, -.094, -.082, .07)
        : wave(.75, -.51, .81, -.54, .32, -.36, .13, -.24, .4, -.1, .29, -.15, .23,
          -.24, .19, -.15, .11, -.097, .12, -.078, .01, -.09, .042, -.04, .08, -.036)
      if (!sweep) {
        sweep = ctx.createBiquadFilter()
        sweep.Q.value = night ? 4 : -2.2
        sweep.connect(master)
        sweep.connect(bus(verb, .19))
      }
      const span = eighth * (short ? .5 : 1)
      const accent = level * (1 + Math.sin(at * 1.2))
      sweep.frequency.setTargetAtTime(night ? 300 + 420 * accent : 500 + 610 * accent, at, .12)
      const osc = grit ? tone(grit, pitch) : bow(pitch)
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
      const gain = day ? .101 : night ? .079 : orbit ? .062 : .076
      start(osc, sweep, at, gain * level, day ? .022 : .014, span * .58, span * 1.4)
    },
    swell(at: number, pitch: number) {
      const rise = eighth * 4
      start(tone(body, pitch - .046), melody, at, .025, rise, 0, rise + .39)
      snare(at + rise - .445, .013, .54, .44)
    },
    tom(at: number, level: number) {
      const drum = tone(bass, 40)
      drum.frequency.setValueAtTime(83, at)
      drum.frequency.exponentialRampToValueAtTime(53, at + .113)
      start(drum, master, at, .207 * level, .009, .081, 1.33)
      start(tap(ctx, 'deck', .52), drums, at, .21 * level, .004, .16, .33)
      const skin = tone(bass, 51)
      skin.frequency.setValueAtTime(154, at)
      skin.frequency.exponentialRampToValueAtTime(119, at + .18)
      start(skin, verb, at, .14 * level, .007, .086, 1.37)
    },
    beat(at: number, level: number) {
      kick ??= wave(1, .27, .112, .024, .013)
      const drum = tone(kick, 53)
      drum.frequency.setValueAtTime(178, at)
      drum.frequency.exponentialRampToValueAtTime(53, at + .035)
      start(drum, master, at, .255 * level, .003, .069, .75)
      backdrop.gain.setValueAtTime(1, at)
      backdrop.gain.linearRampToValueAtTime(1 - .39 * level, at + .021)
      backdrop.gain.linearRampToValueAtTime(1, at + Math.min(.29, eighth))
    },
    hat(at: number, level: number, open = false) {
      high(at, .079 * level, open ? .56 : .215, .007, open ? .045 : 0)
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
