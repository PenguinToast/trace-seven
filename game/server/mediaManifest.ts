import { extname, resolve } from 'node:path'

// The build and the game share this format. The object name is never taken
// from a request or from image metadata other than the verified SHA and type.
export type MediaEntry = { path: string; sha256: string; size: number }
export const printedPath = /^\/art\/objects\/([0-9a-f]{2})\/(\1[0-9a-f]{62})\.(jpg|png|webp)$/
// A validated logical path has the same source in offline play, the
// media exporter and the browser test harness.
export const preparedZoom = (path: string) => path.startsWith('/translations/hd/')
export const checkoutMediaPath = (path: string) =>
  resolve(import.meta.dirname, '..', (printedPath.test(path) ? '../library' :
    preparedZoom(path) ? '.print-cache' : 'public') + path)

const namedPath = /^\/(?:[\w-]+\/)*[\w-]+\.(?:jpg|webp|png|ico|svg|mp3|ttf|txt)$/
export const objectName = (entry: MediaEntry) => entry.sha256 + extname(entry.path)
export const mediaPath = (entry: MediaEntry) => '/static/' + objectName(entry)

export function mediaEntries(json: string): MediaEntry[] {
  const manifest = JSON.parse(json)
  if (manifest?.version !== 1 || !Array.isArray(manifest.assets) || !manifest.assets.length)
    throw Error('Invalid media manifest')
  let previous = ''
  for (const entry of manifest.assets) {
    if (!entry || typeof entry.path !== 'string' || !namedPath.test(entry.path) ||
      entry.path <= previous || typeof entry.sha256 !== 'string' || !/^[a-f0-9]{64}$/.test(entry.sha256) ||
      !Number.isSafeInteger(entry.size) || entry.size <= 0)
      throw Error('Invalid media manifest entry')
    if (entry.path.startsWith('/art/') && printedPath.exec(entry.path)?.[2] !== entry.sha256)
      throw Error('Printed card art has the wrong fingerprint')
    previous = entry.path
  }
  return manifest.assets
}
