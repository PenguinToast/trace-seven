import assert from 'node:assert/strict'
import { responsive, reachable } from './responsive.mjs'
import { button, card, choiceMatch } from './choiceMatch.mjs'

// On phones the hand fans out and Inspect covers a corner of the card.
async function position(card) {
  await card.scrollIntoViewIfNeeded()
  return card.evaluate(el => {
    const r = el.getBoundingClientRect()
    for (const y of [.55, .4, .75, .25])
      for (const x of [.5, .28, .18, .72]) {
        const px = x * r.width, py = y * r.height
        if (document.elementFromPoint(r.left + px, r.top + py)?.closest('button') === el)
          return { x: px - el.clientLeft, y: py - el.clientTop }
      }
    throw new Error('Card covered: ' + el.getAttribute('aria-label'))
  })
}

// A short mat may not show both programs. In that case the meter
// explains optional trashing on demand without interrupting play.
async function learnInstallShortcut(page, press, touch) {
  await page.addLocatorHandler(page.locator('[data-tip=program-install]'), async tip => {
    assert.match(await tip.innerText(), /replace a program/i)
    assert.equal(await page.locator('.tipSpotlight rect').count(), 2)
    await press(tip.locator('[data-dismiss-tip]'))
  }, { times: 1 })
  if (touch !== undefined) await readMemory(page, touch, /Tap the meter/)
  const meter = page.locator('.seatStat[data-stat=memory]')
  // On a short mat, inspecting a card can scroll the pair into view for
  // the first time. Learn the shortcut before testing a gesture.
  await press(meter)
  await press(page.locator('[data-arm-review]'))
  await page.locator('.seatStat[data-stat=memory][data-armed]').waitFor()
  await press(meter)
  await press(page.locator('[data-arm-review]'))
  await page.locator('.seatStat[data-stat=memory]:not([data-armed])').waitFor()
}

async function readMemory(page, touch, expected) {
  const meter = page.locator('.seatStat[data-stat=memory]')
  await meter.click({ trial: true })
  if (touch) await meter.dispatchEvent('pointerdown', { pointerType: 'touch', isPrimary: true })
  else await meter.hover()
  const help = page.locator('.seatStat[data-stat=memory] + .statTip:popover-open')
  await reachable(help)
  assert.match(await help.innerText(), expected)
  if (touch) await meter.dispatchEvent('pointerup', { pointerType: 'touch', isPrimary: true })
  await page.keyboard.press('Escape')
}

