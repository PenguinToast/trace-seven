import { useLayoutEffect, useRef, useState, useSyncExternalStore } from 'react'
import type { Snapshot } from '../protocol.ts'
import type { View } from '../types.ts'
import type { Review } from './table/Review.tsx'
import { boardEvents } from '../logEvents.ts'
import { mediaUrl } from '../mediaUrl.ts'
import { alertLimiter, incomingChat, type MultiplayerAlert } from './audio/alerts.ts'
import { createEffects, type BreakSound, type Cue } from './audio/effects.ts'
import type { MatchSound } from './audio/match.ts'
import { createMix } from './audio/mix.ts'
import { nextTrack, soundtrackChoice, type Soundtrack } from './audio/music.ts'
import { createScore, type Scene } from './audio/score.ts'
import { tableSounds } from './audio/table.ts'
import { touchDevice } from './device.ts'
import { local, useStored } from './storage.ts'

let scene: Scene = 'home'
let soundtrack: Soundtrack = 'cycle'
let replayScene: Scene | undefined
let pendingBreak: { view: View; count?: number } | undefined
let scoreLevel = 0, fxLevel = 0
let clicks = true, speaking = false, backgroundAlerts = true
let engine: ReturnType<typeof createEngine> | undefined
const changes = new EventTarget()

function subscribe(listener: () => void) {
  changes.addEventListener('change', listener)
  return () => changes.removeEventListener('change', listener)
}

// Following an invite or refreshing a waiting room can bypass the first
// gesture that normally unlocks audio. Offer an explicit tap in that case.
export function useAlertUnlock() {
  const locked = useSyncExternalStore(subscribe, () =>
    !!(window.AudioContext && fxLevel && backgroundAlerts && !engine?.unlocked()))
  return locked ? activate : undefined
}

const alertsEnabled = () => fxLevel > 0 && (!document.hidden || backgroundAlerts)

function createEngine(ctx: AudioContext) {
  const mix = createMix(ctx)
  // Rotate the opener on the first audible cycle in a new page, never
  // for an effects-only session, a tab switch, or an audio interruption.
  const score = createScore(ctx, mix.music, () => {
    const opening = nextTrack(local.get('lastOpening'))
    local.set('lastOpening', opening)
    return opening
  })
  const fx = createEffects(ctx, mix.effects, rest, score.harmony)
  let timer: number | undefined, silence: number | undefined
  let sleeping = false
  let waking: Promise<void> | undefined
  // A context we suspended ourselves is still unlocked. Ordinary gestures
  // and opening a lobby needn't switch the audio device back on.
  const unlocked = () => sleeping || ctx.state === 'running'
  function wake() {
    // A whole action can arrive while suspend() is still pending. Share
    // one resume across its cues, including any multiplayer alert.
    if (sleeping) return waking ??= ctx.resume().finally(() => { waking = undefined })
    if (ctx.state !== 'running') return ctx.resume()
  }
  function rest() {
    if (silence !== undefined || timer !== undefined || fx.active || ctx.state !== 'running') return
    // Leave room for the score fade and closely spaced effects. The last
    // source's ended event calls rest again if more notes arrive meanwhile.
    silence = window.setTimeout(() => {
      silence = undefined
      if (timer !== undefined || fx.active || ctx.state !== 'running') return
      sleeping = true
      void ctx.suspend().catch(() => { sleeping = false })
    }, 250)
  }
  function play(sound: Cue | MatchSound | BreakSound, count?: number, delay?: number, decisive = false) {
    if (!unlocked()) return
    void wake()?.catch(() => {})
    // The Web Audio clock stands still until resume, so a whole group of
    // cues can be scheduled together and cancelled immediately if skipped.
    return fx.play(sound, count, delay, decisive)
  }
  function stopEffects(keepAlerts = false) {
    pendingBreak = undefined
    fx.stop(keepAlerts)
  }
  function tick() {
    timer = window.setTimeout(tick, score.tick(replayScene ?? scene, soundtrack))
  }
  function sync() {
    const live = !document.hidden && unlocked()
    const alerts = unlocked() && alertsEnabled()
    mix.levels(live ? scoreLevel : 0, alerts ? fxLevel : 0)
    if (live && scoreLevel) {
      if (sleeping) void wake()?.catch(() => {})
      // Creating the score's instruments is expensive. Give pending input
      // a turn between opening the effects bus and starting the music.
      else if (timer === undefined) timer = window.setTimeout(tick, 0)
    } else if (timer !== undefined) {
      clearTimeout(timer)
      timer = undefined
      score.stop()
    }
    // Hide the board immediately, including already-scheduled notes.
    // Only playAlert() can schedule anything else in a background tab.
    if (!live || !fxLevel) stopEffects(alerts)
    rest()
  }
  ctx.onstatechange = () => {
    if (ctx.state === 'running') sleeping = false
    sync()
    changes.dispatchEvent(new Event('change'))
  }
  if (speaking) mix.speaking(true)
  sync()
  return { ctx, mix, fx, sync, unlocked, wake, play, stopEffects }
}

