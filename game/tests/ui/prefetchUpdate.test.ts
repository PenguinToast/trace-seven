import assert from 'node:assert/strict'
import test from 'node:test'
import { prefetchUpdate } from '../../ui/prefetchUpdate.ts'

test('A pending update warms only changed, verified files on a visible tab with an eligible connection', t => {
  const script = 'a'.repeat(64), catalog = 'b'.repeat(64), style = 'c'.repeat(64)
  const page = Object.assign(new EventTarget(), {
    visibilityState: 'hidden', querySelector: (selector: string) => selector.includes('/static/' + catalog + '.js'),
  })
  const connection = Object.assign(new EventTarget(), { saveData: true, effectiveType: '3g', type: 'cellular' })
  const browser = { onLine: false, connection }
  const window = new EventTarget()
  for (const [key, value] of Object.entries({ window, document: page, navigator: browser })) {
    const original = Object.getOwnPropertyDescriptor(globalThis, key)
    Object.defineProperty(globalThis, key, { configurable: true, value })
    t.after(() => {
      if (original) Object.defineProperty(globalThis, key, original)
      else Reflect.deleteProperty(globalThis, key)
    })
  }
  const fetch = t.mock.method(globalThis, 'fetch', async () => new Response())
  const cancel = prefetchUpdate({ script: 'd'.repeat(64), catalog, style })
  cancel()
  prefetchUpdate({ script, catalog, style })
  page.visibilityState = 'visible'
  page.dispatchEvent(new Event('visibilitychange'))
  browser.onLine = true
  window.dispatchEvent(new Event('online'))
  connection.saveData = false
  connection.dispatchEvent(new Event('change'))
  connection.type = 'wifi'
  connection.dispatchEvent(new Event('change'))
  assert.equal(fetch.mock.callCount(), 0)
  connection.effectiveType = '4g'
  connection.dispatchEvent(new Event('change'))
  prefetchUpdate({ script, catalog: '../unverified', style })
  assert.deepEqual(fetch.mock.calls.map(({ arguments: [url, init] }) => [url, init?.priority, init?.integrity]), [
    ['/static/' + script + '.js', 'low', 'sha256-' + Buffer.from(script, 'hex').toString('base64')],
    ['/static/' + style + '.css', 'low', 'sha256-' + Buffer.from(style, 'hex').toString('base64')],
  ])
})
