import { createContext, useContext, useId, useLayoutEffect, useRef, useState, useSyncExternalStore, type ReactNode } from 'react'
import { duckForSpeech } from '../audio.ts'
import { Icon } from '../icons.tsx'
import type { Line } from '../../story/index.ts'
import { voiceKey } from '../../story/voiceKey.ts'
import { mediaUrl } from '../../mediaUrl.ts'
import './speech.css'

// A journal or settings dialog can be removed without firing a close event.
function obscured(player: HTMLAudioElement | null) {
  const dialogs = document.querySelectorAll('dialog[open]')
  return document.hidden || (dialogs.length > 0 && !dialogs[dialogs.length - 1].contains(player))
}
function watchVisibility(update: () => void) {
  const watch = new MutationObserver(update)
  watch.observe(document.body, { childList: true, subtree: true, attributeFilter: ['open'] })
  document.addEventListener('visibilitychange', update)
  return () => {
    watch.disconnect()
    document.removeEventListener('visibilitychange', update)
  }
}

type State = 'play' | 'pause' | 'ended' | 'blocked' | 'missing'

// Gaps after each clip in the approved Wrong Medic mix. Key by take so a
// script edit never inherits a pause meant for a different performance.
const gaps: Record<string, number> = {
  'r1-f002177a': 60, 'r1-3990c91a': 55, 'r1-cc5a4735': 453,
  'r1-436f1f86': 581, 'r1-c00b8231': 85, 'r1-c9fbf04b': 231, 'r1-a9838088': 367,
  'r1-c658a3ef': 691, 'r1-dd38a1fc': 72,
  'r1-675681a1': 336, 'r1-0669b1e3': 420,
}

// A journal may show dozens of lines. Mount a player only on the selected line.
const Selection = createContext<{ id: string; level: number; choose: (id: string) => void } | null>(null)
export function Replays({ level, children }: { level: number; children: ReactNode }) {
  const [id, choose] = useState('')
  return <Selection value={{ id, choose, level }}>{children}</Selection>
}
export function Listen({ line, name }: { line: Line; name: string }) {
  const selected = useContext(Selection)
  const id = useId()
  if (!selected) return null
  if (selected.id === id) return <Speech line={line} level={selected.level} focus />
  if (!selected.level) return null
  return (
    <div className="speech">
      <button
        className="speechPlay"
        aria-label={`Listen to ${name} · ${line.text}`}
        title="Listen to this line"
        onClick={() => selected.choose(id)}
      >
        <Icon name="play" />
      </button>
    </div>
  )
}

// Keep the same media element throughout a scene so a single user gesture can
// authorize successive lines. Only the current cue is downloaded.
export function Speech({
  line,
  level,
  index,
  next,
  focus,
}: {
  line: Line
  level: number
  index?: number
  next?: () => void
  focus?: boolean
}) {
  const file = voiceKey(line)
  // The conversation covers the essential details in each document. Count
  // the time it stays visible during playback toward the reading interval.
  const readingTime = line.readout
    ? 700 + 320 * (line.readout.label + ' ' + line.readout.text).split(/\s+/).length
    : 0
  const gap = gaps[file] ?? (line.readout ? 600 : line.speaker ? 200 : 340)
  const player = useRef<HTMLAudioElement>(null)
  const advance = useRef(next)
  const blocked = useSyncExternalStore(watchVisibility, () => obscured(player.current))
  const [auto, setAuto] = useState(false)
  const [state, setState] = useState<State>('play')
  const audible = level > 0 && !blocked
  const playing = audible && state === 'play'

  useLayoutEffect(() => {
    advance.current = next
    if (!next || !level) setAuto(false)
    player.current!.volume = Math.max(0, Math.min(level, 1))
  }, [next, level])

  useLayoutEffect(() => {
    const audio = player.current!
    audio.parentElement?.style.removeProperty('--elapsed')
    audio.src = mediaUrl('/voice/' + file + '.mp3')
    setState('play')
    return () => {
      audio.pause()
      audio.removeAttribute('src')
      audio.load()
    }
  }, [file, index])

  useLayoutEffect(() => {
    if (!playing) return
    const audio = player.current!
    let current = true
    function failed() {
      setAuto(false)
      setState('missing')
    }
    audio.onended = () => setState('ended')
    audio.onplaying = () => duckForSpeech(true)
    audio.onerror = failed
    audio.onpause = () => {
      if (audio.paused && !audio.ended && !audio.error && !obscured(audio)) setState('pause')
    }
    audio.play().catch((e) => {
      if (!current) return
      if (e.name === 'NotAllowedError' || e.name === 'AbortError') setState('blocked')
      else failed()
    })
    return () => {
      current = false
      audio.onended = audio.onplaying = audio.onerror = audio.onpause = null
      audio.pause()
      duckForSpeech(false)
    }
  }, [file, index, playing])

  // Never move past a scene, choose a response or start a game automatically.
  // Manual navigation and opening a dialog both cancel pending advances.
  useLayoutEffect(() => {
    if (!auto || !audible || state !== 'ended') return
    const elapsed = (player.current?.currentTime || 0) * 1000
    const timer = setTimeout(() => {
      if (!obscured(player.current)) advance.current?.()
    }, Math.max(gap, readingTime - elapsed))
    return () => clearTimeout(timer)
  }, [file, index, auto, audible, state, gap, readingTime])

  const label = {
    play: 'Pause voice',
    pause: 'Resume voice',
    ended: 'Replay voice',
    blocked: 'Play voice',
    missing: 'Voice unavailable. Retry',
  }[state]
  return (
    <div className="speech" hidden={!level}>
      <audio
        ref={player}
        preload="none"
        onTimeUpdate={({ currentTarget: audio }) => {
          const progress = audio.duration > 0 ? audio.currentTime / audio.duration : 0
          audio.parentElement?.style.setProperty('--elapsed', String(progress))
        }}
      />
      {next && state !== 'missing' && (
        <button
          type="button"
          className="speechAuto"
          title="Advance after each voice line until the end of this scene"
          aria-label="Auto-advance this scene"
          aria-pressed={auto}
          onClick={() => {
            if (!auto && (state === 'pause' || state === 'blocked')) setState('play')
            setAuto(!auto)
          }}
        >
          Auto
        </button>
      )}
      <button
        type="button"
        className="speechPlay"
        autoFocus={focus}
        data-state={state}
        aria-label={label}
        title={label}
        onClick={() => {
          if (state === 'missing') player.current!.load()
          setState(state === 'play' ? 'pause' : 'play')
        }}
      >
        <Icon
          name={state === 'play' ? 'pause' : state === 'ended' ? 'replay' : state === 'missing' ? 'mute' : 'play'}
        />
      </button>
    </div>
  )
}
