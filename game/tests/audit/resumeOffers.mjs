import assert from 'node:assert/strict'
import { mkdirSync, readFileSync } from 'node:fs'
import { library } from '../../lists.ts'
import { archiveStep, readArchiveBase } from '../../server/boardStorage.ts'
import { deal, restorePosition } from '../../server/recording.ts'
import { matchStore } from '../../server/matchStore.ts'
import { saveMatch } from '../../server/saveMatch.ts'
import { playedMove } from '../../engine/playbackMove.ts'
import { msg } from '../../engine/messages.ts'
import { translated } from '../../ui/i18n/messages.ts'
import { language } from '../../ui/i18n/translator.ts'
import { counter } from '../../engine/logMessages.ts'
import { peerSeat, session } from '../server/testServer.ts'
import { button } from './choiceMatch.mjs'
import { responsive, reachable } from './responsive.mjs'

const quote = view => view.actions.find(a => a.dynamic === 'auto-pump-and-break')
const locales = ['en', ...translated]
const captureDir = process.env.REVIEW_DIR
if (captureDir) mkdirSync(captureDir, { recursive: true })
let next = 0

// Delay one history RPC without holding back board updates or the vote itself.
function holdHistory() {
  const send = WebSocket.prototype.send
  WebSocket.prototype.send = function(data) {
    if (JSON.parse(data).op !== 'history') return send.call(this, data)
    WebSocket.prototype.send = send
    window.releaseHistory = fail => {
      delete window.releaseHistory
      // Ask for a missing timeline to get a genuine server error.
      send.call(this, fail ? JSON.stringify({ ...JSON.parse(data), match: 'missing' }) : data)
    }
  }
}

// Seed the disposable database before the first browser opens the game.
// Write the setup at the old versions too so the rewind picker has real
// surrounding decisions (the last one kept is the run on HQ).
async function oldEncounter(server, t) {
  const corp = await server.peer('Lex'), runner = await server.peer('Kai')
  t.after(() => { corp.ws.close(); runner.ws.close() })
  const format = 'unlimited'
  const seat = (peer, deck, cards) => ({ ...peerSeat(peer.token), deck: { ...deck, format, cards: { ...deck.cards, ...cards } } })
  const room = await corp.send('room', { side: 'corp', format, private: true })
  await runner.send('join', { room, side: 'runner' })
  const store = matchStore(server.db)
  const m = await store.create({
    corp: seat(corp, library['starter-corp'], { midway_station_grid: 1, rototurret: 1 }),
    runner: seat(runner, library['starter-runner'], { revolver: 1 }),
  }, 'Resume an unpaid break', { room, seed: 'rototurret', setup: {
    corp: { readyIce: 'hq', credits: 10 }, runner: { credits: 2 }, rig: ['revolver'], rigPower: { revolver: 3 },
    servers: [{ id: 'hq', ice: ['rototurret'], root: ['midway_station_grid'] }],
  } })
  const game = deal(m)
  game.cardPoolVersion = m.cardPoolVersion = 8
  game.timingVersion = 10
  let base
  function freeze(fact) {
    const saved = archiveStep({ frame: game.frame(true), menu: game.menu(), build: 'earlier-engine' },
      fact, m.head, base, game)
    base = saved.base
    return saved.bytes
  }
  await server.db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=0', [m.id, freeze({ kind: 'opening' })])
  for (const kind of ['keep', 'keep', 'rez', 'credit', 'credit', 'credit', 'end-turn', 'select', 'run']) {
    const side = game.actingSeat
    const decision = game.project(side)
    const a = decision.actions.find(a => a.kind === kind && (kind !== 'run' || a.server === 'hq'))
    game.apply(side, a.key)
    const parent = m.head
    m.head = ++m.revision
    const frame = freeze(playedMove(decision, a.key))
    await saveMatch(server.db, m, { parent, side, frame, decision })
  }
  const old = quote(game.project('runner'))
  assert.equal(old.creditCost, 0)
  await store.saveRoom({ ...await store.get('rooms', room), match: m.id })
  return { m, corp, runner, old }
}

