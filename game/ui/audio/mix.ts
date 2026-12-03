// The two synth buses share headroom. Leave the quiet campaign recordings
// on their native player, independent of Web Audio and its autoplay policy.
export function createMix(ctx: BaseAudioContext, silent = false) {
  const music = ctx.createGain()
  const effects = ctx.createGain()
  const scoreLevel = ctx.createGain()
  const fxLevel = ctx.createGain()
  const ceiling = ctx.createWaveShaper()
  // Unity through the usual range. Round off overlapping transients when
  // both sliders are turned up, without compressor makeup gain.
  ceiling.curve = Float32Array.from({ length: 1025 }, (_, i) => {
    const x = i / 512 - 1
    const excess = Math.max(0, Math.abs(x) - 0.7)
    return x - Math.sign(x) * excess * excess / 0.6
  })
  music.connect(scoreLevel).connect(ceiling)
  effects.connect(fxLevel).connect(ceiling)
  if (silent) {
    const mute = ctx.createGain()
    mute.gain.value = 0
    ceiling.connect(mute).connect(ctx.destination)
  } else ceiling.connect(ctx.destination)
  scoreLevel.gain.value = fxLevel.gain.value = 0

  function fade(param: AudioParam, target: number, speed: number, hold = 0) {
    const now = ctx.currentTime
    param.cancelScheduledValues(now)
    param.setTargetAtTime(target, now + hold, speed)
  }
  return {
    music, effects,
    levels(score: number, fx: number) {
      fade(scoreLevel.gain, score, 0.04)
      fade(fxLevel.gain, fx, 0.016)
    },
    // Hold across breaths and short Auto gaps. A new line cancels the
    // pending release before the music has a chance to swell between lines.
    speaking(active: boolean) {
      fade(music.gain, active ? 0.34 : 1, active ? 0.06 : 0.55, active ? 0 : 0.72)
      fade(effects.gain, active ? 0.46 : 1, active ? 0.03 : 0.23, active ? 0 : 0.34)
    },
  }
}
