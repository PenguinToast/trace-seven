// From game/: node --experimental-strip-types tests/audit/archivesQuick.mjs
import assert from 'node:assert/strict'
import { owns, raid } from './nativeTable.mjs'
import { locales, setLocale, tablePage, walkTableProfiles } from './browserTable.mjs'
import { reachable } from './responsive.mjs'

const row = (action, verb) => `[data-archives-key="${action.key}"] [data-quick-verb="${verb}"]`

const handle = action => `[data-archive-order="${action.key}"]`
const rows = p => p.locator('[data-archives-key]').evaluateAll(els => els.map(el => el.dataset.archivesKey))

async function batchLabel(p, count, pause = false) {
  const label = await p.evaluate(({ count, pause }) => {
    const { t } = window.lang
    return (count ? t('Access {0}', { 0: count }) : t('Access all')) + (pause ? ' · ' + t('Pause') : '')
  }, { count, pause })
  assert.equal(await p.locator('[data-rest-archives]').textContent(), label)
}

function scenario(page, rig, pile, credits = 5) {
  const { p, sent, touch } = page
  const g = raid('archives', { rig, runner: { credits }, corp: { discard: pile } })
  g.until(v => v.actions.some(a => a.pickPurpose === 'access'))
  const tools = g.rig, cards = g.corp.discard.slice()
  const access = target => {
    const action = g.project('runner').actions.find(a => a.pickPurpose === 'access' && a.card === target.uid)
    assert(action, 'Missing access for ' + target.id)
    return action
  }
  const pick = (target, source) => ({ key: access(target).key, ...(source && { source: source.uid }) })
  const hosted = tool => g.rig.find(f => f.uid === tool.uid).hosted ?? []
  let count = 0
  const accessed = () => count
  const match = crypto.randomUUID()
  let revision = 0
  async function show(side = 'runner') {
    const view = g.project(side)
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
    g.apply(g.actingSeat, key, plan)
    count += g.project('runner').events.filter(e => e.kind === 'run' && e.access).length
    return plan?.archives
  }
  return { g, tools, cards, pick, access, accessed, hostedOn: hosted, show, submit }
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
  const { g, tools, cards, accessed, hostedOn, show, submit, pick, access } = scenario(page, rig,
    ['pad_campaign', 'hedge_fund', 'hedge_fund', 'ice_wall', 'offworld_office', 'cyberdex_virus_suite'])
  const [remove, , , spare, cup] = tools
  // The most recent discard is shown first. Select the second physical copy.
  const [asset, second, first, ice, agenda, cyberdex] = cards
  await show('corp')
  const before = await show()
  const expand = '.quickCardName button[aria-expanded=false]'
  const close = '.quickArchives ~ dialog .exit'
  await p.evaluate(draft, [
    '.quickSources .bare', close, '.quickCardName .bare[aria-haspopup]', close,
    expand, '.quickCardName button[aria-expanded=true]',
  ])
  // Move the collapsed title as a unit and restore that order when the
  // player comes back to Quick picks. Neither step submits a command.
  await p.locator(handle(access(first))).press('Home')
  await p.evaluate(draft, ['[data-archives-manual]', '[data-archives-quick]', expand])
  if (resize) {
    const cover = p.viewportSize()
    for (const size of [{ width: 669, height: 867 }, cover]) {
      await p.setViewportSize(size)
      await p.evaluate(draft, [])
    }
  }
  assert.deepEqual((await rows(p)).slice(0, 2), [access(first).key, access(second).key])
  assert.equal(await p.locator('.quickCards .bare > .quickPortrait .abilityCopy').count(), 2)
  assert.equal(await p.locator('.quickSources .abilityCopy').count(), 2)

  // Ambiguous Host opens a source chooser. Choosing a source submits
  // that one physical card immediately, regardless of its list position.
  const host = pick(second, cup)
  await p.evaluate(draft, [row(access(second), 'host')])
  const hosted = await submit(`[data-tool="${cup.uid}"]`)
  assert.equal(hosted.quote, before.archivesQuote)
  assert.deepEqual(hosted.picks, [host])
  await show()
  const removePick = pick(cyberdex, remove)
  assert.deepEqual((await submit(row(access(cyberdex), 'remove'))).picks, [removePick])
  const after = await show()
  await p.locator(handle(access(asset))).press('Home')
  const ordered = [asset, first, agenda, ice].map(c => pick(c))
  assert.deepEqual(await rows(p), ordered.map(a => a.key))
  await batchLabel(p)
  const plan = await submit('[data-rest-archives]')
  assert.equal(plan.quote, after.archivesQuote)
  assert.deepEqual(plan.picks, ordered)
  assert.deepEqual(hostedOn(cup).map(f => f.uid), [second.uid])
  assert.deepEqual(hostedOn(spare), [])
  assert(owns(g.corp.other, cyberdex))
  assert(owns(g.runner.scored, agenda))
  assert.equal(g.runner.credits, 4)
  assert.equal(accessed(), 5)
  assert(owns(g.corp.discard, first))
  assert(!g.run)
}

