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
export const AccountStorage = createContext<string | null>(null)
export function accountStorageKey(session: { user: string; accountId?: string }) {
  return session.accountId ? 'account.' + session.accountId : 'user.' + session.user
}
// Only the original account receives its pre-migration name from the server.
// A player who later claims that display name must get a fresh drafts cache.
export function migrateAccountStorage(session: { user: string; accountId?: string; legacyStorageName?: string }) {
  if (!session.accountId || !session.legacyStorageName) return
  const prefix = accountStorageKey(session) + '.'
  if (tab.get(prefix + 'migrated')) return
  let complete = true
  for (const key of ['pending', 'draft', 'chapter-loadout', 'nickname']) {
    const oldKey = 'user.' + session.legacyStorageName + '.' + key
    const newKey = prefix + key
    const value = tab.get(oldKey)
    if (value === null || tab.get(newKey) !== null) continue
    if (tab.set(newKey, value)) tab.set(oldKey, null)
    else complete = false
  }
  if (complete) tab.set(prefix + 'migrated', '1')
}
export function useStored<T>(key: string, fallback: T) {
  const scope = useContext(AccountStorage)
  const roomDraft = key.startsWith('roomDraft.')
  const privateKey = roomDraft || scope && ['draft', 'chapter-loadout', 'nickname'].includes(key)
  const storage = privateKey ? tab : local
  if (privateKey && scope) key = scope + '.' + key
  const [data, set] = useState<T>(() => stored(key, fallback, storage))
  useEffect(() => {
    storage.set(key, roomDraft && data === null ? null : JSON.stringify(data))
  }, [key, data, storage, roomDraft])
  return [data, set] as const
}
export function guestToken() {
  const token = local.get('seatToken')
  if (token && /^[a-f0-9]{64}$/.test(token)) return token
  const fresh = uid()
  local.set('seatToken', fresh)
  return fresh
}
