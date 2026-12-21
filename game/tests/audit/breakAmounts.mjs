// Pay and decline from the real controls, including a changed menu at the
// same revision. Keep the table mounted while the player edits an amount.
import assert from 'node:assert/strict'
import { privateBoard } from '../../server/model.ts'
import { reopen } from '../engine/restore.ts'
import { table, card, hq, proceed, run } from '../matches/rigBoard.ts'
import { locales, setLocale, tablePage, walkTableProfiles } from './browserTable.mjs'
import { reachable } from './responsive.mjs'

const board = (g, side = g.actingSeat) => privateBoard(g.project(side), side)
const advance = (g, pick, plan) => g.apply(g.actingSeat, board(g).actions.find(pick).key, plan)

function paperclip(tax, credits = 60) {
  const g = table(['paperclip'], { credits, sites: [{ id: 'rd', ice: ['wall_of_static'],
    root: [{ id: 'midway_station_grid', rezzed: tax }] }] })
  advance(g, run('rd'))
  advance(g, card('paperclip'))
  return g
}

async function exercise({ p, press, sent, touch }, locale) {
  const show = (g, id, n = 0, seat = g.actingSeat) =>
    p.evaluate(s => window.show(s.view, s.id, s.n), { view: board(g, seat), id, n })
  async function commit(g, pick, plan) {
    const commands = await sent()
    assert.equal(commands.length, 1)
    const a = board(g).actions.find(pick)
    assert.equal(commands[0].key, a.key)
    assert.deepEqual(commands[0].plan ?? {}, plan ?? {})
    g.apply(g.actingSeat, commands[0].key, commands[0].plan)
  }
  const none = async () => assert.deepEqual(await sent(), [])
  const source = p.locator('.task .pickContext:visible')
  const sub = i => p.locator('.paidSubScroll [data-sub="' + i + '"]')
  const skip = p.locator('[data-skip-break] [data-kind=choice]')
  const pay = p.locator('.amountSubmit button')
  const value = p.locator('.amountEntry')
  const slider = p.getByRole('slider')

  const g = table(['e3_feedback_implants'], { ice: ['ansel_1_0'] })
  advance(g, hq)
  const plan = i => ({ breakPlan: { ice: g.run.ice.uid, subs: [i] } })
  advance(g, a => a.breakQuote, plan(2))
  await show(g, 'observer', 0, 'corp')
  assert.equal(await sub(1).count(), 0)
  assert.equal(await skip.count(), 0)
  await show(g, 'implants')
  await p.evaluate(() => document.fonts.ready)
  const title = await p.evaluate(face => window.lang.title(face), board(g).focus)
  assert.ok((await source.getAttribute('aria-label')).includes(title))
  await reachable(skip)
  await reachable(sub(1))
  const before = await sub(1).boundingBox(), sourceBox = await source.boundingBox()
  const x = before.x + before.width / 2, y = before.y + before.height / 2
  const repeat = () => touch ? p.touchscreen.tap(x, y) : p.mouse.click(x, y)
  assert.ok((await sub(1).getAttribute('aria-description')).includes('1'))
  await repeat()
  await commit(g, a => a.paidSub, plan(1))
  assert.equal(g.runner.credits, 23)
  await show(reopen(g), 'implants', 1)
  assert.deepEqual(await source.boundingBox(), sourceBox)
  assert.deepEqual(await sub(1).boundingBox(), before)
  await repeat()
  await none()
  await press(skip)
  await commit(g, a => a.answer === false)
  assert.deepEqual(g.run.subs.map(s => s.broken), [false, true, true])
  assert.equal(g.runner.credits, 23)

  const base = paperclip(false), taxed = paperclip(true)
  await show(base, 'paperclip')
  await reachable(slider)
  await slider.press('End')
  assert.equal(await value.inputValue(), '60')
  await value.fill('5')
  await setLocale(p, locale)
  await show(reopen(base), 'paperclip')
  assert.equal(await value.inputValue(), '5', 'A language change must not reset the edit')
  await none()
  // Same amounts but a surcharge. Then the same surcharge with one
  // fewer legal amount. Each change invalidates the previous draft.
  await show(paperclip(true, 61), 'paperclip')
  assert.equal(await value.getAttribute('aria-valuemax'), '60')
  assert.equal(await value.inputValue(), '2')
  await slider.press('End')
  await show(taxed, 'paperclip')
  assert.equal(await value.inputValue(), '2')
  assert.equal(await value.getAttribute('aria-valuemax'), '59')
  await value.fill('60')
  assert.equal(await value.getAttribute('aria-invalid'), 'true')
  assert.ok(await pay.isDisabled())
  await value.press('Enter')
  await none()
  await value.fill('４')
  await value.press('ArrowUp')
  assert.equal(await value.inputValue(), '5')
  await value.press('Enter')
  await none()
  await reachable(pay)
  assert.match(await pay.innerText(), /5.*6/s)
  await press(pay)
  await commit(taxed, a => a.mode === 5)
  assert.equal(taxed.runner.credits, 54)
  await show(taxed, 'paperclip', 1)
  await press(p.locator('.task button.subRow[data-sub="0"]'))
  await commit(taxed, a => a.subIndex === 0)
  assert.equal(taxed.run.subs[0].broken, true)
  assert.equal(taxed.runner.credits, 54)

  const rng = table(['rng_key'])
  advance(rng, run('rd'))
  advance(rng, proceed)
  await show(rng, 'guess')
  assert.ok(await pay.isDisabled(), 'A secret guess needs a deliberate selection')
  await slider.press('Home')
  assert.equal(await value.inputValue(), '0')
  await none()
  await press(p.locator('.amountChoices > button'))
  await commit(rng, a => a.label === 'Decline')
  assert.ok(!board(rng, 'corp').events.some(e => e.kind === 'reveal'))

  const shutdown = table(['corroder', 'paperclip'], { active: 'corp', flags: { lastRuns: 1 },
    corp: { hand: ['power_shutdown'], deck: Array(45).fill('hedge_fund') } })
  advance(shutdown, card('power_shutdown'))
  await show(shutdown, 'shutdown')
  assert.equal(await value.inputValue(), '2')
  await reachable(slider)
  await press(slider)
  assert.ok(Number(await value.inputValue()) > 2)
  await slider.press('Home')
  await slider.press('ArrowRight')
  await value.press('ArrowUp')
  assert.equal(await value.inputValue(), '2')
  await none()
  await reachable(pay)
  await press(pay)
  await commit(shutdown, a => a.mode === 2)
  assert.equal(shutdown.corp.deck.length, 43)
  assert.equal(shutdown.actingSeat, 'runner')
  assert.deepEqual(board(shutdown).actions.map(a => a.id), ['corroder'])
}

await walkTableProfiles('Paid breaks and amounts', async profile => {
  const [w, h] = profile.layout
  const locale = locales[profile.index % locales.length]
  const session = await tablePage(w, h, false, { ...profile, locale })
  try {
    await exercise(session, locales[(profile.index + 3) % locales.length])
    assert.deepEqual(session.errors, [])
  } catch (error) {
    if (process.env.SCREENSHOTS) await session.p.screenshot({ path: process.env.SCREENSHOTS + '/' + profile.label + '.png' })
    throw error
  } finally {
    await session.p.close()
  }
})
