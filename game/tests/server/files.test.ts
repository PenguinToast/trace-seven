import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { createServer } from 'node:http'
import type { AddressInfo } from 'node:net'
import { test, type TestContext } from 'node:test'
import { cards } from '../../catalog.ts'
import { securityHeaders, serveAsset } from '../../server/files.ts'
import { archivedBundles, bundleSchema, publishBundles, type FindBundle } from '../../server/bundles.ts'
import { testDB } from './testServer.ts'
import { script } from '../../story/recordedLines.ts'
import { fullArt } from '../../ui/cards/cardArt.ts'

async function host(t: TestContext, findBundle?: FindBundle) {
  const server = createServer((req, res) => {
    securityHeaders(res, true)
    void serveAsset(req, res, req.url!.split('?')[0], 'https://table.example', findBundle)
  })
  await new Promise<void>(done => server.listen(0, '127.0.0.1', done))
  t.after(() => server.close())
  const port = (server.address() as AddressInfo).port
  return (path: string, init?: RequestInit) => fetch('http://127.0.0.1:' + port + path, init)
}

test('Only game assets are exposed, and only the game page can run scripts', async t => {
  const get = await host(t)
  for (const path of ['/voice-auditions.html', '/voice/preview.mp3', '/game.js.map']) {
    const r = await get(path)
    assert.equal(r.status, 404)
    assert.equal(r.headers.get('cache-control'), 'no-store')
    assert.equal(r.headers.get('x-content-type-options'), 'nosniff')
    assert.match(r.headers.get('content-security-policy')!, /default-src 'none'/)
  }
  assert.equal((await get('/', { method: 'POST' })).status, 405)
  for (const path of ['/', '/index.html', '/rules', '/privacy']) {
    const r = await get(path, { method: 'HEAD' })
    assert.equal(r.status, 200)
    const csp = r.headers.get('content-security-policy')!
    assert.match(csp, /frame-ancestors 'none'/)
    assert.equal(r.headers.get('cross-origin-resource-policy'), 'same-origin')
    if (path === '/rules' || path === '/privacy') {
      assert.match(csp, /default-src 'none'/)
      assert.doesNotMatch(csp, /script-src/)
    } else {
      assert.match(csp, /script-src 'self'/)
      assert.match(csp, /connect-src 'self' wss:\/\/table\.example/)
      assert.doesNotMatch(csp, /unsafe-inline|unsafe-eval/)
    }
  }
})

test('Mutable files revalidate, while catalog image hashes cache across games', async t => {
  const get = await host(t)
  const f = Object.values(cards)[0]
  for (const path of ['/', '/back-orbit.webp', '/back-koi.webp', f.art, fullArt(f.art)]) {
    const first = await get(path)
    assert.equal(first.status, 200, path)
    const hash = createHash('sha256').update(Buffer.from(await first.arrayBuffer())).digest('hex')
    assert.equal(first.headers.get('etag'), `W/"${hash}"`)
    const cached = await get(path, { headers: { 'If-None-Match': first.headers.get('etag')! } })
    assert.equal(cached.status, 304)
    assert.match(cached.headers.get('cache-control')!, path.startsWith('/art/') ? /immutable/ : /no-cache/)
    assert.equal(cached.headers.get('content-security-policy'), first.headers.get('content-security-policy'))
  }
})

test('Current bundles cache under the exact content hash and unknown versions return a cache miss', async t => {
  const get = await host(t)
  const shell = await (await get('/')).text()
  for (const name of ['game.js', 'game.css']) {
    const raw = await get('/' + name)
    const bytes = Buffer.from(await raw.arrayBuffer())
    const hash = createHash('sha256').update(bytes).digest('hex')
    const current = '/' + name + '?v=' + hash
    assert.ok(shell.includes('"' + current + '"'))
    assert.equal(raw.headers.get('cache-control'), 'no-cache')
    const fresh = await get(current, { headers: { 'If-None-Match': '"old-build"' } })
    assert.equal(fresh.status, 200)
    assert.deepEqual(Buffer.from(await fresh.arrayBuffer()), bytes)
    assert.equal(fresh.headers.get('cache-control'), 'public,max-age=31536000,immutable')
    const cached = await get(current, { headers: { 'If-None-Match': `W/"${hash}"` } })
    assert.equal(cached.status, 304)
    assert.equal(cached.headers.get('cache-control'), fresh.headers.get('cache-control'))
    const stale = await get('/' + name + '?v=' + '0'.repeat(64), {
      redirect: 'manual', headers: { 'If-None-Match': '*' },
    })
    assert.equal(stale.status, 404)
    assert.equal(stale.headers.get('location'), null)
    assert.equal(stale.headers.get('cache-control'), 'no-store')
  }
})

test('any replica serves exact bytes from recent browser releases during a rolling update', async t => {
  const { db } = await testDB(t)
  await db.query(bundleSchema)
  const get = await host(t, archivedBundles(db))
  const js = (n: number) => Buffer.from('let release = ' + n)
  const css = Buffer.from('p { color: blue }')
  const hash = (body: Buffer) => createHash('sha256').update(body).digest('hex')
  const publish = (n: number) => publishBundles(db, n, async path => path === '/game.js' ? js(n) : css)
  for (let i = 1; i <= 10; i++) await publish(i)
  await publish(1) // restarting an old init cannot evict an active version
  assert.deepEqual((await db.query('SELECT path, count(*)::int AS n FROM release_bundles GROUP BY path ORDER BY path')).rows,
    [{ path: '/game.css', n: 1 }, { path: '/game.js', n: 8 }])
  for (const [path, bytes] of [['/game.js', js(9)], ['/game.js', js(10)], ['/game.css', css]] as const) {
    const url = path + '?v=' + hash(bytes)
    const r = await get(url, { redirect: 'manual' })
    assert.equal(r.status, 200)
    assert.deepEqual(Buffer.from(await r.arrayBuffer()), bytes)
    assert.equal(r.headers.get('etag'), `W/"${hash(bytes)}"`)
    assert.equal(r.headers.get('cache-control'), 'public,max-age=31536000,immutable')
    assert.equal((await get(url, { method: 'HEAD' })).headers.get('content-length'), String(bytes.length))
    assert.equal((await get(url, { headers: { 'If-None-Match': r.headers.get('etag')! } })).status, 304)
  }
  const expired = await get('/game.js?v=' + hash(js(1)))
  assert.equal(expired.status, 404)
  assert.equal(expired.headers.get('cache-control'), 'no-store')
})

test('Campaign audio supports byte probes, suffix ranges and full playback', async t => {
  const get = await host(t)
  const clip = '/voice/' + script.keys().next().value + '.mp3'
  const whole = await get(clip)
  assert.equal(whole.status, 200)
  assert.equal(whole.headers.get('cache-control'), 'no-cache')
  assert.equal(whole.headers.get('content-type'), 'audio/mpeg')
  const bytes = Buffer.from(await whole.arrayBuffer())
  for (const [range, offset] of [['0-1', 0], ['-2', bytes.length - 2]] as const) {
    const part = await get(clip, { headers: { Range: 'bytes=' + range } })
    assert.equal(part.status, 206)
    assert.equal(part.headers.get('content-range'), `bytes ${offset}-${offset + 1}/${bytes.length}`)
    assert.deepEqual(Buffer.from(await part.arrayBuffer()), bytes.subarray(offset, offset + 2))
  }
  const outside = await get(clip, { headers: { Range: `bytes=${bytes.length}-` } })
  assert.equal(outside.status, 416)
  assert.equal(outside.headers.get('cache-control'), 'no-store')
})
