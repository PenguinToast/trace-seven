import { useEffect } from 'react'
import { stored, useStored } from './storage.ts'

export function useVoiceSettings() {
  const [muted, mute] = useStored('muted', false)
  const [voices, setVoices] = useStored('voices', 0.85)
  useEffect(() => volume(), [muted])
  return { muted, mute, voices, setVoices, voiceLevel: muted ? 0 : voices }
}

// Audio begins only after a gesture. Each oscillator and its envelope end together.
let ctx: AudioContext, music: GainNode, sound: GainNode
let speaking = false
export function duckMusic(active: boolean) {
  if (speaking === active) return
  speaking = active
  volume()
}
export function volume() {
  if (!ctx) return
  const muted = stored('muted', false)
  music.gain.setTargetAtTime(muted ? 0 : stored('music', 0.27) * (speaking ? 0.38 : 1), ctx.currentTime, 0.15)
  sound.gain.setTargetAtTime(muted ? 0 : stored('effects', 0.55), ctx.currentTime, 0.04)
}
function tone(
  out: GainNode,
  hz: number,
  amp: number,
  dur: number,
  offset = 0,
  attack = 0.015,
  type: OscillatorType = 'sine',
) {
  const o = ctx.createOscillator(),
    gain = ctx.createGain(),
    at = ctx.currentTime + offset
  o.type = type
  o.frequency.value = hz
  o.connect(gain)
  gain.connect(out)
  gain.gain.setValueAtTime(0.0001, at)
  gain.gain.linearRampToValueAtTime(amp, at + attack)
  gain.gain.exponentialRampToValueAtTime(0.0001, at + dur)
  o.start(at)
  o.stop(at + dur)
}
function init() {
  if (ctx || !window.AudioContext) return
  ctx = new AudioContext()
  music = ctx.createGain()
  sound = ctx.createGain()
  music.connect(ctx.destination)
  sound.connect(ctx.destination)
  volume()
  let n = 0
  const score = () => {
    if (document.hidden || ctx.state !== 'running') return
    const chord = [
      [0, 7, 14, 15],
      [-5, 2, 10, 14],
      [-9, 3, 7, 14],
      [-2, 5, 7, 14],
    ][n++ % 4]
    chord.forEach((k, i) => {
      const f = 110 * 2 ** (k / 12)
      tone(music, f, 0.042, 17, i * 0.16, 3.6)
      tone(music, f * 1.004, 0.019, 15, i * 0.2, 4, 'triangle')
      if (i > 1) tone(music, 2 * f, 0.018, 4, i * 1.6, 0.08)
    })
  }
  void ctx.resume().then(score)
  setInterval(score, 8900)
}
export function cue(key: 'select' | 'play' | 'reveal' | 'run' | 'score' | 'damage' | 'win') {
  if (!ctx) return
  const notes = {
    select: [720],
    play: [98, 262],
    damage: [196, 138, 82],
    reveal: [440, 554, 880],
    run: [165, 330, 494, 660],
    score: [220, 440, 554, 830],
    win: [165, 330, 392, 494, 660, 988],
  }[key]
  notes.forEach((hz, i) =>
    tone(
      sound,
      hz,
      0.075,
      key === 'select' ? 0.08 : key === 'win' ? 1.8 : 0.45,
      i * (key === 'win' ? 0.16 : 0.062),
    ),
  )
}
window.addEventListener('pointerdown', init, { once: true })
window.addEventListener('keydown', init, { once: true })
window.addEventListener('click', (e) => {
  if ((e.target as Element)?.closest('button')) cue('select')
})
