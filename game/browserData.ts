// Only the playable browser build uses external packs. Walkthroughs and
// Node-based tooling can still run against the source catalog offline.
declare const BROWSER_PACKS: boolean
export const browserDataEnabled = typeof BROWSER_PACKS !== 'undefined' && BROWSER_PACKS

const requests = new Map<string, Promise<unknown>>()
export function loadPack<T>(key: string): Promise<T> {
  if (!requests.has(key)) requests.set(key, download(key).catch(error => {
    requests.delete(key)
    throw error
  }))
  return requests.get(key) as Promise<T>
}

async function download(key: string) {
  const hash = document.querySelector<HTMLMetaElement>('meta[name="pack-' + key + '"]')?.content
  if (!hash) throw Error('Unknown browser data: ' + key)
  return fetchPack('/packs/' + key + '/' + hash + '.json', hash)
}

export function integrity(hash: string) {
  if (!/^[a-f0-9]{64}$/.test(hash)) throw Error('Invalid browser file digest')
  const digest = Uint8Array.from(hash.match(/../g)!, byte => parseInt(byte, 16))
  return 'sha256-' + btoa(String.fromCharCode(...digest))
}

export async function fetchPack<T>(url: string, hash: string): Promise<T> {
  const response = await fetch(url, {
    integrity: integrity(hash),
    // A stalled shared request must release the opening screen and allow retry.
    signal: AbortSignal.timeout(30_000),
  })
  if (!response.ok) throw Error('Browser data download failed')
  return response.json()
}