// Some browsers unlock on touch release, others on a mouse or keyboard
// press. Keep listening so the next gesture can recover after an interruption.
function activate() {
  if (document.hidden || !(scoreLevel || fxLevel) || !window.AudioContext) return
  if (!engine) {
    try {
      engine = createEngine(new AudioContext())
      changes.dispatchEvent(new Event('change'))
    } catch {
      return
    }
  }
  if (!engine.unlocked()) void engine.wake()?.catch(() => {})
}
function visibility() {
  engine?.sync()
  if (!document.hidden && engine) activate()
}

// Chromium can block in the first AudioContext constructor. Loading a tiny
// silent clip primes its audio service asynchronously, without playing
// anything. Browsers can ignore preload, so bound the wait and release it.
function prepareOutput() {
  return new Promise<void>(resolve => {
    const clip = new Audio()
    const timeout = setTimeout(done, 1000)
    function done() {
      clearTimeout(timeout)
      clip.oncanplay = clip.onerror = null
      clip.removeAttribute('src')
      clip.load()
      resolve()
    }
    clip.oncanplay = clip.onerror = done
    clip.preload = 'auto'
    clip.src = mediaUrl('/voice/silence.mp3')
  }).catch(() => {})
}
export function cue(key: Cue, count?: number, delay?: number) {
  if (fxLevel && !document.hidden) engine?.play(key, count, delay)
}

// The board waits for a pan before it knows which end of the signal is
// visible. Only that exact, audible forward move may supply the impact.
export function playBreakSound(view: View, sound: BreakSound) {
  if (pendingBreak?.view !== view) return
  const { count } = pendingBreak
  pendingBreak = undefined
  if (fxLevel && !document.hidden) return engine?.play(sound, count)
}

let allowAlert = alertLimiter()
export async function playAlert(signal: MultiplayerAlert) {
  if (!engine || !alertsEnabled()) return
  const now = performance.now()
  const session = allowAlert
  if (!session(signal, now)) return
  const waking = engine.wake()
  if (waking) {
    // The device may have interrupted an unlocked context. Never play a
    // queue of stale notifications if a later gesture is required.
    try { await waking } catch { return }
    if (session !== allowAlert || performance.now() - now > 1500 || !alertsEnabled()) return
  }
  if (engine.ctx.state === 'running') engine.fx.play(signal)
}

// The returned cleanup owns only this transition, so skipping it never
// cuts off the decisive action, the background score, or the next move.
export function playMatchSound(style: MatchSound['style'], beat: MatchSound['beat'], durationMs: number): () => void {
  if (fxLevel && !document.hidden && engine) {
    return engine.play({ style, beat, durationMs }) ?? (() => {})
  }
  return () => {}
}

export function duckForSpeech(active: boolean) {
  if (speaking === active) return
  speaking = active
  engine?.mix.speaking(active)
}

function tableScene(view?: View, brief?: Snapshot['brief']): Scene {
  const seat = brief?.winner ? brief : view
  if (seat?.winner === 'draw') return 'table'
  if (seat?.winner) return seat.winner === seat.side ? 'win' : 'loss'
  const run = view?.run
  if (!run || run.traversal === null || run.phase === 'run-end') return 'table'
  // A forced encounter can point at ice on another server. Use only
  // the current, publicly rezzed face, including when playing a tape.
  if ((run.phase === 'approach-ice' || run.phase === 'encounter-ice') &&
      view.servers.some(s => s.ice.some(f => f.uid === run.ice && f.rezzed))) return 'ice'
  return 'run'
}

function arrangement(page: string, snap?: Snapshot): Scene {
  if (page === 'camp') return 'story'
  if (page !== 'table') return 'home'
  return tableScene(snap?.view, snap?.brief)
}

