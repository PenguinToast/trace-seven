// New links carry the private token in the fragment, out of HTTP logs.
export function invitedRoom(url: URL) {
  return new URLSearchParams(url.hash.slice(1)).get('invite') ?? url.searchParams.get('invite')
}

export function validRoom(id: string) {
  return /^[A-Za-z0-9_-]{1,80}$/.test(id)
}

export function parseInvite(input: string, origin: string) {
  const value = input.trim()
  if (validRoom(value)) return value
  let url: URL
  try {
    url = new URL(value, origin)
  } catch {
    throw Error('Check the invite link or code.')
  }
  if (url.origin !== origin) throw Error('This invite is for a different server. Open the original link to join there.')
  const id = invitedRoom(url)
  if (!id || !validRoom(id)) throw Error('Check the invite link or code.')
  return id
}
