// From game/: node --experimental-strip-types tests/audit/archivesQuick.mjs
import assert from 'node:assert/strict'
import { boardMoves } from '../../boardMoves.ts'
import { privateBoard } from '../../server/model.ts'
import { breach } from '../engine/archivesFixture.ts'
import { locales, setLocale, tablePage, walkTableProfiles } from './browserTable.mjs'
import { reachable } from './responsive.mjs'

const row = (action, verb) => `[data-archives-key="${action.key}"] [data-quick-verb="${verb}"]`

function scenario(page, rig, pile, setup) {
  const { p, sent, touch } = page
  const state = breach(rig, pile, setup)
  const { g } = state
  const match = crypto.randomUUID()
  let revision = 0
  async function show(side = 'runner') {
    const view = privateBoard(g.project(side), side)
    await p.evaluate(args => window.show(...args), [view, match + side, revision++])
    if (side === 'corp') {
      assert(!view.archivesQuote)
      assert.equal(await p.locator('.quickArchives').count(), 0)
    }
    return view
  }
  async function submit(selector, keyboard = false) {
    assert.deepEqual(await sent(), [])
    const button = p.locator(selector)
    if (page.checkPanes) await reachable(button)
    const point = await p.evaluate(draft, selector)
    if (touch) await p.touchscreen.tap(...point)
    else if (keyboard) await button.press('Enter')
    else await p.mouse.click(...point)
    const actions = await sent()
    assert.equal(actions.length, 1)
    const { key, plan } = actions[0]
    const seat = g.actingSeat
    for (const move of boardMoves(g, key, plan)) {
      assert.equal(g.actingSeat, seat)
      g.apply(seat, move.key, move.plan)
    }
    return plan?.archives
  }
  return { ...state, show, submit }
}

// Hit-test intermediate draft edits and return the position of the commit
// button for an actual mouse, touch or keyboard submission.
function draft(selectors) {
  function checkLayout() {
    const root = document.querySelector('.quickTools') ?? document.querySelector('.quickArchives')
    if (!root) return
    for (const el of [root.closest('dialog'), root, ...root.querySelectorAll('button,h2,small,.quickCards,footer')]) {
      if (el.clientWidth && el.scrollWidth > el.clientWidth + 2 ||
          el.clientHeight && !el.matches('.quickCards') && el.scrollHeight > el.clientHeight + 3)
        throw Error('Overflow in ' + el.className + ' ' + el.textContent.slice(0, 80))
    }
  }
  checkLayout()
  const commit = typeof selectors === 'string'
  for (const selector of commit ? [selectors] : selectors) {
    const button = document.querySelector(selector)
    if (!button || button.disabled) throw Error('Unavailable ' + selector)
    button.scrollIntoView({ block: 'center', inline: 'nearest', behavior: 'instant' })
    const r = button.getBoundingClientRect()
    const point = [r.left + r.width / 2, r.top + r.height / 2]
    if (!button.contains(document.elementFromPoint(...point)))
      throw Error('Obscured ' + selector)
    if (commit) return point
    window.flush(() => button.click())
    if (document.querySelector('.quickTools')) checkLayout()
  }
  checkLayout()
}

async function combine(page, resize) {
  const { p } = page
  const rig = ['archives_interface', 'heliamphora', 'film_critic', 'cupellation', 'cupellation']
  const { g, tools, cards, run, show, submit, pick, access } = scenario(page, rig,
    ['pad_campaign', 'hedge_fund', 'hedge_fund', 'ice_wall', 'offworld_office', 'cyberdex_virus_suite'])
  const [remove, , , spare, cup] = tools
  // The most recent discard is shown first. Select the second physical copy.
  const [, second, first, , agenda, cyberdex] = cards
  await show('corp')
  const before = await show()
  const expand = '.quickCardName button[aria-expanded=false]'
  const close = '.quickArchives ~ dialog .exit'
  const ordinary = row(access(first), 'access')
  await p.evaluate(draft, [
    '[data-archives-manual]', '[data-archives-quick]',
    '.quickSources .bare', close, '.quickCardName .bare[aria-haspopup]', close,
    expand, '.quickCardName button[aria-expanded=true]', ordinary, '[data-clear-archives]',
    expand, row(access(second), 'host'), `[data-tool="${cup.uid}"]`,
    row(access(cyberdex), 'remove'), ordinary, ordinary, ordinary,
  ])
  if (resize) {
    const cover = p.viewportSize()
    for (const size of [{ width: 669, height: 867 }, cover]) {
      await p.setViewportSize(size)
      await p.evaluate(draft, [])
    }
  }
  assert.equal(await p.locator('.quickCards button[aria-pressed=true]').count(), 3)
  assert.equal(await p.locator('.quickCards .bare > .quickPortrait .abilityCopy').count(), 2)
  assert.equal(await p.locator('.quickSources .abilityCopy').count(), 2)
  const ordered = [pick(second, cup), pick(cyberdex, remove), pick(first)]
  const plan = await submit('[data-rest-archives]')
  assert.equal(plan.quote, before.archivesQuote)
  assert.deepEqual(plan.picks.slice(0, 3), ordered)
  assert.equal(plan.picks.length, 6)
  assert.deepEqual(g.hosted(cup), [second])
  assert.deepEqual(g.hosted(spare), [])
  assert.equal(cyberdex.marks.removed, 1)
  assert.deepEqual(g.runner.scored, [agenda])
  assert.equal(g.runner.credits, 4)
  assert.equal(run.accessed, 5)
  assert.equal(first.zone, 'discard')
  assert(!g.run)
}

