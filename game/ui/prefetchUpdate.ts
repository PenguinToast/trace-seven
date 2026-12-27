import { integrity } from '../browserData.ts'
import type { ReleaseInfo } from '../protocol.ts'

type Connection = EventTarget & { saveData?: boolean; type?: string; effectiveType?: string }
const attempted = new Set<string>()

// Populate only the HTTP cache. Never execute a future module, apply its
// styles or change this tab's pins. Reload still validates the new shell.
async function warm(hash: string, extension: 'js' | 'css') {
  try {
    const sri = integrity(hash)
    const url = '/static/' + hash + '.' + extension
    if (attempted.has(url) || document.querySelector('script[src="' + url + '"],link[href="' + url + '"]')) return
    attempted.add(url)
    const response = await fetch(url, { integrity: sri, priority: 'low', signal: AbortSignal.timeout(30_000) })
    if (response.ok) await response.arrayBuffer()
  } catch { /* A network or integrity failure must not interrupt play. */ }
}

export function prefetchUpdate(opening: NonNullable<ReleaseInfo['opening']>) {
  const connection = (navigator as Navigator & { connection?: Connection }).connection
  function start() {
    if (document.visibilityState !== 'visible' || !navigator.onLine || connection?.saveData ||
        connection?.type === 'cellular' || (connection?.effectiveType && connection.effectiveType !== '4g')) return
    stop()
    void warm(opening.script, 'js')
    void warm(opening.catalog, 'js')
    void warm(opening.style, 'css')
  }
  function stop() {
    document.removeEventListener('visibilitychange', start)
    window.removeEventListener('online', start)
    connection?.removeEventListener?.('change', start)
  }
  document.addEventListener('visibilitychange', start)
  window.addEventListener('online', start)
  connection?.addEventListener?.('change', start)
  start()
  return stop
}