responsive('Program installs and card actions', async ({ server, open, press, choose, touch, viewport, feature, t }) => {
  const { id, corp, runner, view, move } = await choiceMatch(server, t, 'trash-programs', {
    corp: { credits: 10, hand: ['palisade'] },
    runner: { credits: 20, hand: ['unity', 'rezeki', 'buzzsaw', 'echelon', 'fermenter'] },
    servers: [{ id: 'remote1', root: ['urtica_cipher'] }],
    rig: ['mayfly', 'cleaver', 'madani'],
  })
  const path = '/match/' + id
  await move(corp, 'continue')
  const c = await open(path, corp)
  const quick = page => page.locator('dialog.cardQuickMenu[open]')
  async function menu(target) {
    await target.click({ button: 'right', position: await position(target) })
    const list = quick(target.page())
    await reachable(list.locator('.quickInspect'))
    return list
  }
  const chip = card(c, 'Urtica Cipher')
  let list = await menu(chip)
  await reachable(list.locator('[data-kind=rez]'))
  assert.match(await list.innerText(), /Rezzing reveals/)
  const beforeAdvance = await c.locator('.table').getAttribute('data-revision')
  await choose(list.locator('[data-kind=advance]'))
  await c.waitForFunction(n => Number(document.querySelector('.table')?.dataset.revision) > Number(n), beforeAdvance)
  list = await menu(card(c, 'Palisade'))
  await press(list.getByText('Install…'))
  await press(c.locator('[data-site=hq].reachable .sitename'))
  await c.locator('[data-site=hq] .face').first().waitFor()
  await move(corp, 'rez')
  await move(corp, 'credit')
  await move(corp, 'end-turn')
  const r = await open(path, runner)
  const meter = r.locator('.seatStat[data-stat=memory]')
  const rigHas = async name => {
    await r.locator('.table .face:not(.hand *)[aria-label*="' + name + '"]').first().waitFor()
  }
  const tip = r.locator('.tableTip')
  await learnInstallShortcut(r, press, touch)
  await r.reload()
  const unity = card(r, 'Unity')
  await unity.waitFor()
  const review = r.locator('.task [data-review-program]')
  await unity.dblclick({ button: 'right', position: await position(unity) })
  await reachable(review)
  await press(button(r.locator('.task'), 'Back'))
  await unity.press('Shift+F10')
  await quick(r).waitFor()
  await r.keyboard.press('End')
  assert(await quick(r).locator('[data-review-program]').evaluate(b => b === document.activeElement))
  await r.keyboard.press('Escape')
  assert.equal(await tip.count(), 0)
  if (touch) {
    await press(r.getByRole('button', { name: 'Inspect Unity', exact: true }).first())
    await press(review)
  } else {
    await unity.click({ modifiers: ['Shift'] })
    await reachable(review)
    await press(button(r.locator('.task'), 'Back'))
    list = await menu(unity)
    await choose(list.locator('[data-review-program]'))
  }
  const sheet = r.locator('.pickSheet')
  const pick = name => sheet.locator('.pickCard').filter({ hasText: name }).first()
  const submit = sheet.locator('[data-commit-picks]')
  await reachable(submit)
  await press(pick('Mayfly'))
  await press(pick('Mayfly'))
  assert.match(await submit.innerText(), /Keep all/i)
  await press(submit)
  await rigHas('Unity')
  const rezeki = card(r, 'Rezeki')
  await rezeki[touch ? 'tap' : 'click']({ position: await position(rezeki) })
  await submit.waitFor()
  assert(await submit.isDisabled())
  await press(pick('Cleaver'))
  assert(await submit.isEnabled())
  await press(pick('Mayfly'))
  if (!feature && touch) {
    await r.setViewportSize({ width: viewport.height, height: viewport.width })
    await reachable(submit)
    await r.setViewportSize(viewport)
  }
  assert.match(await sheet.locator('.programBill').innerText(), /2\/4/)
  await press(sheet.getByText('View board'))
  await press(r.locator('.task [data-commit-picks]'))
  await rigHas('Rezeki')
  assert.deepEqual((await view(runner)).runner.discard.map(f => f.id).sort(), ['cleaver','mayfly'])

  // Two hosted programs open a picker. The next turn, one goes straight to installation.
  async function runnerMove(id) {
    const a = (await view(runner)).actions.find(a => a.id === id || a.mode === id)
    assert(a, id)
    await move(runner, a.key)
  }
  for (const id of ['madani', 'buzzsaw', 'echelon', 'decline']) await runnerMove(id)
  await move(runner, (await view(runner)).actions.findLast(a => a.id === 'madani').key)
  await press(button(sheet, 'Inspect Buzzsaw'))
  const install = r.locator('dialog[open] [data-review-program]')
  await reachable(install)
  assert.match(await install.innerText(), /Install & trash programs…/i)
  await press(install)
  await press(pick('Rezeki'))
  await choose(submit)
  await rigHas('Buzzsaw')
  const fermenter = card(r, 'Fermenter')
  if (!touch) await fermenter.dragTo(card(r, 'Madani'))
  else await press(fermenter)
  await rigHas('Fermenter')
  assert.equal((await view(runner)).runner.memory, 3)
  await move(runner, 'end-turn')
  await move(corp, (await view(corp)).actions.find(a => a.id === 'hedge_fund').key)
  await move(corp, 'credit')
  await move(corp, 'credit')
  await move(corp, 'end-turn')
  await r.locator('.basicActions [data-action]').first().waitFor()
  const footprint = () => meter.evaluate(el => [el, el.closest('.seatStats'), document.querySelector('.arena')]
    .map(node => [node.offsetWidth, node.offsetHeight]))
  const original = await footprint()
  for (const armed of [true, false, true]) {
    await press(meter)
    const toggle = r.locator('dialog[open] [data-arm-review]')
    await reachable(toggle)
    await press(toggle)
    await r.locator('.seatStat[data-stat=memory]' + (armed ? '[data-armed]' : ':not([data-armed])')).waitFor()
    assert.deepEqual(await footprint(), original)
  }
  list = await menu(card(r, 'Madani'))
  await press(list.locator('.quickMove').filter({ hasText: 'Echelon' }))
  await press(pick('Fermenter'))
  await press(submit)
  await rigHas('Echelon')
  assert.equal(await meter.getAttribute('data-armed'), null)
  assert.equal((await view(runner)).runner.memory, 3)
  assert.equal(await tip.count(), 0)
})