async function decline(page) {
  const { g, tools, show, submit, run } = scenario(page,
    ['cupellation', 'cupellation', 'archives_interface'], Array(12).fill('hedge_fund'))
  await show()
  const plan = await submit('[data-rest-archives]', true)
  assert.equal(plan.picks.length, 12)
  assert(plan.picks.every(a => !a.source))
  assert.equal(run.accessed, 12)
  assert.equal(g.runner.credits, 5)
  assert(tools.every(t => !g.hosted(t).length && !t.marks.breach))
  assert(!g.run)
}

async function pause(page, purge, pay) {
  const { p } = page
  const { g, access, cards: [first, next], show, submit, run } = scenario(page,
    purge ? ['heliamphora', 'archives_interface'] : ['film_critic', 'cupellation'],
    [purge ? 'cyberdex_virus_suite' : 'napd_contract', 'hedge_fund', 'ice_wall'])
  await show()
  const option = row(access(first), 'access')
  assert(await p.locator(option + ' small').isVisible())
  await p.evaluate(draft, [option])
  assert.equal(await p.locator('[data-rest-archives]').count(), 0)
  assert(await p.locator(row(access(next), 'access')).isDisabled())
  await submit('[data-resolve-archives]')
  assert.equal(g.runner.credits, 5)
  assert.equal(run.accessed, 1)
  const actor = purge ? 'corp' : 'runner'
  assert.equal(g.actingSeat, actor)
  const pending = await show(actor)
  assert.equal(pending.focus.uid, first.uid)
  if (purge) {
    const yes = pending.actions.find(a => a.answer === true)
    await submit(`[data-action="${yes.key}"]`)
    const after = await show()
    const hidden = after.actions.filter(a => a.pickPurpose === 'access' && !a.id)
    assert.equal(hidden.length, 2)
    assert(hidden.every(a => !a.archives))
    for (const a of hidden) assert.equal(await p.locator(row(a, 'access')).count(), 0)
  } else {
    assert.equal(pending.actions.find(a => a.access === 'steal').creditCost, 4)
    await submit(pay ? '[data-access=steal]' : '[data-access=leave]')
    assert.equal(g.runner.credits, pay ? 1 : 5)
    assert.equal(g.runner.points, pay ? 2 : 0)
    await show()
    assert.equal(await p.locator('[data-picked]').count(), 0)
  }
  assert.equal(run.accessed, 1)
  assert.equal(next.zone, 'discard')
}

async function fundsChange(page) {
  const { g, show, submit, access, cards: [ice, asset], tools: [cup], run } = scenario(page,
    ['cupellation', 'cupellation', 'archives_interface'], ['ice_wall', 'pad_campaign', 'hedge_fund'],
    g => { g.runner.credits = 1 })
  const { p } = page
  const before = await show()
  await p.evaluate(draft, [row(access(ice), 'host'), `[data-tool="${cup.uid}"]`])
  assert(await p.locator(row(access(asset), 'host')).isDisabled())
  await p.evaluate(draft, [row(access(asset), 'remove')])
  await submit('[data-rest-archives]')
  // Paying 1 leaves the other Cupellation ineligible. The newly offered
  // choices require a fresh decision even though removal would be free.
  assert.equal(g.runner.credits, 0)
  assert.deepEqual(g.hosted(cup), [ice])
  assert.equal(asset.zone, 'discard')
  assert.equal(run.accessed, 1)
  const after = await show()
  assert.notEqual(after.archivesQuote, before.archivesQuote)
  assert.equal(await p.locator('[data-picked], [data-quick-verb=host]').count(), 0)
  await p.evaluate(draft, [row(access(asset), 'remove')])
  await submit('[data-rest-archives]')
  assert.equal(asset.marks.removed, 1)
  assert.equal(run.accessed, 2)
  assert(!g.run)
}

await walkTableProfiles('Archives Quick picks', async profile => {
  if (process.env.LOCALE) assert(locales.includes(process.env.LOCALE), 'Unknown LOCALE')
  const [w, h] = profile.layout
  const page = await tablePage(w, h, false, profile)
  try {
    for (const [i, locale] of locales.entries()) {
      if (process.env.LOCALE && locale !== process.env.LOCALE) continue
      await setLocale(page.p, locale)
      const left = (profile.index + i) % 2 === 0
      await page.p.evaluate(hand => document.documentElement.dataset.actionHand = hand, left ? 'left' : 'right')
      page.checkPanes = true
      await combine(page, w === 382 && h === 580)
      page.checkPanes = !!profile.layout[2]
      await decline(page)
      await pause(page, false, left)
      await pause(page, true)
      await fundsChange(page)
    }
    assert.deepEqual(page.errors, [])
  } finally {
    await page.p.context().close()
  }
})
