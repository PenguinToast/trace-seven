// Hardware Chrome benchmark for live gameplay. No desktop window by default.
// PERF_FOREGROUND=1 opts into a visible, focused window for display timing.
// PERF_CHROME can point to a full Chrome for Testing executable.
// PERF_ACTION=payout or advance records three rapid presses as the Corp.
// PERF_ACTION=damage or recap records the Corp view of an ambush.
// PERF_ACTION=encounter compares the first run and two repeats with chat open.
// PERF_INSTALL_MS=225 runs the first encounter just after a confirmed install.
// PERF_INSTALL_RUN=2 or 3 moves that install before a repeat encounter.
// PERF_END_MS=1280 includes the whole stop effect before the next run.
// PERF_WEBGPU=0 uses the SVG fallback. PERF_WEBGPU=1 requires GPU trails.
// PERF_GPU adds raster and shader diagnostics. Use separately from timing.
// PERF_TRACE writes a DevTools trace. PERF_STACKS adds costly attribution.
// PERF_INVALIDATIONS=1 records which elements dirtied layout. Diagnostic only.
// PERF_WARM_INPUT=1 moves the mouse before recording. A fresh macOS renderer
// can block on its first lookup of modifier keys during a synthetic mouse move.
import assert from 'node:assert/strict'
import test from 'node:test'
import { gameTips } from '../gameTips.ts'
import { localServer } from '../tests/server/testServer.ts'
import { button, card, choiceMatch } from '../tests/audit/choiceMatch.mjs'

const { chromium } = await import(process.env.PLAYWRIGHT_MODULE ?? 'playwright')
const prefix = 'play:'
const stacks = !!process.env.PERF_STACKS
const action = process.env.PERF_ACTION ?? 'runner'
assert(['runner', 'encounter', 'payout', 'advance', 'damage', 'recap'].includes(action), 'Unknown PERF_ACTION')
const gpuDetails = process.env.PERF_GPU === '1'
const losses = action === 'damage' ? 1 : action === 'recap' ? 2 : 0
const warmInput = process.env.PERF_WARM_INPUT === '1'
const foreground = process.env.PERF_FOREGROUND === '1'
const installMs = process.env.PERF_INSTALL_MS === undefined ? undefined : Number(process.env.PERF_INSTALL_MS)
assert(installMs === undefined || action === 'encounter' && Number.isFinite(installMs) && installMs >= 0)
const endMs = process.env.PERF_END_MS === undefined ? undefined : Number(process.env.PERF_END_MS)
assert(endMs === undefined || action === 'encounter' && Number.isFinite(endMs) && endMs >= 0)
const installRun = Number(process.env.PERF_INSTALL_RUN ?? 1)
assert([1, 2, 3].includes(installRun) && (installRun === 1 || installMs !== undefined))
const effects = process.env.PERF_WEBGPU
assert(effects === undefined || action === 'encounter' && ['0', '1'].includes(effects))