responsive('Drag to replace a program', async ({ server, open, press, choose, touch, mixedPrimary, t }) => {
  const { id, corp, runner, move, view } = await choiceMatch(server, t, 'drag-program', {
    corp: { hand: ['hedge_fund'] }, servers: [],
    runner: { credits: 8, hand: ['unity', 'rezeki'] }, rig: ['cleaver', 'mayfly'],
  })
  await move(corp, (await view(corp)).actions.find(a => a.id === 'hedge_fund').key)
  for (const key of ['credit', 'credit', 'end-turn']) await move(corp, key)
  const r = await open('/match/' + id, runner)
  await learnInstallShortcut(r, press)
  const label = r.locator('.programDropLabel')
  const cdp = (touch || mixedPrimary) && r.context().browser().browserType().name() === 'chromium'
    ? await r.context().newCDPSession(r) : undefined
  const finger = (type, x, y) => cdp.send('Input.dispatchTouchEvent', {
    type, touchPoints: x === undefined ? [] : [{ x, y }],
  })
  const aim = (x, y) => cdp ? finger('touchMove', x, y) : r.mouse.move(x, y)
  const release = () => cdp ? finger('touchEnd') : r.mouse.up()
  async function lift(name) {
    const source = card(r, name)
    const offset = await position(source)
    const box = await source.boundingBox()
    const x = box.x + offset.x, y = box.y + offset.y
    if (cdp) await finger('touchStart', x, y)
    else {
      await r.mouse.move(x, y)
      await r.mouse.down()
    }
    await aim(x, y - 25)
    await r.locator('.dragFace').waitFor()
  }
  async function over(name, edge = false) {
    const target = card(r, name)
    await target.scrollIntoViewIfNeeded()
    const b = await target.boundingBox()
    await aim(b.x + (edge ? 1 : b.width / 2), b.y + b.height / 2)
    await reachable(label.filter({ hasText: edge ? 'Install' : 'Replace ' + name }))
  }

  await lift('Unity')
  await over('Mayfly')
  await r.keyboard.press('Escape')
  await release()
  assert.equal(await label.count(), 0)
  const before = await view(runner)
  assert.equal(before.runner.clicks, 4)
  await lift('Unity')
  await over('Cleaver')
  await over('Mayfly')
  await release()
  const pick = name => r.locator('.pickCard').filter({ hasText: name })
  const submit = r.locator('.pickSheet [data-commit-picks]')
  await reachable(submit)
  assert.match(await pick('Mayfly').innerText(), /Trash/i)
  assert.match(await pick('Cleaver').innerText(), /Keep/i)
  assert.deepEqual((await view(runner)).runner.discard, [])
  await r.reload()
  await reachable(submit)
  assert.match(await submit.innerText(), /Trash 1/i)
  await press(pick('Mayfly'))
  assert.match(await submit.innerText(), /Keep all/i)
  await press(pick('Mayfly'))
  await choose(submit)
  await r.locator('.rig .face[aria-label*="Unity"]').waitFor()
  assert.deepEqual((await view(runner)).runner.discard.map(f => f.id), ['mayfly'])

  // Moving off the replacement target before release restores an ordinary install.
  await lift('Rezeki')
  await over('Cleaver')
  await over('Cleaver', true)
  await release()
  await r.locator('.rig .face[aria-label*="Rezeki"]').waitFor()
  assert.deepEqual((await view(runner)).runner.discard.map(f => f.id), ['mayfly'])
})

