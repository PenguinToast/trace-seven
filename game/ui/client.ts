import { useState, useEffect, createContext, useContext } from 'react'
import type { Lobby, Snapshot } from '../protocol.ts'

export const uid = () =>
  Array.from(crypto.getRandomValues(new Uint8Array(32)), (v) => v.toString(16).padStart(2, '0')).join('')
// Profile storage need not preserve object key order.
export function sameJson(a: unknown, b: unknown) {
  const stable = (value: unknown) =>
    JSON.stringify(value, (_, x) =>
      x && typeof x === 'object' && !Array.isArray(x)
        ? Object.fromEntries(
            Object.keys(x)
              .sort()
              .map((k) => [k, x[k]]),
          )
        : x,
    )
  return a === b || stable(a) === stable(b)
}
// Keep unsynced work across reconnects even if the browser refuses a write.
// Callers moving data must check the result before deleting the original.
function browserStore(kind: 'localStorage' | 'sessionStorage') {
  const temporary = new Map<string, string | null>()
  return {
    get(key: string): string | null {
      if (temporary.has(key)) return temporary.get(key)!
      try {
        return window[kind].getItem(key)
      } catch {
        return null
      }
    },
    set(key: string, value: string | null) {
      try {
        if (value === null) window[kind].removeItem(key)
        else window[kind].setItem(key, value)
        temporary.delete(key)
        return true
      } catch {
        temporary.set(key, value)
        return false
      }
    },
  }
}
export const local = browserStore('localStorage')
export const tab = browserStore('sessionStorage')
export function stored<T>(key: string, fallback: T, storage = local): T {
  try {
    return JSON.parse(storage.get(key)!) ?? fallback
  } catch {
    return fallback
  }
}
export const User = createContext<string | null>(null)
export function useStored<T>(key: string, fallback: T) {
  const user = useContext(User)
  const privateKey = user && ['draft', 'chapter-loadout', 'nickname'].includes(key)
  const storage = privateKey ? tab : local
  if (privateKey) key = 'user.' + user + '.' + key
  const [data, set] = useState<T>(() => stored(key, fallback, storage))
  useEffect(() => {
    storage.set(key, JSON.stringify(data))
  }, [key, data, storage])
  return [data, set] as const
}
export function guestToken() {
  const token = local.get('seatToken')
  if (token && /^[a-f0-9]{64}$/.test(token)) return token
  const fresh = uid()
  local.set('seatToken', fresh)
  return fresh
}
let socket: WebSocket,
  ready = false
const pending = new Map<string, { raw: string; resolve: (v: any) => void; reject: (e: Error) => void }>()
export function rpc<T = any>(op: string, body: unknown = {}): Promise<T> {
  if (!ready) return Promise.reject(Error('Reconnecting. Please try again in a moment.'))
  return new Promise((resolve, reject) => {
    const id = uid(),
      raw = JSON.stringify({ op, ...(body as object), id })
    pending.set(id, { raw, resolve, reject })
    socket.send(raw)
  })
}
export function useConnection(changed: () => void) {
  const user = useContext(User)
  const [error, report] = useState('')
  const [online, setOnline] = useState(false)
  const [version, setVersion] = useState(0)
  const [lobby, setLobby] = useState<Lobby>({ games: [], rooms: [] })
  const [snaps, set] = useState<Record<string, Snapshot>>({})
  function update(snapshot: Snapshot) {
    const g = snapshot.brief
    set((x) => {
      const prev = x[g.id]
      if (prev?.brief.revision > g.revision) return x
      // Chat and voting must not reset a card selection or animate a move.
      const view = prev?.brief.revision === g.revision ? prev.view : snapshot.view
      return { ...x, [g.id]: { ...snapshot, view } }
    })
    setLobby((l) => ({ ...l, games: [g, ...l.games.filter((m) => m.id !== g.id)] }))
  }
  useEffect(() => {
    let stopped = false
    let delay = 1200
    const token = user ? undefined : guestToken()
    const reject = (e: PromiseRejectionEvent) => report(e.reason?.message || String(e.reason))
    window.addEventListener('unhandledrejection', reject)
    function connect() {
      if (stopped) return
      const ws = (socket = new WebSocket(location.origin.replace(/^http/, 'ws')))
      ws.onopen = () => {
        if (!stopped) ws.send(JSON.stringify({ op: 'hello', protocol: 1, user, token }))
      }
      ws.onclose = (e) => {
        if (stopped) return
        setOnline((ready = false))
        if (e.code === 4001)
          setTimeout(() => {
            if (!stopped) changed()
          }, 350)
        else if (e.code === 1008 || e.code === 1009) {
          for (const job of pending.values()) job.reject(Error('Connection refused. Check the board after reconnecting.'))
          pending.clear()
          report('Connection refused. Refresh the page to reconnect.')
        } else {
          // The replacement pod is already serving when the writer requests
          // a restart. Stagger the first reconnect across players, then use
          // the ordinary backoff if the connection still fails.
          const wait = e.code === 1012 && delay === 1200 ? 100 : delay
          setTimeout(connect, wait + Math.random() * 500)
          delay = Math.min(delay * 2, 30000)
        }
      }
      ws.onmessage = (e) => {
        if (stopped) return
        const msg = JSON.parse(e.data)
        if (msg.auth) {
          if (msg.auth === 'claimed' && token === local.get('seatToken')) local.set('seatToken', uid())
          changed()
          return
        }
        if (msg.profileVersion !== undefined) setVersion(msg.profileVersion)
        if (msg.hello) {
          delay = 1200
          setOnline((ready = true))
          for (const job of pending.values()) socket.send(job.raw)
        }
        if (msg.snapshot) update(msg.snapshot)
        if (msg.lobby) setLobby(msg.lobby)
        if (msg.rooms) setLobby((l) => ({ ...l, rooms: msg.rooms }))
        const job = pending.get(msg.id)
        if (job) {
          pending.delete(msg.id)
          msg.error ? job.reject(Error(msg.error)) : job.resolve(msg.value)
        } else if (msg.error) report(msg.error)
      }
    }
    connect()
    return () => {
      stopped = true
      ready = false
      socket.close()
      window.removeEventListener('unhandledrejection', reject)
      for (const job of pending.values())
        job.reject(Error('Player changed. Check the table before replaying.'))
      pending.clear()
    }
  }, [])
  useEffect(() => {
    if (error) {
      const t = setTimeout(() => report(''), 6500)
      return () => clearTimeout(t)
    }
  }, [error])
  return {
    user,
    version,
    online,
    lobby,
    snaps,
    error,
    report,
    watch: async (match: string) => update(await rpc('watch', { match })),
  }
}
export type Connection = ReturnType<typeof useConnection>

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
export function cue(key: 'select' | 'play' | 'reveal' | 'run' | 'score' | 'win') {
  if (!ctx) return
  const notes = {
    select: [720],
    play: [98, 262],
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
