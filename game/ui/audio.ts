import { useLayoutEffect, useRef } from 'react'
import type { Snapshot } from '../protocol.ts'
import { boardEvents } from '../logEvents.ts'
import { createEffects, type Cue } from './audio/effects.ts'
import { createMix } from './audio/mix.ts'
import { createScore, type Scene } from './audio/score.ts'
import { tableSounds } from './audio/table.ts'
import { useStored } from './storage.ts'

let scene: Scene = 'home'
let scoreLevel = 0, fxLevel = 0
let clicks = true, speaking = false
let engine: ReturnType<typeof createEngine> | undefined

function createEngine(ctx: AudioContext) {
  const mix = createMix(ctx)
  const score = createScore(ctx, mix.music)
  const fx = createEffects(ctx, mix.effects)
  let timer: number | undefined
  const tick = () => score.tick(scene)
  function sync() {
    const live = !document.hidden && ctx.state === 'running'
    mix.levels(live ? scoreLevel : 0, live ? fxLevel : 0)
    if (live && scoreLevel) {
      if (timer === undefined) {
        tick()
        timer = window.setInterval(tick, 100)
      }
    } else if (timer !== undefined) {
      clearInterval(timer)
      timer = undefined
      score.stop()
    }
    if (!live || !fxLevel) fx.stop()
  }
  ctx.onstatechange = sync
  if (speaking) mix.speaking(true)
  sync()
  return { ctx, mix, fx, sync }
}

// Some browsers unlock on touch release, others on a mouse or keyboard
// press. Keep listening so the next gesture can recover after an interruption.
function activate() {
  if (document.hidden || !(scoreLevel || fxLevel) || !window.AudioContext) return
  if (!engine) {
    try {
      engine = createEngine(new AudioContext())
    } catch {
      return
    }
  }
  if (engine.ctx.state !== 'running') void engine.ctx.resume().catch(() => {})
}
function visibility() {
  engine?.sync()
  if (!document.hidden && engine) activate()
}
function select(e: MouseEvent) {
  activate()
  if (clicks && e.target instanceof Element && e.target.closest('button:enabled')) cue('select')
}
export function cue(key: Cue, count?: number, delay?: number) {
  if (fxLevel && !document.hidden && engine?.ctx.state === 'running') engine.fx.play(key, count, delay)
}

export function duckForSpeech(active: boolean) {
  if (speaking === active) return
  speaking = active
  engine?.mix.speaking(active)
}

function arrangement(page: string, snap?: Snapshot): Scene {
  if (page === 'camp') return 'story'
  if (page !== 'table') return 'home'
  if (snap?.brief.winner) return 'result'
  const run = snap?.view.run
  return run && run.traversal !== null && run.phase !== 'run-end' ? 'run' : 'table'
}

export function useAudioSettings(page: string, snap?: Snapshot) {
  const currentScene = arrangement(page, snap)
  const [muted, mute] = useStored('muted', false)
  const [voices, setVoices] = useStored('voices', 0.85)
  const [music, setMusic] = useStored('music', 0.27)
  const [effects, setEffects] = useStored('effects', 0.55)
  const [buttons, setButtons] = useStored('buttonSounds', true)
  useLayoutEffect(() => { scene = currentScene }, [currentScene])
  useLayoutEffect(() => {
    clicks = buttons
    scoreLevel = muted ? 0 : music
    fxLevel = muted ? 0 : effects
    engine?.sync()
  }, [muted, music, effects, buttons])
  useLayoutEffect(() => {
    const controls = new AbortController()
    const { signal } = controls
    for (const type of ['mousedown', 'pointerup', 'keydown', 'keyup']) {
      window.addEventListener(type, activate, { signal })
    }
    window.addEventListener('click', select, { signal })
    document.addEventListener('visibilitychange', visibility, { signal })
    return () => {
      controls.abort()
      scoreLevel = fxLevel = 0
      engine?.sync()
    }
  }, [])
  return { muted, mute, music, setMusic, effects, setEffects, buttons, setButtons,
    voices, setVoices, voiceLevel: muted ? 0 : voices }
}

// Use the live seat even when the player is scrubbing a recording. A new
// tab, a duplicate snapshot or a seek should never replay a result sting.
export function useTableAudio(snap: Snapshot, reviewing: boolean) {
  const previous = useRef(snap)
  useLayoutEffect(() => () => engine?.fx.stop(), [reviewing])
  useLayoutEffect(() => {
    const old = previous.current
    previous.current = snap
    const { brief: b, view, rewind } = snap
    if (b.branch !== old.brief.branch) {
      engine?.fx.stop()
      cue('rewind')
    } else if (rewind && rewind.by !== b.side && rewind.proposal !== old.rewind?.proposal) {
      cue('request')
    } else if (!reviewing && !old.brief.winner && b.revision > old.brief.revision && fxLevel) {
      for (const sound of tableSounds(old.view, view, boardEvents(old.view, view))) {
        cue(sound.cue, sound.count, sound.delay)
      }
    }
  }, [snap, reviewing])
}
