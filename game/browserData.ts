// Only the playable browser build uses external packs. Walkthroughs and
// Node-based tooling can still run against the source catalog offline.
declare const BROWSER_PACKS: Record<string, string>
export const browserDataEnabled = typeof BROWSER_PACKS !== 'undefined'

export async function loadPack<T>(key: string): Promise<T> {
  const hash = BROWSER_PACKS[key]
  if (!hash) throw Error('Unknown browser data: ' + key)
  const digest = Uint8Array.from(hash.match(/../g)!, byte => parseInt(byte, 16))
  const response = await fetch('/packs/' + key + '/' + hash + '.json', {
    integrity: 'sha256-' + btoa(String.fromCharCode(...digest)),
  })
  if (!response.ok) throw Error('Download failed: ' + key)
  return response.json()
}