export function useAudioSettings(page: string, snap?: Snapshot) {
  const currentScene = arrangement(page, snap)
  const [muted, mute] = useStored('muted', false)
  const [voices, setVoices] = useStored('voices', 0.85)
  const [defaultMusic] = useState(() => touchDevice() ? 0 : 0.27)
  const [music, setMusic] = useStored('music', defaultMusic)
  const [savedTrack, setTrack] = useStored<Soundtrack>('soundtrack', 'cycle')
  const track = soundtrackChoice(savedTrack)
  const [effects, setEffects] = useStored('effects', 0.55)
  const [buttons, setButtons] = useStored('buttonSounds', true)
  const [alerts, setAlerts] = useStored('backgroundAlerts', true)
  const prepared = useRef<Promise<void> | undefined>(undefined)
  useLayoutEffect(() => { scene = currentScene }, [currentScene])
  useLayoutEffect(() => { soundtrack = track }, [track])
  useLayoutEffect(() => {
    clicks = buttons
    backgroundAlerts = alerts
    scoreLevel = muted ? 0 : music
    fxLevel = muted ? 0 : effects
    if (!engine && window.AudioContext && !document.hidden && (scoreLevel || fxLevel))
      prepared.current ??= prepareOutput()
    engine?.sync()
    changes.dispatchEvent(new Event('change'))
  }, [muted, music, effects, buttons, alerts])
  useLayoutEffect(() => {
    const controls = new AbortController()
    const { signal } = controls
    let opening = false
    let selectedAt = -Infinity
    async function openAfterPaint() {
      opening = true
      await Promise.all([
        prepared.current ??= prepareOutput(),
        new Promise<void>(resolve => requestAnimationFrame(() => setTimeout(resolve, 0))),
      ])
      opening = false
      if (signal.aborted || engine || !navigator.userActivation.isActive) return
      activate()
      // Keep at most the latest button sound. A slow device must not play
      // a sequence of stale taps after the player has moved on.
      if (clicks && performance.now() - selectedAt < 250) cue('select')
    }
    function gesture(e: Event) {
      if (document.hidden || !(scoreLevel || fxLevel) || !window.AudioContext) return
      const button = e.target instanceof Element && e.target.closest('button:enabled')
      const select = e.type === 'click' && button && clicks
      if (select) selectedAt = e.timeStamp
      // A second gesture can arrive on the destination while output setup
      // is pending. Share that work instead of opening synchronously.
      if (opening && !engine) return
      // Direct table gestures and explicit audio unlocks stay synchronous.
      if (!engine && button && navigator.userActivation?.isActive &&
          e.composedPath().some(el => el instanceof Element && el.matches('main.home, .homePage > nav'))) {
        if (e.type === 'click' || (e instanceof KeyboardEvent && e.key !== 'Enter' && e.key !== ' '))
          void openAfterPaint()
        return
      }
      activate()
      if (select) cue('select')
    }
    for (const type of ['mousedown', 'pointerup', 'keydown', 'keyup', 'click']) {
      window.addEventListener(type, gesture, { signal })
    }
    document.addEventListener('visibilitychange', visibility, { signal })
    return () => {
      controls.abort()
      allowAlert = alertLimiter()
      scoreLevel = fxLevel = 0
      engine?.sync()
    }
  }, [])
  return { muted, mute, music, setMusic, effects, setEffects, buttons, setButtons, alerts, setAlerts,
    soundtrack: track, setSoundtrack: (value: string) => setTrack(soundtrackChoice(value)),
    voices, setVoices, voiceLevel: muted ? 0 : voices }
}

export function useTableAudio(snap: Snapshot, review?: Review, cinematicResults = false) {
  const playback = review?.playback
  const reviewing = !!review
  const view = review?.shown ?? snap.view
  const previous = useRef({ snap, view, playback })
  useLayoutEffect(() => () => {
    engine?.stopEffects()
    replayScene = undefined
  }, [reviewing, playback?.tape, playback?.segment, view.side, snap.perspective])
  useLayoutEffect(() => {
    const old = previous.current
    previous.current = { snap, view, playback }
    replayScene = playback ? tableScene(view) : undefined
    const { brief: b, rewind } = snap
    if (!reviewing && incomingChat(old.snap.chat, snap.chat)) {
      void playAlert('chat')
    }
    if (b.branch !== old.snap.brief.branch) {
      engine?.stopEffects()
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
    if (playback && sounds.length) engine?.stopEffects()
    for (const sound of sounds) {
      // The live result supplies its own cadence, synchronized to its
      // entrance. Tape playback and other boards retain the old fanfare.
      if (cinematicResults && !playback && (sound.cue === 'win' || sound.cue === 'loss')) continue
      if (sound.cue === 'break' && !view.winner && !document.documentElement.classList.contains('still')) {
        if (!document.hidden && engine?.unlocked()) pendingBreak = { view, count: sound.count }
        continue
      }
      // This move can arrive before the score's next tick. Tune it to
      // the reveal even if the last bar is still ringing out.
      if (!document.hidden) engine?.play(sound.cue, sound.count, sound.delay, !!view.winner)
    }
  }, [snap, reviewing, playback, view, cinematicResults])
}