function report(t, events, work) {
  const marks = events.filter(e => e.name.startsWith(prefix)).sort((a, b) => a.ts - b.ts)
  assert(marks.length > 1)
  const renderer = events.filter(e => e.pid === marks[0].pid)
  const frames = new Map()
  for (const e of renderer) {
    const frame = e.args?.frame_reporter
    if (e.name !== 'PipelineReporter' || !frame) continue
    // Chrome may fork a second report for the same vsync. An update
    // arriving on either path is different from nothing being presented.
    const id = [frame.layer_tree_host_id, frame.frame_source, frame.frame_sequence].join('/')
    if (!frames.has(id)) frames.set(id, { ts: e.ts, states: new Set() })
    frames.get(id).states.add(frame.state)
    if (frame.affects_smoothness) frames.get(id).affectsSmoothness = true
  }
  assert(frames.size, 'Missing compositor reports')
  for (let i = 0; i < marks.length - 1; i++) {
    const inside = e => e.ts >= marks[i].ts && e.ts < marks[i + 1].ts
    const counts = { full: 0, partial: 0, dropped: 0, partialAffectsSmoothness: 0 }
    for (const frame of frames.values()) {
      if (!inside(frame)) continue
      const all = frame.states.has('STATE_PRESENTED_ALL')
      const dropped = frame.states.has('STATE_DROPPED')
      // A partial or late fork can coexist with a successful presentation.
      // Count one result per vsync, excluding slots with no update desired.
      if (all && !dropped && !frame.affectsSmoothness) counts.full++
      else if (all || frame.states.has('STATE_PRESENTED_PARTIAL')) {
        counts.partial++
        // This is a subset of partial presentations, never a fourth outcome.
        if (frame.affectsSmoothness) counts.partialAffectsSmoothness++
      } else if (dropped) counts.dropped++
    }
    const ms = us => +(us / 1000).toFixed(2)
    const result = { action: marks[i].name.slice(prefix.length), ms: ms(marks[i + 1].ts - marks[i].ts), ...counts }
    if (work.length) {
      result.rendererTaskMs = ms((work[i + 1].TaskDuration - work[i].TaskDuration) * 1e6)
      result.scriptMs = ms((work[i + 1].ScriptDuration - work[i].ScriptDuration) * 1e6)
    }
    const main = renderer.filter(e => inside(e) && e.tid === marks[i].tid)
    // Includes synchronous style/layout within the callback. Inspect
    // PERF_STACKS separately to attribute it. This isn't click latency.
    result.longestCallbackMs = ms(main.reduce((max, e) =>
      e.name === 'FunctionCall' ? Math.max(max, e.dur ?? 0) : max, 0))
    for (const [name, key] of [['Layout', 'layout'], ['UpdateLayoutTree', 'style'], ['Paint', 'paint']]) {
      const samples = main.filter(e => e.name === name)
      result[key] = samples.length
      result[key + 'Ms'] = ms(samples.reduce((sum, e) => sum + (e.dur ?? 0), 0))
      if (key === 'layout') {
        const document = samples.filter(e => e.args.endData?.layoutRoots?.some(root => root.nodeName === '#document'))
        result.documentLayouts = document.length
        result.documentLayoutMs = ms(document.reduce((sum, e) => sum + (e.dur ?? 0), 0))
        result.mostDirty = Math.max(0, ...samples.map(e => e.args.beginData?.dirtyObjects ?? 0))
        result.longestLayoutMs = ms(Math.max(0, ...samples.map(e => e.dur ?? 0)))
      }
      if (key === 'style') result.mostRestyled = Math.max(0, ...samples.map(e => e.args.elementCount ?? 0))
    }
    t.diagnostic(JSON.stringify(result))
  }
}

async function fixture(server, t) {
  if (losses) {
    const { id, corp, runner, move, view } = await choiceMatch(server, t, 'echo', {
      corp: { credits: 12, hand: ['palisade'] },
      runner: { credits: 13, hand: ['sure_gamble', 'unity', 'cleaver', 'fermenter', 'buzzsaw'] },
      servers: [{ id: 'hq', ice: ['palisade'] }, { id: 'remote1', root: ['urtica_cipher'] }],
      rig: ['airbladex_jsrf_ed'], rigPower: { airbladex_jsrf_ed: 4 },
    })
    for (const key of ['continue', 'credit', 'credit', 'credit', 'end-turn']) await move(corp, key)
    await move(corp, (await view(corp)).actions[0].key)
    async function ambush(repeat) {
      if (repeat) await move(runner, (await view(runner)).actions.find(a => a.access === 'leave').key)
      const run = (await view(runner)).actions.find(a => a.kind === 'run' && a.server === 'remote1')
      await move(runner, run.key)
      await move(runner, 'continue')
      await move(corp, 'continue')
      const prevent = (await view(runner)).actions.find(a => a.kind === 'choice' && a.mode === 2 - losses)
      return () => move(runner, prevent.key)
    }
    return { id, peer: corp, view, ambush }
  }
  if (action === 'payout' || action === 'advance') {
    const target = action === 'advance' ? 'send_a_message' : 'regolith_mining_license'
    const { id, corp, move, view } = await choiceMatch(server, t, 'localperf', {
      corp: { credits: 20, hand: ['palisade', 'hedge_fund', 'palisade', 'hedge_fund', 'palisade'] },
      runner: { credits: 5 }, rig: ['cleaver', 'buzzsaw', 'mayfly', 'daily_casts', 'docklands_pass'],
      servers: ['hq', 'rd', 'archives', 'remote1', 'remote2', 'remote3'].map(id => ({
        id, ice: ['palisade', 'whitespace'], root: id === 'remote1' ? [target] : [],
      })),
    })
    await move(corp, 'continue')
    if (action === 'payout') {
      await move(corp, (await view(corp)).actions.find(a => a.kind === 'rez' && a.id === target).key)
    }
    return { id, peer: corp, view }
  }
  const { id, corp, runner, move, view } = await choiceMatch(server, t, 'playbench', {
    corp: { credits: 20, hand: ['hedge_fund'], readyIce: 'hq' },
    runner: { credits: 12, hand: ['daily_casts', 'sure_gamble', 'overclock', 'fermenter', 'mayfly'] },
    rig: ['cleaver', 'buzzsaw', 'docklands_pass'],
    servers: ['hq', 'rd', 'archives', 'remote1'].map(id => ({
      id, ice: ['palisade'], root: id === 'remote1' ? ['regolith_mining_license'] : [],
    })),
  })
  for (const key of ['continue', 'credit', 'credit', 'credit', 'end-turn']) await move(corp, key)
  await move(corp, (await view(corp)).actions[0].key) // Discard down to five.
  if (action === 'encounter') {
    for (const [i, text] of ['Ready when you are.', 'Good luck!', 'You too!', "I’ll keep.", 'Same here.', 'GLHF'].entries())
      await (i % 2 ? runner : corp).send('chat', { match: id, text })
  }
  return { id, peer: runner, view }
}