responsive('Program timing and install picker spotlight', async ({ server, open, press, touch, t }) => {
  const { id, corp, runner, move, view } = await choiceMatch(server, t, 'trash-programs', {
    corp: { hand: ['hedge_fund'] }, servers: [],
    runner: { credits: 20, hand: ['unity', 'buzzsaw', 'echelon'] },
    rig: ['mayfly', 'madani'],
  })
  await move(corp, (await view(corp)).actions.find(a => a.id === 'hedge_fund').key)
  for (const key of ['credit', 'credit', 'end-turn']) await move(corp, key)
  for (const id of ['madani', 'buzzsaw', 'echelon', 'decline'])
    await move(runner, (await view(runner)).actions.find(a => a.id === id || a.mode === id).key)
  await move(runner, (await view(runner)).actions.findLast(a => a.id === 'madani').key)
  const r = await open('/match/' + id, runner)
  const tip = r.locator('[data-tip=program-install]')
  await reachable(tip.locator('[data-dismiss-tip]'))
  assert.match(await tip.innerText(), /ⓘ.*Install & trash programs/is)
  const sheet = r.locator('.pickSheet')
  const review = sheet.getByRole('checkbox', { name: 'Choose programs to trash', includeHidden: true })
  assert.equal(await review.isChecked(), false)
  const inspect = sheet.locator('[data-review-pick] + .pickInfo').first()
  assert.match(await inspect.getAttribute('aria-label'), /^Inspect (Buzzsaw|Echelon)$/)
  const box = await inspect.boundingBox()
  const spot = await r.locator('.tipSpotlight rect').boundingBox()
  assert(spot.x <= box.x && spot.x + spot.width >= box.x + box.width && spot.width < box.width + 12)
  assert(spot.y <= box.y && spot.y + spot.height >= box.y + box.height && spot.height < box.height + 12)
  const revision = await r.locator('.table').getAttribute('data-revision')
  await r.keyboard.press('1')
  await press(tip.getByText('Field guide · Tips'))
  await r.locator('.guidePages details[open] h3').filter({ hasText: 'Trashing programs' }).waitFor()
  await r.locator('.guideHeading input').fill('overinstall')
  await reachable(r.locator('.guidePages details[open] h3').filter({ hasText: 'Trashing programs' }))
  await press(button(r.locator('dialog[open]:has(.guidePages)'), 'Close'))
  await tip.waitFor({ state: 'hidden' })
  await press(review)
  const buzzsaw = sheet.locator('.pickCard').filter({ hasText: 'Buzzsaw' })
  assert.match(await buzzsaw.innerText(), /Review/i)
  await press(review)
  assert.match(await buzzsaw.innerText(), /Install/i)
  await press(inspect)
  const details = r.getByRole('dialog', { name: /^(Buzzsaw|Echelon)$/ })
  await reachable(details.locator('.installPickActions .primary'))
  await reachable(details.locator('[data-review-program]'))
  await press(button(details, 'Close'))
  await details.waitFor({ state: 'hidden' })
  assert.equal(await r.locator('.table').getAttribute('data-revision'), revision)
  await press(sheet.locator('.pickCard').filter({ hasText: 'Buzzsaw' }))
  await r.locator('.rig .face[aria-label*="Buzzsaw"]').waitFor()

  const meter = r.locator('.seatStat[data-stat=memory]')
  const timing = r.locator('.timingGroup select[aria-label="Choose programs to trash"]')
  const openTiming = async () => {
    await press(meter)
    await reachable(r.locator('[data-program-timing]'))
    await press(r.locator('[data-program-timing]'))
    await reachable(timing)
  }
  await openTiming()
  assert.equal(await timing.inputValue(), 'smart')
  await timing.selectOption('always')
  await r.waitForFunction(() => document.querySelector('select[aria-label="Choose programs to trash"]')?.value === 'always')
  await r.reload()
  await readMemory(r, touch, /Timing already reviews/)
  await press(meter)
  assert.equal(await r.locator('[data-arm-review]').count(), 0)
  await press(button(r.locator('dialog[open]'), 'Close'))
  const unity = card(r, 'Unity')
  await unity[touch ? 'tap' : 'click']({ position: await position(unity) })
  const keep = r.locator('.pickSheet [data-commit-picks]')
  await reachable(keep)
  assert.match(await keep.innerText(), /Keep all/i)
  await press(keep)
  await r.locator('.rig .face[aria-label*="Unity"]').waitFor()
  await openTiming()
  assert.equal(await timing.inputValue(), 'always')
  await timing.selectOption('smart')
  await r.waitForFunction(() => document.querySelector('select[aria-label="Choose programs to trash"]')?.value === 'smart')
  await press(button(r.locator('dialog[open]'), 'Close'))
  await press(meter)
  await reachable(r.locator('[data-arm-review]'))
})
