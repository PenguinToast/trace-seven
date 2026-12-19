// Hardware Chrome benchmark for live gameplay. No desktop window by default.
// PERF_FOREGROUND=1 opts into a visible, focused window for display timing.
// PERF_CHROME can point to a full Chrome for Testing executable.
// PERF_ACTION=payout or advance records three rapid presses as the Corp.
// PERF_ACTION=damage or recap records the Corp view of an ambush.
// PERF_ACTION=discard watches public discards on three consecutive Runner turns.
// PERF_ACTION=encounter compares the first run and two repeats. Desktop keeps chat open.
// PERF_ACTION=breaker prices a changing subset of Pharos with three offers, then pays.
// PERF_ACTION=inspect compares opening and closing one card eight times in a match.
// PERF_BUSY=1 uses eight defended servers and eight installed Runner cards.
// PERF_PHONE=1 taps the controls in an emulated 390×844 portrait viewport.
// These two switches apply to runner, encounter, breaker, inspect and discard.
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
import { localServer, session } from '../tests/server/testServer.ts'
import { button, card, choiceMatch } from '../tests/audit/choiceMatch.mjs'
import { compositor, gapStats } from './compositor.mjs'

const { chromium } = await import(process.env.PLAYWRIGHT_MODULE ?? 'playwright')
const prefix = 'play:'
const stacks = !!process.env.PERF_STACKS
const action = process.env.PERF_ACTION ?? 'runner'
assert(['runner', 'encounter', 'breaker', 'inspect', 'payout', 'advance', 'damage', 'recap', 'discard'].includes(action), 'Unknown PERF_ACTION')
const gpuDetails = process.env.PERF_GPU === '1'
const losses = action === 'damage' ? 1 : action === 'recap' ? 2 : 0
const warmInput = process.env.PERF_WARM_INPUT === '1'
const foreground = process.env.PERF_FOREGROUND === '1'
const busy = process.env.PERF_BUSY === '1'
const phone = process.env.PERF_PHONE === '1'
assert(!(busy || phone) || ['runner', 'encounter', 'breaker', 'inspect', 'discard'].includes(action))
const installMs = process.env.PERF_INSTALL_MS === undefined ? undefined : Number(process.env.PERF_INSTALL_MS)
assert(installMs === undefined || action === 'encounter' && Number.isFinite(installMs) && installMs >= 0)
const endMs = process.env.PERF_END_MS === undefined ? undefined : Number(process.env.PERF_END_MS)
assert(endMs === undefined || action === 'encounter' && Number.isFinite(endMs) && endMs >= 0)
const installRun = Number(process.env.PERF_INSTALL_RUN ?? 1)
assert([1, 2, 3].includes(installRun) && (installRun === 1 || installMs !== undefined))
const effects = process.env.PERF_WEBGPU
assert(effects === undefined || ['runner', 'encounter'].includes(action) && ['0', '1'].includes(effects))

