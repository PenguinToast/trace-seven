// Optional local benchmark. Use the built app, real server and a disposable
// schema. Compare runs on the same machine with the same decision digest.
import { createHash } from 'node:crypto'
import { once } from 'node:events'
import { setTimeout as wait } from 'node:timers/promises'
import { library } from '../../lists.ts'
import { openings, prepareOpenings } from '../../rust/seeded.mjs'
import { digest } from '../../server/accounts/credentials.ts'
import { jsonEncoder } from '../../stableJSON.ts'
import { decodeLiveFrame } from '../../ui/liveMessages.ts'
import { localServer, session } from '../server/testServer.ts'

const { chromium } = await import(process.env.PLAYWRIGHT_MODULE ?? 'playwright')
const reduced = process.argv.includes('--reduced')
const stillArt = process.argv.includes('--still-art')
const delay = 1020
const seed = 'power-2'
// Native move signatures are specific to a match. Compare the choice itself.
const decision = jsonEncoder(field => field === 'key' || field === 'archivesQuote')

async function record(cdp) {
  const counts = { Paint: 0, RasterTask: 0, DrawFrame: 0, DroppedFrame: 0 }
  cdp.on('Tracing.dataCollected', ({ value }) => {
    for (const event of value) if (Object.hasOwn(counts, event.name)) counts[event.name]++
  })
  await cdp.send('Performance.enable')
  await cdp.send('Tracing.start', {
    categories: 'devtools.timeline,disabled-by-default-devtools.timeline.frame,disabled-by-default-devtools.timeline,cc',
    transferMode: 'ReportEvents',
  })
  async function metrics() {
    const { metrics } = await cdp.send('Performance.getMetrics')
    return Object.fromEntries(metrics.map(m => [m.name, m.value]))
  }
  const start = await metrics()
  return async () => {
    const end = await metrics()
    const complete = once(cdp, 'Tracing.tracingComplete')
    await cdp.send('Tracing.end')
    await complete
    const keys = ['TaskDuration', 'ScriptDuration', 'LayoutDuration', 'RecalcStyleDuration', 'LayoutCount']
    const delta = key => +(end[key] - start[key]).toFixed(3)
    return { seconds: delta('Timestamp'), ...counts, ...Object.fromEntries(keys.map(k => [k, delta(k)])) }
  }
}

// Tap a direct action only if its center really belongs to that button.
// Multi-step choices use a second connection for the same seat.
async function tap(page, key) {
  const point = await page.evaluate(key => {
    for (const el of document.querySelectorAll('button[data-action="' + CSS.escape(key) + '"]:enabled')) {
      const b = el.getBoundingClientRect()
      const x = b.left + b.width / 2, y = b.top + b.height / 2
      if (b.width && b.height && document.elementFromPoint(x, y)?.closest('button') === el) return { x, y }
    }
  }, key)
  if (!point) return false
  await page.touchscreen.tap(point.x, point.y)
  return true
}

async function play(page, server, peer) {
  const token = 'd'.repeat(64)
  const [id] = await openings(server.database, [{
    seats: {
      corp: { name: 'Opponent', owner: 'AI', account: false, ready: true, deck: library['spar-jinteki'] },
      runner: { name: 'Guest', owner: digest(token), account: false, ready: true, deck: library['spar-anarch'] },
    },
    title: 'Mobile profile', options: { level: 2, seed },
  }])
  const game = session(id)
  const decisions = createHash('sha256')
  const queue = []
  let revision = 0, taps = 0, commands = 0
  const errors = []
  page.on('pageerror', e => errors.push(e))
  page.on('websocket', ws => ws.on('framereceived', ({ payload }) => {
    const frame = decodeLiveFrame(JSON.parse(payload))
    const snapshot = frame.snapshot ?? frame.value
    if (snapshot?.brief?.id !== id || snapshot.brief.revision <= revision) return
    revision = snapshot.brief.revision
    queue.push({ snapshot, at: Date.now() })
  }))
  await page.addInitScript({ path: 'tests/audit/muteAudio.js' })
  await page.addInitScript(({ token, stillArt }) => {
    localStorage.homeScreenTipDismissed = '1'
    if (stillArt) localStorage.animatedArt = 'false'
    localStorage.seatToken = token
  }, { token, stillArt })
  const cdp = await page.context().newCDPSession(page)
  await cdp.send('Emulation.setCPUThrottlingRate', { rate: 4 })
  await page.goto(new URL('/match/' + id, server.url()).href)
  await page.locator('.table').waitFor()
  const animatedArt = await page.locator('html').evaluate(root => root.classList.contains('ambient'))
  // Unlock game audio on the edge of the mat before the opening deal.
  await page.touchscreen.tap(14, 148)
  const finish = await record(cdp)
  for (let step = 1; step <= 400; step++) {
    const deadline = Date.now() + 10_000
    while (!queue.length && Date.now() < deadline && !errors.length) await wait(15)
    if (errors.length) throw errors[0]
    if (!queue.length) throw Error('Timed out waiting for revision ' + step)
    const { snapshot, at } = queue.shift()
    const { brief, view } = snapshot
    if (snapshot.botError || brief.revision !== step) throw Error(snapshot.botError || 'Skipped revision ' + step)
    decisions.update(JSON.stringify([step, view.turn, view.decision, view.phase, view.corp.points, view.runner.points]))
    if (view.winner) {
      await wait(3100)
      if (errors.length) throw errors[0]
      return { seed, reduced, animatedArt, step, taps, commands, winner: view.winner, score: [view.corp.points, view.runner.points],
        digest: decisions.digest('hex').slice(0, 16), ...await finish() }
    }
    if (view.decision !== 'runner') continue
    // Benchmark the browser against the native opponent with a repeatable
    // workload. Consume only offers visible to the Runner at this revision.
    const action = view.actions.find(a => a.kind === 'keep' || a.access === 'steal' ||
      a.dynamic === 'auto-pump-and-break') ??
      view.actions.find(a => a.kind === 'continue' || a.kind === 'end-turn') ??
      view.actions.find(a => a.kind === 'play' && (!a.creditCost || a.creditCost < view.runner.credits)) ??
      view.actions.find(a => a.kind === 'run' && a.server === 'rd' && view.runner.clicks === 1) ??
      view.actions.find(a => a.kind === 'credit') ?? view.actions[0]
    const { key } = action
    decisions.update(decision(action))
    await wait(Math.max(0, at + delay - Date.now()))
    if (await tap(page, key)) {
      const limit = Date.now() + 460
      while (revision === step && Date.now() < limit) await wait(10)
    }
    if (revision > step) taps++
    else {
      commands++
      await peer.send('move', { ...game.stamp(snapshot), key })
    }
  }
  throw Error('Match exceeded the decision limit')
}

const cleanup = []
try {
  prepareOpenings()
  const server = await localServer({ after: fn => cleanup.push(fn) }, { AI_DELAY: String(delay) })
  const peer = await server.browserGuest('', 'd')
  cleanup.push(() => peer.ws.close())
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM })
  cleanup.push(() => browser.close())
  const page = await browser.newPage({
    viewport: { width: 390, height: 844 }, deviceScaleFactor: 3,
    hasTouch: true, isMobile: true, reducedMotion: reduced ? 'reduce' : 'no-preference',
  })
  console.log(await play(page, server, peer))
} finally {
  for (const close of cleanup.reverse()) await close()
}
