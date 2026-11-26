import { useState, useEffect, createContext, useContext } from 'react'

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
