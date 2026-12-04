import type { WatchTarget } from '../../protocol.ts'
import { parsePath, validPathId as validRoom } from '../../routes.ts'

export { validRoom }

// New links carry the private token in the fragment, out of HTTP logs.
export function invitedRoom(url: URL) {
  return new URLSearchParams(url.hash.slice(1)).get('invite') ?? url.searchParams.get('invite')
}

export function watchLink(url: URL): WatchTarget | undefined {
  const hash = new URLSearchParams(url.hash.slice(1))
  const match = hash.get('watch'), fullKey = hash.get('full') ?? undefined
  const watchKey = hash.get('access')
  if (!validRoom(match) || (fullKey !== undefined && !validRoom(fullKey)) || (watchKey !== null && !validRoom(watchKey))) return
  const seat = hash.get('as')
  // A lobby view names the desired perspective. Only the server can grant it.
  const perspective = !fullKey && watchKey ? 'public'
    : seat === 'corp' || seat === 'runner' ? seat : fullKey || seat === 'omni' ? 'omni' : 'public'
  return { match, fullKey, perspective, ...(!fullKey && watchKey && { watchKey }) }
}

export function watchPath({ match, fullKey, watchKey, perspective }: WatchTarget) {
  const hash = new URLSearchParams({ watch: match })
  if (fullKey) hash.set('full', fullKey)
  else if (watchKey) hash.set('access', watchKey)
  if (!watchKey && perspective !== 'public' && (!fullKey || perspective !== 'omni')) hash.set('as', perspective)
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
  const path = parsePath(url.pathname)
  const room = path?.page === 'lobby' || path?.page === 'deck'
    ? new URLSearchParams(url.hash.slice(1)).get('room') ?? path.room : undefined
  const id = invitedRoom(url) ?? room
  if (!id || !validRoom(id)) throw Error('Check the invite link or code.')
  return { room: id }
}