function report(t, events, work) {
  const marks = events.filter(e => e.name.startsWith(prefix)).sort((a, b) => a.ts - b.ts)
  assert(marks.length > 1)
  const renderer = events.filter(e => e.pid === marks[0].pid)
  const { frames, gaps } = compositor(renderer)
  assert(frames.length && gaps.length, 'Missing compositor reports or presentation timestamps')
  for (let i = 0; i < marks.length - 1; i++) {
    const inside = e => e.ts >= marks[i].ts && e.ts < marks[i + 1].ts
    const counts = { full: 0, partial: 0, dropped: 0, partialAffectsSmoothness: 0 }
    for (const frame of frames) {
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
    const result = { action: marks[i].name.slice(prefix.length), ms: ms(marks[i + 1].ts - marks[i].ts),
      ...counts, ...gapStats(gaps.filter(inside)) }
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
      if (key === 'style') {
        result.mostRestyled = Math.max(0, ...samples.map(e => e.args.elementCount ?? 0))
        result.restyled = samples.reduce((sum, e) => sum + (e.args.elementCount ?? 0), 0)
        result.restylesOver400 = samples.filter(e => e.args.elementCount > 400).length
      }
    }
    if (result.action.startsWith('Pick ')) result.gridRefits = main.filter(e => e.name === 'breaker-refit').length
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
  const sites = ['hq', 'rd', 'archives', 'remote1']
  const breaker = action === 'breaker'
  const rig = breaker ? ['cleaver', 'cleaver', 'gauss'] : ['cleaver', 'buzzsaw', 'docklands_pass']
  if (busy) {
    sites.push('remote2', 'remote3', 'remote4', 'remote5')
    rig.push('carnivore', 'dzmz_optimizer', 't400_memory_diamond', 'verbal_plasticity', 'smartware_distributor')
  }
  // Keep the encounter ice outermost on HQ and use at most three copies of each ice.
  const outer = breaker ? 'pharos' : 'palisade'
  const ice = ['karuna', 'diviner', outer, 'tithe', 'ping', 'whitespace', 'funhouse', 'ballista']
  const { id, corp, runner, move, view } = await choiceMatch(server, t, 'playbench', {
    corp: { credits: 20, hand: ['hedge_fund'], readyIce: 'hq' },
    runner: { credits: breaker ? 30 : 12, hand: ['daily_casts', 'sure_gamble', 'overclock', 'fermenter', 'mayfly'] },
    rig,
    servers: sites.map((id, i) => ({
      id, ice: busy ? [0, 1, 2].map(step => ice[(i + step) % ice.length]) : [outer],
      root: i < 3 ? [] : [i % 2 ? 'regolith_mining_license' : 'spin_doctor'],
    })),
  })
  async function passCorpTurn() {
    for (const key of ['continue', 'credit', 'credit', 'credit', 'end-turn']) await move(corp, key)
    await move(corp, (await view(corp)).actions[0].key) // Discard down to five.
  }
  await passCorpTurn()
  if (busy) {
    const board = await view(runner)
    assert.equal(board.rig.length, rig.length)
    assert.equal(board.servers.length, sites.length)
    assert(board.servers.every(s => s.ice.length === 3))
  }
  if (action === 'encounter') {
    for (const [i, text] of ['Ready when you are.', 'Good luck!', 'You too!', "I’ll keep.", 'Same here.', 'GLHF'].entries())
      await (i % 2 ? runner : corp).send('chat', { match: id, text })
  }
  if (action === 'discard') {
    const { watch, stamp } = session(id)
    async function prepareDiscard(nextTurn) {
      if (nextTurn) await passCorpTurn()
      let s = await watch(runner)
      while (s.view.runner.clicks) {
        const { hand, handSize } = s.view.runner
        await move(runner, hand.length < handSize + 3 ? 'draw' : 'credit')
        s = await watch(runner)
      }
      assert.equal(s.view.runner.hand.length - s.view.runner.handSize, 3)
      const { key } = s.view.actions.find(a => a.kind === 'end-turn')
      const discards = s.view.runner.hand.slice(0, 3).map(f => f.uid)
      return {
        revision: s.brief.revision,
        discard: () => runner.send('move', { ...stamp(s), key: 'discard/' + key, discards }),
      }
    }
    return { id, peer: corp, view, prepareDiscard }
  }
  return { id, peer: runner, view }
}

test('Chrome gameplay frames and layout', async t => {
  const server = await localServer(t)
  const { id, peer, view, ambush, prepareDiscard } = await fixture(server, t)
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
    ...(phone ? { viewport: { width: 390, height: 844 }, deviceScaleFactor: 3, isMobile: true, hasTouch: true }
      : foreground ? { viewport: null } : { viewport: { width: 1482, height: 861 }, deviceScaleFactor: 2 }) })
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
  await (losses || prepareDiscard ? page.locator('.table') : credit).waitFor()
  await page.evaluate(() => document.fonts.ready)
  if (foreground) await page.bringToFront()
  const gap = n => page.waitForTimeout(n)
  if (warmInput) await page.mouse.move(10, 10)
  await gap(1200)
  const viewport = await page.evaluate(() => [innerWidth, innerHeight, devicePixelRatio])
  t.diagnostic(JSON.stringify({ viewport, busy, phone, build: await page.locator('[name=game-build]').getAttribute('content') }))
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
  const press = (target, clickCount = 1) => phone ? target.tap() : target.click({ clickCount })
  async function play(name, target, clickCount = 1, wait = 1000) {
    await mark(name)
    await press(target, clickCount)
    rev += clickCount
    await page.waitForFunction(rev => Number(document.querySelector('.table').dataset.revision) === rev, rev)
    await gap(wait)
  }
  const daily = card(page, 'Daily Casts')
  async function inspect(repeat) {
    if (repeat) await mark('Inspect ' + repeat)
    if (phone) await button(page, 'Inspect Daily Casts').tap()
    else await daily.click({ modifiers: ['Shift'] })
    const back = button(page.locator('.task'), 'Back')
    await back.waitFor()
    await gap(400)
    if (repeat) await mark('Back ' + repeat)
    if (phone) await back.tap()
    else await page.keyboard.press('Escape')
    await gap(400)
    if (repeat) await back.waitFor({ state: 'hidden' })
  }
  if (action === 'encounter') {
    const chat = page.locator('.chatRail .chatButton')
    if (phone) {
      const dismiss = button(page, 'Dismiss message preview')
      if (await dismiss.isVisible()) await dismiss.tap()
    } else if (await chat.getAttribute('aria-expanded') !== 'true') await chat.click()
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
  } else if (prepareDiscard) {
    for (let turn = 1; turn <= 3; turn++) {
      await mark('Prepare turn ' + turn)
      const { revision, discard } = await prepareDiscard(turn > 1)
      await page.locator('.table[data-revision="' + revision + '"]').waitFor()
      await gap(1200)
      await mark('Public discard ' + turn)
      await discard()
      const spread = page.locator('.opponentDiscard')
      await spread.waitFor({ state: 'attached' })
      assert.equal(await spread.locator('.discardSheet').count(), 3)
      await spread.waitFor({ state: 'detached' })
      await gap(200)
    }
  } else if (action === 'payout') await play('Regolith x3', card(page, 'Regolith'), 3)
  else if (action === 'advance') await play('Advance x3', card(page, 'Send a Message'), 3)
  else if (action === 'breaker') {
    await play('Run HQ', page.locator('[data-central=hq] .node'))
    const offers = page.locator('.breakConfirm')
    assert.equal(await offers.count(), 3)
    await page.locator('.task').evaluate(el => {
      // Count entries into measurement mode, even if cleared within a commit.
      new MutationObserver(records => {
        for (const r of records) if (r.oldValue === null) performance.mark('breaker-refit')
      }).observe(el, { subtree: true, attributeFilter: ['data-sizing'], attributeOldValue: true })
    })
    for (const [i, sub] of [0, 1, 0, 1, 1, 2].entries()) {
      await mark('Pick ' + (i + 1))
      await press(page.locator('[data-sub="' + sub + '"]'))
      await gap(200)
    }
    assert.equal(await page.locator('.subRow[aria-pressed=true]').count(), 2)
    await play('Pay to break two', offers.first())
    const hq = (await view(peer)).servers.find(s => s.id === 'hq')
    assert.deepEqual(hq.ice.at(-1).subs.map(s => !!s.broken), [false, true, true])
  } else if (action === 'encounter') {
    for (let run = 1; run <= 3; run++) {
      if (installMs !== undefined && run === installRun) await play('Install', daily, 1, installMs)
      await play('Run HQ ' + run, page.locator('[data-central=hq] .node'))
      if (run === 3) break
      await mark('End run ' + run)
      await press(page.getByRole('button', { name: /Let Palisade/ }))
      await credit.waitFor()
      // Settle the outcome before testing an install on a warmed board.
      await gap(endMs ?? (run + 1 === installRun ? 1050 : 600))
      rev = Number(await page.locator('.table').getAttribute('data-revision'))
    }
  } else {
    if (!phone) {
      await mark('Hand hover')
      for (const el of await page.locator('.hand .face').all()) {
        await el.hover()
        await gap(200)
      }
      await page.mouse.move(10, 10)
      await gap(350)
    }
    if (action === 'inspect') {
      for (let i = 1; i <= 8; i++) await inspect(i)
      assert.equal(Number(await page.locator('.table').getAttribute('data-revision')), rev)
    } else {
      await mark('Inspect and back')
      await inspect()
      await play('Gain', credit)
      await play('Draw', page.locator('.basicCell[data-kind=draw]'))
      await play('Install', daily)
      await play('Run HQ', page.locator('[data-central=hq] .node'))
    }
  }
  await mark('End')
  await gap(200)
  const trace = await browser.stopTracing()
  assert.equal(missing.size, 0, 'Missing artwork: ' + [...missing].join(', '))
  report(t, JSON.parse(trace).traceEvents, work)
  if (stats) {
    const gpuTrails = await page.evaluate(() => window.gpuTrails)
    t.diagnostic(JSON.stringify({ gpuTrails, installMs, installRun, endMs }))
    // Each run has a signal and a breaker tether. Encounter also shows two ice strikes.
    const expected = action === 'encounter' ? 8 : 2
    assert.equal(gpuTrails, effects === '1' ? expected : 0)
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
