import { useLayoutEffect, useRef } from 'react'
import type { Snapshot } from '../protocol.ts'
import type { View } from '../types.ts'
import type { Review } from './table/Review.tsx'
import { boardEvents } from '../logEvents.ts'
import { createEffects, type Cue } from './audio/effects.ts'
import type { MatchSound } from './audio/match.ts'
import { createMix } from './audio/mix.ts'
import { createScore, type Scene } from './audio/score.ts'
import { tableSounds } from './audio/table.ts'
import { useStored } from './storage.ts'

let scene: Scene = 'home'
let replayScene: Scene | undefined
let scoreLevel = 0, fxLevel = 0
let clicks = true, speaking = false
let engine: ReturnType<typeof createEngine> | undefined

function createEngine(ctx: AudioContext) {
  const mix = createMix(ctx)
  const score = createScore(ctx, mix.music)
  const fx = createEffects(ctx, mix.effects)
  let timer: number | undefined
  const tick = () => score.tick(replayScene ?? scene)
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

// The returned cleanup owns only this transition, so skipping it never
// cuts off the decisive action, the background score, or the next move.
export function playMatchSound(style: MatchSound['style'], beat: MatchSound['beat'], durationMs: number): () => void {
  if (fxLevel && !document.hidden && engine?.ctx.state === 'running') {
    return engine.fx.play({ style, beat, durationMs }) ?? (() => {})
  }
  return () => {}
}

export function duckForSpeech(active: boolean) {
  if (speaking === active) return
  speaking = active
  engine?.mix.speaking(active)
}

function tableScene(view?: View): Scene {
  if (view?.winner) return 'result'
  const run = view?.run
  return run && run.traversal !== null && run.phase !== 'run-end' ? 'run' : 'table'
}

function arrangement(page: string, snap?: Snapshot): Scene {
  if (page === 'camp') return 'story'
  if (page !== 'table') return 'home'
  return snap?.brief.winner ? 'result' : tableScene(snap?.view)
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

export function useTableAudio(snap: Snapshot, review?: Review, cinematicResults = false) {
  const playback = review?.playback
  const reviewing = !!review
  const view = review?.shown ?? snap.view
  const previous = useRef({ snap, view, playback })
  useLayoutEffect(() => () => {
    engine?.fx.stop()
    replayScene = undefined
  }, [reviewing, playback?.tape, playback?.segment, view.side, snap.perspective])
  useLayoutEffect(() => {
    const old = previous.current
    previous.current = { snap, view, playback }
    replayScene = playback ? tableScene(view) : undefined
    const { brief: b, rewind } = snap
    if (b.branch !== old.snap.brief.branch) {
      engine?.fx.stop()
      cue('rewind')
      return
    }
    if (rewind && rewind.by !== b.side && rewind.proposal !== old.snap.rewind?.proposal) {
      cue('request')
      return
    }
    // Opening a tape, jumping to a position or switching seats is silent.
    const forward = playback
      ? playback.forward && playback.tape === old.playback?.tape &&
        playback.segment === old.playback.segment && playback.index === old.playback.index + 1
      : !reviewing && !old.snap.brief.winner && b.revision > old.snap.brief.revision
    if (!forward || !fxLevel || snap.perspective !== old.snap.perspective) return
    const sounds = tableSounds(old.view, view, boardEvents(old.view, view))
    // Fade the previous move's notes when fast playback would layer cues.
    if (playback && sounds.length) engine?.fx.stop()
    for (const sound of sounds) {
      // The live result supplies its own cadence, synchronized to its
      // entrance. Tape playback and other boards retain the old fanfare.
      if (cinematicResults && !playback && (sound.cue === 'win' || sound.cue === 'loss')) continue
      cue(sound.cue, sound.count, sound.delay)
    }
  }, [snap, reviewing, playback, view, cinematicResults])
}