test('Chrome gameplay frames and layout', async t => {
  const server = await localServer(t)
  const { id, peer, view, ambush } = await fixture(server, t)
  await server.db.query('UPDATE accounts SET profile=$1 WHERE username=$2',
    [JSON.stringify({ seenTips: Object.keys(gameTips) }), peer.token])
  const browser = await chromium.launch({
    headless: !foreground, channel: 'chrome', executablePath: process.env.PERF_CHROME, timeout: 15000,
    args: ['--mute-audio', '--window-size=1366,850',
      ...(!foreground ? ['--enable-gpu'] : []),
      ...(!foreground && process.platform === 'darwin' ? ['--use-angle=metal'] : [])],
  })
  t.after(() => browser.close())
  const cdp = await browser.newBrowserCDPSession()
  const { gpu } = await cdp.send('SystemInfo.getInfo')
  const { gpu_compositing, rasterization } = gpu.featureStatus
  const renderer = gpu.auxAttributes.glRenderer
  t.diagnostic(JSON.stringify({ chrome: browser.version(), foreground, renderer, gpu_compositing, rasterization, stacks, gpuDetails, warmInput, action }))
  assert.match(gpu_compositing, /^enabled/)
  assert.match(rasterization, /^enabled/)
  assert(renderer && !/swiftshader|llvmpipe|software/i.test(renderer))
  const page = await browser.newPage({ reducedMotion: 'no-preference',
    ...(foreground ? { viewport: null } : { viewport: { width: 1482, height: 861 }, deviceScaleFactor: 2 }) })
  // A checkout with a symlinked art library can return a perfectly
  // playable board but skip the GPU work of painting the card fronts.
  const missing = new Set()
  page.on('response', response => {
    if (response.status() >= 400 && response.request().resourceType() === 'image')
      missing.add(new URL(response.url()).pathname)
  })
  page.setDefaultTimeout(5000)
  const [name, value] = peer.cookie.split('=')
  await page.context().addCookies([{ name, value, url: server.url() }])
  await page.addInitScript({ path: import.meta.dirname + '/../tests/audit/muteAudio.js' })
  const stats = effects && await page.context().newCDPSession(page)
  if (stats) {
    await stats.send('Performance.enable', { timeDomain: 'threadTicks' })
    await page.addInitScript(on => {
      if (!on) Object.defineProperty(navigator, 'gpu', { value: undefined })
      window.gpuTrails = 0
      if (!navigator.gpu) return
      const configure = GPUCanvasContext.prototype.configure
      GPUCanvasContext.prototype.configure = function (descriptor) {
        if (this.canvas.dataset.effect === 'run') window.gpuTrails++
        return configure.call(this, descriptor)
      }
    }, effects === '1')
  }
  await page.goto(new URL('/match/' + id, server.url()).href)
  const credit = page.locator('.basicCell[data-kind=credit]')
  await (losses ? page.locator('.table') : credit).waitFor()
  await page.evaluate(() => document.fonts.ready)
  if (foreground) await page.bringToFront()
  const gap = n => page.waitForTimeout(n)
  if (warmInput) await page.mouse.move(10, 10)
  await gap(1200)
  const viewport = await page.evaluate(() => [innerWidth, innerHeight, devicePixelRatio])
  t.diagnostic(JSON.stringify({ viewport, build: await page.locator('[name=game-build]').getAttribute('content') }))
  const work = []
  async function mark(action) {
    if (stats) {
      const { metrics } = await stats.send('Performance.getMetrics')
      work.push(Object.fromEntries(metrics.map(m => [m.name, m.value])))
    }
    await page.evaluate(({ label, viewport }) => {
      if (document.hidden || !document.hasFocus()) throw Error('Profiled game tab became inactive')
      if (document.querySelector('.updateNotice')) throw Error('Game build changed during profiling')
      if (String([innerWidth, innerHeight, devicePixelRatio]) !== String(viewport)) throw Error('Window resized')
      performance.mark(label)
    }, { label: prefix + action, viewport })
  }
  let rev = Number(await page.locator('.table').getAttribute('data-revision'))
  async function play(name, target, clickCount = 1, wait = 1000) {
    await mark(name)
    await target.click({ clickCount })
    rev += clickCount
    await page.waitForFunction(rev => Number(document.querySelector('.table').dataset.revision) === rev, rev)
    await gap(wait)
  }
  const daily = card(page, 'Daily Casts')
  async function inspect() {
    await daily.click({ modifiers: ['Shift'] })
    await button(page.locator('.task'), 'Back').waitFor()
    await gap(400)
    await page.keyboard.press('Escape')
    await gap(400)
  }
  if (action === 'encounter') {
    const chat = page.locator('.chatRail .chatButton')
    if (await chat.getAttribute('aria-expanded') !== 'true') await chat.click()
    await inspect()
  }
  const categories = ['devtools.timeline', 'disabled-by-default-devtools.timeline.frame', 'blink.user_timing']
  if (stacks) categories.push('disabled-by-default-devtools.timeline.stack')
  if (process.env.PERF_INVALIDATIONS === '1') categories.push('disabled-by-default-devtools.timeline.invalidationTracking')
  if (gpuDetails) categories.push('gpu', 'viz', 'cc', 'disabled-by-default-gpu.dawn',
    'disabled-by-default-gpu.graphite.dawn', 'disabled-by-default-skia.gpu')
  await browser.startTracing(page, { categories, path: process.env.PERF_TRACE })
  await mark('Idle')
  await gap(1000)
  if (losses) {
    // Separate first use from repeat hits on the same board. The Runner
    // has five cards, so stop the two-card case before lethal damage.
    for (let hit = 1; hit <= (losses === 1 ? 3 : 2); hit++) {
      await mark('Access ' + hit)
      const resolveDamage = await ambush(hit > 1)
      await page.locator('.incomingDamage').waitFor()
      await gap(1000)
      await mark((losses === 1 ? 'Damage reveal ' : 'Damage recap ') + hit)
      await resolveDamage()
      await page.locator(losses === 1 ? '.lossReveal' : '.lossRecap').waitFor({ state: 'attached' })
      // Mark removal in the renderer. A polling round trip can miss
      // several presentations as Chrome retires the receipt's layers.
      const receipt = page.locator('.hitRegion')
      await receipt.evaluate((el, label) => {
        const observer = new MutationObserver(() => {
          if (el.isConnected) return
          performance.mark(label)
          observer.disconnect()
        })
        observer.observe(el.parentElement, { childList: true })
      }, prefix + 'Readout expiry ' + hit)
      await receipt.waitFor({ state: 'detached' })
      await gap(200)
      assert.equal((await view(peer)).events.findLast(e => e.kind === 'damage').lost.length, losses)
    }
  } else if (action === 'payout') await play('Regolith x3', card(page, 'Regolith'), 3)
  else if (action === 'advance') await play('Advance x3', card(page, 'Send a Message'), 3)
  else if (action === 'encounter') {
    for (let run = 1; run <= 3; run++) {
      if (installMs !== undefined && run === installRun) await play('Install', daily, 1, installMs)
      await play('Run HQ ' + run, page.locator('[data-central=hq] .sitename'))
      if (run === 3) break
      await mark('End run ' + run)
      await page.getByRole('button', { name: /Let Palisade/ }).click()
      await credit.waitFor()
      // Settle the outcome before testing an install on a warmed board.
      await gap(endMs ?? (run + 1 === installRun ? 1050 : 600))
      rev = Number(await page.locator('.table').getAttribute('data-revision'))
    }
  } else {
    await mark('Hand hover')
    for (const el of await page.locator('.hand .face').all()) {
      await el.hover()
      await gap(200)
    }
    await page.mouse.move(10, 10)
    await gap(350)
    await mark('Inspect and back')
    await inspect()
    await play('Gain', credit)
    await play('Draw', page.locator('.basicCell[data-kind=draw]'))
    await play('Install', daily)
    await play('Run HQ', page.locator('[data-central=hq] .sitename'))
  }
  await mark('End')
  await gap(200)
  const trace = await browser.stopTracing()
  assert.equal(missing.size, 0, 'Missing artwork: ' + [...missing].join(', '))
  report(t, JSON.parse(trace).traceEvents, work)
  if (stats) {
    const gpuTrails = await page.evaluate(() => window.gpuTrails)
    t.diagnostic(JSON.stringify({ gpuTrails, installMs, installRun, endMs }))
    // Three run signals, three breaker tethers and two ice strikes.
    assert.equal(gpuTrails, effects === '1' ? 8 : 0)
  }
  const end = await view(peer)
  if (action === 'runner') {
    assert(end.rig.some(f => f.id === 'daily_casts'))
    assert.equal(end.run?.server, 'hq')
  } else if (action === 'encounter') assert.equal(end.run?.server, 'hq')
  else if (action === 'payout') assert.equal(end.corp.credits, 27)
  else if (action === 'advance') assert.equal(end.servers.find(s => s.id === 'remote1').root[0].counters.advancement, 3)
  await page.close()
})