responsive('Resume and rewind a repriced Revolver break', async ({ server, t, open, choose, press, viewport, touch, mixedPrimary }) => {
  const locale = process.env.REWIND_LOCALE ?? locales[next++ % locales.length]
  assert(locales.includes(locale))
  t.diagnostic(locale)
  const strings = language(locale, locale === 'en' ? undefined : JSON.parse(readFileSync('data/languages/' + locale + '.json')))
  const { m, corp, runner, old } = await oldEncounter(server, t)
  const { watch, stamp } = session(m.id)
  const localized = page => page.locator('html[lang="' + locale + '"] .task').waitFor()
  const [c, r] = await Promise.all([corp, runner].map(peer => open('/match/' + m.id, peer, locale)))
  await Promise.all([c, r].map(localized))
  const capture = async (page, name) => {
    if (captureDir) await page.screenshot({ path: captureDir + '/' + [name, viewport.width, viewport.height, locale].join('-') + '.png' })
  }
  const confirm = r.locator('.breakConfirm:not([data-trash])')
  const second = r.locator('button.subRow[data-sub="1"]')
  async function price(n) {
    const cost = n + '₡ + ' + strings.translate(counter(n, 'power'))
    await reachable(confirm)
    const label = await confirm.getAttribute('aria-label')
    assert(label.includes(strings.text(cost)), label)
    if (n === 2) assert.equal(await confirm.getAttribute('data-action'), quote((await watch(runner)).view).key)
    const amount = confirm.locator('.quoteSlot > span:first-child')
    assert.equal((await amount.innerText()).replace(/\s+/g, ' '), cost)
    assert.equal(await c.locator('.breakConfirm:enabled').count(), 0)
  }
  async function state(broken) {
    for (const peer of [runner, corp]) {
      const { view } = await watch(peer)
      const spent = broken.filter(Boolean).length
      assert.equal(view.runner.credits, 2 - spent)
      assert.equal(view.rig[0].counters.power, 3 - spent)
      const ice = view.servers.find(s => s.id === 'hq').ice[0]
      assert.deepEqual(ice.subs.map(s => s.broken), broken)
    }
  }
  async function rejectOld(key) {
    const now = await watch(runner)
    assert.equal(quote(now.view).creditCost, 2)
    assert.notEqual(key, quote(now.view).key)
    await assert.rejects(runner.send('move', { ...stamp(now), key }), /choice|action|changed/i)
    assert.equal((await watch(runner)).brief.revision, now.brief.revision)
    return quote(now.view).key
  }
  const first = await rejectOld(old.key)
  await price(2)
  await capture(r, 'price-2')
  await press(second)
  await price(1)
  await capture(r, 'price-1')
  // A draft selection is local. Reload shows the full, unpaid price.
  await r.reload()
  await localized(r)
  await price(2)
  await state([false, false])
  await choose(confirm)
  await r.locator(`.table[data-revision="${m.revision + 1}"]`).waitFor()
  await state([true, true])

  async function requestRewind(count = 1) {
    await press(c.locator('.historyTools button[aria-haspopup=dialog]'))
    const step = c.locator('.rewindStep').nth(-count)
    await reachable(step)
    await press(step)
    const request = button(c, strings.t('Request rewind'))
    await reachable(request)
    await choose(request)
    await r.locator('.proposal').waitFor()
  }
  async function finishHistory(answer, name) {
    await r.waitForFunction(() => !!window.releaseHistory)
    await r.evaluate(() => document.fonts.ready)
    await reachable(answer)
    assert(await answer.isEnabled())
    await capture(r, name + '-pending')
    const before = await answer.boundingBox()
    await r.evaluate(() => window.releaseHistory())
    const kept = r.locator('.proposal .reviewPoint:not([data-status]):not([role=status]) .decisionTitle')
    await kept.waitFor()
    const after = await answer.boundingBox()
    assert(Math.abs(after.y - before.y) <= 1, `Rewind answer moved from ${before.y} to ${after.y}`)
    assert(await r.locator('.proposalReview').evaluate(review => {
      const undo = review.querySelector('[data-status="undo"] .decisionTitle').getBoundingClientRect()
      const box = review.getBoundingClientRect()
      return undo.top >= box.top - 1 && undo.bottom <= box.bottom + 1
    }), 'The previous decision pushed the payment being undone out of the review')
    assert(await answer.evaluate((b, { x, y, width, height }) =>
      b.contains(document.elementFromPoint(x + width / 2, y + height / 2)), before),
      'Loading the last kept decision moved the rewind answer away from the pointer')
    await capture(r, name)
    return kept.innerText()
  }
  async function timingHelp(page, peer) {
    const proposal = (await watch(peer)).rewind.proposal
    const count = page.locator('.proposal .rewindCount')
    const help = count.locator('.timingHelp')
    const tip = count.locator('.timingHelp + [role=tooltip]')
    await reachable(help)
    const tapping = touch || (mixedPrimary && peer === runner)
    if (tapping) await choose(help)
    else if (peer === corp) await help.hover()
    else {
      // Keyboard focus can open the readout without a second activation.
      await help.focus()
      if (!await tip.evaluate(el => el.matches(':popover-open'))) await help.press('Enter')
    }
    await tip.waitFor()
    await reachable(tip)
    assert((await tip.innerText()).includes(strings.t('Timing settings rewind too.')))
    if (peer === runner) await capture(page, 'rewind-help')
    if (tapping) await choose(help)
    else await page.keyboard.press('Escape')
    await tip.waitFor({ state: 'hidden' })
    assert(await page.locator('.proposal').isVisible())
    assert.equal((await watch(peer)).rewind.proposal, proposal)
  }
  const dismissed = () => Promise.all([c, r].map(page => page.locator('.proposal').waitFor({ state: 'hidden' })))
  for (const agree of [false, true]) {
    if (!agree) await r.evaluate(holdHistory)
    await requestRewind()
    const reloading = agree ? r : c
    if (agree) await r.addInitScript(holdHistory)
    await reloading.reload()
    await localized(reloading)
    await reloading.locator('.proposal').waitFor()
    const reviewed = await r.locator('.proposal .reviewPoint[data-status="undo"] .decisionTitle').innerText()
    assert(reviewed.includes('2₡') && reviewed.includes(strings.translate(counter(2, 'power'))), reviewed)
    const answer = button(r, strings.t(agree ? 'Accept rewind' : 'Decline'))
    if (agree) {
      await finishHistory(answer, 'rewind')
      await timingHelp(c, corp)
      await timingHelp(r, runner)
    } else await r.waitForFunction(() => !!window.releaseHistory)
    await reachable(answer)
    await choose(answer)
    await dismissed()
    if (!agree) await r.evaluate(() => window.releaseHistory())
    await state([!agree, !agree])
  }
  const fresh = await rejectOld(first)
  await price(2)
  await press(second)
  await price(1)
  await choose(confirm)
  await r.locator('.subRow.wasBroken').first().waitFor()
  await state([false, true])
  const remaining = await watch(runner)
  assert.notEqual(quote(remaining.view).key, fresh)
  // Pay the alternative cost for the other subroutine on this branch.
  await press(r.locator('button.subRow[data-sub="0"]'))
  const trash = r.locator('.breakConfirm[data-trash]')
  await reachable(trash)
  const trashPrice = (await trash.locator('.quoteSlot > span:first-child').innerText()).replace(/\s+/g, ' ')
  assert(trashPrice.includes('1₡'))
  assert((await trash.getAttribute('aria-label')).includes(strings.text('1₡')))
  await choose(trash)
  await r.locator(`.table[data-revision="${remaining.brief.revision + 1}"]`).waitFor()

  // This time the preceding decision is the individual paid break. Its
  // card names, number and two costs span multiple lines on small screens.
  await r.evaluate(holdHistory)
  await requestRewind()
  const decline = button(r, strings.t('Decline'))
  const kept = await finishHistory(decline, 'rewind-long')
  assert(kept.includes('1₡') && kept.includes(strings.translate(counter(1, 'power'))), kept)
  const undone = await r.locator('.proposal .reviewPoint[data-status="undo"] .decisionTitle').innerText()
  assert(undone.replace(/\s+/g, ' ').includes(trashPrice), undone)
  await choose(decline)
  await dismissed()
  for (const peer of [corp, runner]) {
    const { view } = await watch(peer)
    assert.equal(view.runner.credits, 0)
    assert.equal(view.rig.length, 0)
    assert(view.runner.discard.some(p => p.id === 'revolver'))
    assert(view.servers.find(s => s.id === 'hq').ice[0].subs.every(s => s.broken))
  }

  // The proposal itself must say how far back the vote goes, even if
  // the request for the expanded timeline fails.
  await r.evaluate(holdHistory)
  await requestRewind(2)
  await r.waitForFunction(() => !!window.releaseHistory)
  await r.evaluate(() => window.releaseHistory(true))
  await r.getByText(strings.t('Detailed history unavailable.'), { exact: true }).waitFor()
  assert.equal(await r.locator('.proposal .rewindSummary strong').innerText(), strings.translate(msg('Undo {0} decisions', 2)))
  const accept = button(r, strings.t('Accept rewind'))
  await reachable(accept)
  await choose(accept)
  await dismissed()
  await price(2)
  await state([false, false])
  const saved = restorePosition(await readArchiveBase(server.db, m.id, m.head), m)
  assert.equal(quote(saved.project('runner')).creditCost, 0)
  assert.equal(saved.runner.credits, 2)
})
