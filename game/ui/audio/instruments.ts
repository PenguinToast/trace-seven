import type { Track } from './music.ts'

// Only pitched leads and picked notes feed the tape delays.
// Low bass and drums stay centered and dry.
export function instruments(ctx: BaseAudioContext, out: AudioNode, eighth: number, track: Track) {
  const master = ctx.createGain()
  master.gain.value = track === 'theme' ? 1.19 : 1.27
  master.connect(out)
  const melody = ctx.createGain()
  melody.connect(master)
  const sources = new Set<AudioScheduledSourceNode>()
  const space = [-1, 1].map(side => {
    const pan = ctx.createStereoPanner()
    pan.pan.value = side * 0.72
    pan.connect(master)

    const tape = ctx.createDelay()
    // Daybreak's two voices share close reflections. Long repeats
    // would put another picked note over the following melody note.
    tape.delayTime.value = track === 'daybreak' ? (side < 0 ? .113 : .169) : eighth * (side < 0 ? 1.5 : 2.01)
    const echo = ctx.createGain()
    echo.gain.value = track === 'theme' ? .31 : track === 'transit' ? .25 : .23
    const filter = ctx.createBiquadFilter()
    filter.frequency.value = 1600
    filter.Q.value = -5
    melody.connect(tape).connect(filter).connect(echo).connect(pan)
    echo.connect(tape)
    return { pan, echo, tape }
  })

  function wave(...partials: number[]) {
    return ctx.createPeriodicWave(new Float32Array(partials.length + 1), [0, ...partials],
      { disableNormalization: true })
  }
  const bass = wave(1, 0.39, 0.19, 0.06)
  const string = track === 'transit' ? wave(1, .19, -.25, -.04, .08, .01, -.03)
    : track === 'daybreak' ? wave(1, .31, .12, .081, .04, .017)
    : wave(1, 0.38, 0.24, 0.13, 0.1, 0.08, 0.03, 0.06, 0.02)
  // Only build the extra wavetables when a part first uses them.
  let felt: PeriodicWave | undefined, tine: PeriodicWave | undefined
  let wood: PeriodicWave | undefined
  const pluck = wave(1, -0.44, 0.22, -0.27, 0.19, -0.16, 0.11, -0.12, 0.1, -0.08)
  let grit: PeriodicWave | undefined, sweep: BiquadFilterNode | undefined

  const noise = ctx.createBuffer(1, Math.ceil(ctx.sampleRate * 0.27), ctx.sampleRate)
  const samples = noise.getChannelData(0)
  for (let i = 0; i < samples.length; i++) samples[i] = Math.random() * 2 - 1
  const brush = ctx.createBiquadFilter()
  brush.type = 'bandpass'
  brush.frequency.value = track === 'transit' ? 4100 : 5600
  brush.Q.value = 1.1
  brush.connect(master)

  function start(
    source: AudioScheduledSourceNode, bus: AudioNode, at: number,
    level: number, attack: number, hold: number, length: number,
  ) {
    const gain = ctx.createGain()
    gain.gain.setValueAtTime(0, at)
    gain.gain.linearRampToValueAtTime(level, at + attack)
    if (hold > attack) gain.gain.linearRampToValueAtTime(level * 0.77, at + hold)
    gain.gain.exponentialRampToValueAtTime(level * 0.001, at + length)
    source.connect(gain).connect(bus)
    sources.add(source)
    source.onended = () => {
      sources.delete(source)
      source.disconnect()
      gain.disconnect()
    }
    source.start(at)
    source.stop(at + length)
  }

  function tone(shape: PeriodicWave, pitch: number) {
    const osc = ctx.createOscillator()
    osc.setPeriodicWave(shape)
    osc.frequency.value = 440 * 2 ** ((pitch - 69) / 12)
    return osc
  }

  // The inner voice and the first instant of a Daybreak lead note
  // are the same string. Held notes open up into the sound of the pad.
  function pick(at: number, pitch: number, level: number) {
    wood ??= wave(1, .23, .097, -.041, -.022)
    start(tone(wood, pitch), melody, at, .081 * level, .032, .089, 2.9)
    start(tone(bass, pitch + 12.11), melody, at, .019 * level, .02, 0, 1.27)
  }

  return {
    pick,
    pad(at: number, chord: number[], level: number) {
      const length = eighth * 16
      const low = track === 'theme' ? .083 : track === 'transit' ? .067 : .076
      start(tone(bass, chord[0]), master, at, low * level, 0.31, length, length + 1)
      for (let i = 1; i < chord.length; i++) {
        space.forEach(({ pan }, j) => {
          const drift = (j ? 1 : -1) * (7 - i)
          const osc = tone(string, chord[i])
          osc.detune.setValueAtTime(drift, at)
          osc.detune.linearRampToValueAtTime(drift / 2, at + i)
          osc.detune.linearRampToValueAtTime(drift * 1.2, at + length)
          if (track === 'theme') start(osc, pan, at, .041 * level, .46 + .39 * i, length + .17, length + 3.6)
          // Leave room above the inner voices, and ease off the harmony
          // before the next downbeat instead of holding every voice flat.
          else start(osc, pan, at, (.046 - .004 * i) * level, .57 * i, length - .28, length + 3)
        })
      }
    },
    key(at: number, pitch: number, level: number, span: number) {
      if (track === 'transit') {
        // A hollow mallet, with an inharmonic strike that damps quickly.
        felt ??= wave(1, .17, -.27, -.04, .043)
        start(tone(felt, pitch), melody, at, .088 * level, .022, .13, 1.86 + span)
        start(tone(bass, pitch + 19.17), melody, at, .022 * level, .014, 0, .81)
        return
      }
      if (track === 'daybreak') {
        pick(at, pitch, .51 * level)
        const lead = tone(string, pitch)
        lead.detune.setValueAtTime(0, at)
        for (let j = 0; j < span * 9; j++)
          lead.detune.linearRampToValueAtTime((j % 2 ? -1 : 1) * Math.min(7, j * 2), at + .34 + j * .112)
        start(lead, melody, at, .049 * level, .36, span * .8, span + 1.82)
        return
      }
      felt ??= wave(1, 0.16, -0.07, 0.022)
      tine ??= wave(0, 0.68, 0.05, 0.52, 0, 0, 0.33, 0, -0.2, 0, 0.09)
      start(tone(felt, pitch), melody, at, 0.084 * level, 0.027, 0.29, 4.3)
      start(tone(tine, pitch + 0.055), melody, at, 0.031 * level, 0.008, 0, 1.7)
    },
    pulse(at: number, pitch: number, level: number, bright: boolean) {
      const osc = tone(bright ? pluck : bass, pitch)
      start(osc, melody, at, 0.085 * level, 0.015, 0.09, bright ? 0.79 : 1.7)
    },
    stride(at: number, pitch: number, level: number) {
      // The swung bass borrows its harmonics from the pad. Keep
      // it dry so the pickup has a clean gap before the backbeat.
      start(tone(string, pitch), master, at, .092 * level, .019, .106, 1.33)
    },
    backbeat(at: number, level: number) {
      const tap = ctx.createOscillator()
      tap.frequency.setValueAtTime(390, at)
      tap.frequency.exponentialRampToValueAtTime(176, at + .036)
      start(tap, master, at, .054 * level, .003, 0, .15)
      const brushHit = ctx.createBufferSource()
      brushHit.buffer = noise
      start(brushHit, brush, at + .012, .093 * level, .008, .039, .25)
    },
    drive(at: number, pitch: number, level: number) {
      grit ??= wave(0.75, -0.51, 0.48, -0.1, 0.31, -0.22, 0.24, -0.19, 0.18, -0.09, 0.13)
      if (!sweep) {
        sweep = ctx.createBiquadFilter()
        sweep.Q.value = 4
        sweep.connect(master)
      }
      sweep.frequency.setValueAtTime(550 + 1150 * level, at)
      sweep.frequency.exponentialRampToValueAtTime(280, at + 0.15)
      start(tone(grit, pitch), sweep, at, 0.092 * level, 0.008, 0.099 * level, 0.31)
    },
    beat(at: number, level: number) {
      const kick = ctx.createOscillator()
      kick.frequency.setValueAtTime(142, at)
      kick.frequency.exponentialRampToValueAtTime(50, at + 0.09)
      start(kick, master, at, 0.16 * level, 0.009, 0.08, 0.65)
    },
    hat(at: number, level: number) {
      const source = ctx.createBufferSource()
      source.buffer = noise
      start(source, brush, at, 0.046 * level, 0.021, 0, 0.26)
    },
    stop(release = .04) {
      const now = ctx.currentTime
      master.gain.setValueAtTime(master.gain.value, now)
      master.gain.linearRampToValueAtTime(0, now + release)
      for (const source of sources) source.stop(now + release)
      // Break the feedback loops. The buffered echoes fade with the notes.
      for (const { echo, tape } of space) echo.disconnect(tape)
    },
  }
}