async function decline(page) {
  const { g, tools, show, submit, accessed, hostedOn } = scenario(page,
    ['cupellation', 'cupellation', 'archives_interface'], Array(12).fill('hedge_fund'))
  await show()
  const plan = await submit('[data-rest-archives]', true)
  assert.equal(plan.picks.length, 12)
  assert(plan.picks.every(a => !a.source))
  assert.equal(accessed(), 12)
  assert.equal(g.runner.credits, 5)
  assert(tools.every(t => !hostedOn(t).length))
  assert(!g.run)
}

async function pause(page, purge, pay) {
  const { p } = page
  const { g, access, pick, cards: [first, next, , ice], show, submit, accessed } = scenario(page,
    purge ? ['heliamphora', 'archives_interface'] : ['film_critic', 'cupellation'],
    [purge ? 'cyberdex_virus_suite' : 'napd_contract', 'hedge_fund', 'pad_campaign', 'ice_wall'])
  await show()
  const option = row(access(first), 'access')
  assert(await p.locator(option + ' small').isVisible())
  if (purge) {
    const single = pick(first)
    assert.deepEqual((await submit(option)).picks, [single])
  } else {
    // Move the unsafe agenda to second with two real taps. Access 2
    // includes the first pause, leaving everything after it undecided.
    await page.press(p.locator(handle(access(first))))
    await page.press(p.locator(handle(access(ice))))
    const picks = [pick(ice), pick(first)]
    assert.deepEqual((await rows(p)).slice(0, 2), picks.map(a => a.key))
    await batchLabel(p, 2, true)
    assert.deepEqual((await submit('[data-rest-archives]')).picks, picks)
  }
  assert.equal(g.runner.credits, 5)
  assert.equal(accessed(), purge ? 1 : 2)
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
    // A facedown card has no signed shortcut. Move it first and stop
    // at the ordinary decision instead of sending a fabricated plan.
    await p.locator(handle(hidden[0])).press('Home')
    await batchLabel(p, 1, true)
    assert.equal(await submit('[data-rest-archives]'), undefined)
    assert.equal((await page.sent())[0].key, hidden[0].key)
  } else {
    assert.equal(pending.actions.find(a => a.access === 'steal').creditCost, 4)
    await submit(pay ? '[data-access=steal]' : '[data-access=leave]')
    assert.equal(g.runner.credits, pay ? 1 : 5)
    assert.equal(g.runner.points, pay ? 2 : 0)
    await show()
  }
  assert.equal(accessed(), purge ? 1 : 2)
  assert(owns(g.corp.discard, next))
}

async function fundsChange(page) {
  const { g, show, submit, access, cards: [ice, asset], tools: [cup], accessed, hostedOn } = scenario(page,
    ['cupellation', 'cupellation', 'archives_interface'], ['ice_wall', 'pad_campaign', 'hedge_fund'],
    1)
  const { p } = page
  const before = await show()
  await p.evaluate(draft, [row(access(ice), 'host')])
  await submit(`[data-tool="${cup.uid}"]`)
  // Paying 1 leaves the other Cupellation ineligible.
  assert.equal(g.runner.credits, 0)
  assert.deepEqual(hostedOn(cup).map(f => f.uid), [ice.uid])
  assert(owns(g.corp.discard, asset))
  assert.equal(accessed(), 1)
  const after = await show()
  assert.notEqual(after.archivesQuote, before.archivesQuote)
  assert.equal(await p.locator('[data-quick-verb=host]').count(), 0)
  await submit(row(access(asset), 'remove'))
  assert(owns(g.corp.other, asset))
  assert.equal(accessed(), 2)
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
