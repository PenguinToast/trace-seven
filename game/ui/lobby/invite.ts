import type { Perspective } from '../../protocol.ts'

// New links carry the private token in the fragment, out of HTTP logs.
export function invitedRoom(url: URL) {
  return new URLSearchParams(url.hash.slice(1)).get('invite') ?? url.searchParams.get('invite')
}

export function validRoom(id: string) {
  return /^[A-Za-z0-9_-]{1,80}$/.test(id)
}

export function watchLink(url: URL) {
  const hash = new URLSearchParams(url.hash.slice(1))
  const match = hash.get('watch'), fullKey = hash.get('full') ?? undefined
  if (!match || !validRoom(match) || (fullKey !== undefined && !validRoom(fullKey))) return
  const seat = hash.get('as')
  const perspective: Perspective = !fullKey ? 'public' : seat === 'corp' || seat === 'runner' ? seat : 'omni'
  return { match, fullKey, perspective }
}

export function watchPath(match: string, fullKey?: string, perspective?: Perspective) {
  const hash = new URLSearchParams({ watch: match })
  if (fullKey) hash.set('full', fullKey)
  if (fullKey && (perspective === 'runner' || perspective === 'corp')) hash.set('as', perspective)
  return '/#' + hash
}

export function parseLobbyLink(input: string, origin: string, publicOrigins: readonly string[] = []) {
  const value = input.trim()
  if (validRoom(value)) return { room: value }
  let url: URL
  try {
    url = new URL(value, origin)
  } catch {
    throw Error('Check the invite link or code.')
  }
  if (!['http:', 'https:'].includes(url.protocol) || url.username || url.password ||
      (url.origin !== origin && !publicOrigins.includes(url.origin)))
    throw Error('This link is for a different server. Open the original link to join there.')
  const watch = watchLink(url)
  if (watch) return watch
  const id = invitedRoom(url)
  if (!id || !validRoom(id)) throw Error('Check the invite link or code.')
  return { room: id }
}
