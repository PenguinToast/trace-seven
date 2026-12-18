// A small synth shared by the arrangements. Only the keys and pluck
// feed the tape delays. Low bass and drum stay centered and dry.
export function instruments(ctx: BaseAudioContext, out: AudioNode, eighth: number) {
  const master = ctx.createGain()
  master.gain.value = 1.19
  master.connect(out)
  const melody = ctx.createGain()
  melody.connect(master)
  const sources = new Set<AudioScheduledSourceNode>()
  const space = [-1, 1].map(side => {
    const pan = ctx.createStereoPanner()
    pan.pan.value = side * 0.72
    pan.connect(master)

    const tape = ctx.createDelay()
    tape.delayTime.value = eighth * (side < 0 ? 1.5 : 2.01)
    const echo = ctx.createGain()
    echo.gain.value = 0.31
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
  const string = wave(1, 0.38, 0.24, 0.13, 0.1, 0.08, 0.03, 0.06, 0.02)
  // The opening chord has no keys. Build their wavetables on the first note.
  let felt: PeriodicWave | undefined, tine: PeriodicWave | undefined
  const pluck = wave(1, -0.44, 0.22, -0.27, 0.19, -0.16, 0.11, -0.12, 0.1, -0.08)
  let grit: PeriodicWave | undefined, sweep: BiquadFilterNode | undefined

  const noise = ctx.createBuffer(1, Math.ceil(ctx.sampleRate * 0.27), ctx.sampleRate)
  const samples = noise.getChannelData(0)
  for (let i = 0; i < samples.length; i++) samples[i] = Math.random() * 2 - 1
  const brush = ctx.createBiquadFilter()
  brush.type = 'bandpass'
  brush.frequency.value = 5600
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

  return {
    pad(at: number, chord: number[], level: number) {
      const length = eighth * 16
      start(tone(bass, chord[0]), master, at, 0.083 * level, 0.31, length, length + 1)
      for (let i = 1; i < chord.length; i++) {
        space.forEach(({ pan }, j) => {
          const drift = (j ? 1 : -1) * (7 - i)
          const osc = tone(string, chord[i])
          osc.detune.setValueAtTime(drift, at)
          osc.detune.linearRampToValueAtTime(drift / 2, at + i)
          osc.detune.linearRampToValueAtTime(drift * 1.2, at + length)
          start(osc, pan, at, 0.041 * level, 0.46 + 0.39 * i, length + 0.17, length + 3.6)
        })
      }
    },
    key(at: number, pitch: number, level: number) {
      felt ??= wave(1, 0.16, -0.07, 0.022)
      tine ??= wave(0, 0.68, 0.05, 0.52, 0, 0, 0.33, 0, -0.2, 0, 0.09)
      start(tone(felt, pitch), melody, at, 0.084 * level, 0.027, 0.29, 4.3)
      start(tone(tine, pitch + 0.055), melody, at, 0.031 * level, 0.008, 0, 1.7)
    },
    pulse(at: number, pitch: number, level: number, bright: boolean) {
      const osc = tone(bright ? pluck : bass, pitch)
      start(osc, melody, at, 0.085 * level, 0.015, 0.09, bright ? 0.79 : 1.7)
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
    stop() {
      const now = ctx.currentTime
      master.gain.setValueAtTime(master.gain.value, now)
      master.gain.linearRampToValueAtTime(0, now + 0.04)
      for (const source of sources) source.stop(now + 0.04)
      // Break the feedback loops. The buffered echoes fade with the notes.
      for (const { echo, tape } of space) echo.disconnect(tape)
    },
  }
}
