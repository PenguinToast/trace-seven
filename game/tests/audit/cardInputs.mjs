// One synthetic input per line with a decoded seat view, an offered key
// and an optional plan. Native tests assert the resulting game state.
import assert from 'node:assert/strict'
import { readFileSync, writeFileSync } from 'node:fs'
import { browser, tablePage, walkTableProfiles, locales } from './browserTable.mjs'
import { layoutCases } from './responsive.mjs'
import { amountInput } from './amountInput.mjs'
import { batchInput } from './batchInput.mjs'
import { breakInput } from './breakInput.mjs'
import { cardChoices } from '../../ui/table/board.ts'

// A hidden title search or a batch of distinct titles deliberately has
// one entry per title. Offer the recorded copy first among identical
// siblings, without changing the projected options or any decision key.
function searchOrder(view, action) {
  if (!action.pickByTitle) return
  const item = cardChoices(view, view.actions)?.items.find(i => i.copies.includes(action))
  if (!item || (item.zone && !view.pickGroup?.distinct) || item.a === action) return
  const offer = ({ card, key, ...terms }) => terms
  assert.deepEqual(offer(item.a), offer(action))
  const index = view.actions.indexOf(action)
  view.actions[view.actions.indexOf(item.a)] = action
  view.actions[index] = item.a
}

// A fan or a tooltip can cover the center of a card. Find a real hit
// inside the control, without bypassing pointer events or clipping.
function locate({ action, steps, pile }) {
  const { key, card } = action
  if (window.moved.length) return { moved: window.moved }
  function hit(node) {
    if (!node.getClientRects().length || node.disabled || node.closest('[inert]')) return
    node.scrollIntoView({ behavior: 'instant', block: 'nearest', inline: 'nearest' })
    const r = node.getBoundingClientRect()
    if (r.width < 2 || r.height < 2) return
    const hand = node.closest('.hand')
    const xs = hand ? [.5,.3,.7,.15,.85] : [.5,.15,.85]
    if (node.matches('.panelCommand') && window.lastTap) xs.sort((a,b) =>
      Math.abs(r.x + b*r.width - window.lastTap.x) - Math.abs(r.x + a*r.width - window.lastTap.x))
    const inside = (x,y) => node.contains(document.elementFromPoint(x, y))
    // Aim into the visible part of a tilted card. Edge taps which the
    // browser redirects to a neighbor are deliberately ignored.
    for (const margin of hand ? [12,6,0] : [0]) for (const dx of xs) for (const dy of [.5,.25,.75,.1,.9]) {
      const x = r.x + dx*r.width, y = r.y + dy*r.height
      if (inside(x,y) && (!margin || [-margin,margin].every(d =>
        inside(x+d,y) && inside(x,y+d) && inside(x+d,y-margin) && inside(x+d,y+margin)))) return { x, y }
    }
  }
  const attr = '[data-action="' + CSS.escape(key) + '"]'
  const selectors = ['.task ' + attr, attr, '[data-choice="' + CSS.escape(key) + '"]']
  if (action.emptyPurge) selectors.push('[data-empty-purge]', '.matchOptions')
  if (action.replaces?.length) selectors.push('dialog button.primary')
  if (card) selectors.push('.face[data-uid="' + CSS.escape(card) + '"]', '[data-hosting~="' + CSS.escape(card) + '"]')
  selectors.push('[data-archives-manual]', '.pickOpener', '.effectCount [aria-pressed=false]')
  if (pile) selectors.push('.pileReady[data-discard="' + pile + '"]')
  for (const selector of selectors) for (const node of document.querySelectorAll(selector)) {
    const step = selector + ' ' + node.className
    if (steps.includes(step)) continue
    const point = hit(node)
    if (point) return { point, step }
  }
  return { panel: document.querySelector('.task')?.innerText.slice(0,165),
    dialog: document.querySelector('dialog, [role=dialog]')?.innerText.slice(-100) }
}

async function route(table, item, action, steps) {
  const { p, press, touch, sent } = table
  const { view, key } = item
  for (const helper of [amountInput, batchInput, breakInput]) {
    if (await helper(table, item)) {
      steps.push(helper.name)
      return { moved: await sent() }
    }
  }
  if (action.cardPick && !action.card && action.id && view.actions.length > 10) {
    const search = p.locator('dialog input[type=search]')
    if (!await search.isVisible()) await press(p.locator('.pickOpener'))
    await search.fill(await p.evaluate(id => window.lang.title({ id }), action.id))
    await p.locator('[data-action="' + key + '"]:visible').first().waitFor()
  }
  if (action.kind === 'advance' && view.actions.some(a => a.kind === 'score' && a.card === action.card)) {
    // A direct press on a scorable agenda scores it.
    const face = p.locator('.face[data-uid="' + action.card + '"]')
    if (touch) await face.press('Shift+F10')
    else await face.click({ button: 'right' })
    await press(p.locator('.quickMove[data-kind="advance"]'))
    return { moved: await sent() }
  }
  if (view.splitEffects && view.splitGroupA === undefined) {
    for (let i = 0; i < view.splitEffects.length; i++) {
      const group = action.splitMask & 1 << i ? 'B' : 'A'
      const tile = p.locator('[data-group="' + group + '"] button[data-effect="' + i + '"]')
      if (await tile.isVisible()) await press(tile)
    }
  }
  if (view.stops && view.earlyChoice && ['continue','end-turn'].includes(action.kind)) {
    const [timing, pass] = await p.evaluate(() => ['Timing','Pass priority'].map(s => window.lang.t(s)))
    const open = p.getByRole('button', { name: timing, exact: true }).first()
    if (!await open.isVisible()) await press(p.locator('.matchOptions'))
    await press(open)
    await press(p.getByRole('button', { name: pass, exact: true }))
    steps.push('Timing')
    return { moved: await sent() }
  }
  const pile = action.card && ['corp','runner'].find(side => view[side].discard.some(f => f.uid === action.card))
  for (let i = 0; i < 6; i++) {
    const info = await p.evaluate(locate, { action, steps, pile })
    if (!info.point) return info
    steps.push(info.step)
    const { x, y } = info.point
    if (touch) await p.touchscreen.tap(x, y)
    else await p.mouse.click(x, y)
  }
  throw Error('Too many steps for ' + key)
}

const [,,file,output] = process.argv
const rows = readFileSync(file, 'utf8').trim().split('\n')
const only = process.env.ROWS && new Set(process.env.ROWS.split(',').map(Number))
const failures = []
let tested = 0
const distributed = !!process.env.DISTRIBUTE
const stride = distributed ? layoutCases('chromium').length + layoutCases('webkit').length : 1
async function check(profile) {
  const { index, layout, label } = profile
  if (only && ![...only].some(row => (row-1) % stride === index)) return
  const locale = locales[index % locales.length]
  const table = await tablePage(layout[0], layout[1], false, { ...profile, locale })
  const { p, errors } = table
  if (table.touch) await p.evaluate(() => document.addEventListener('click', e => {
    window.lastTap = { x: e.clientX, count: e.detail }
    if (e.detail > 1) window.multiTap = true
  }, true))
  try {
    for (let i = index; i < rows.length; i += stride) {
      const row = i+1
      if (only && !only.has(row)) continue
      const item = JSON.parse(rows[i])
      const { view, key, plan } = item
      const action = view.actions.find(a => a.key === key)
      assert(action)
      searchOrder(view, action)
      const steps = []
      let info
      try {
        for (let attempt = 0; attempt < 2; attempt++) {
          steps.length = 0
          await p.evaluate(async ({ view, id }) => {
            window.multiTap = false
            window.show(view, id, 0)
            // Native dialog and preselected draft layout can update as
            // the chooser opens. Measure only its displayed controls.
            if (document.querySelector('dialog[open]'))
              await new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))
          }, { view, id: 'case-' + row + '-' + attempt })
          // A new fixture can replace a command at the exact same
          // coordinates while Chromium is still counting double taps.
          const suppressed = () => !attempt && table.touch &&
            p.evaluate(() => window.multiTap && !window.moved.length)
          try {
            info = await route(table, item, action, steps)
            if (info.moved?.length || !await suppressed()) break
          } catch (error) {
            if (!await suppressed()) throw error
          }
          await p.waitForTimeout(510)
        }
        assert.equal(info.moved?.length, 1)
        assert.equal(info.moved[0].key, key)
        // These helpers also check the complete plan when the UI batches
        // several decisions into one confirmation.
        const batched = steps.includes('batchInput') || steps.includes('breakInput') ||
          (steps.includes('amountInput') && view.funding)
        if (plan || !batched) {
          const install = action.serverInstall
          assert.deepEqual(info.moved[0].plan ?? {}, plan ?? (install ? { trashInstalled: install.required ?? [] } : {}))
        }
      } catch (error) {
        failures.push({ row, label, locale, rule: item.answer ?? item.effects, kind: action.kind,
          choice: action.label, steps, info: info ?? {}, error: error.message.slice(0,320) })
      }
      if (++tested % 250 === 0) {
        console.log(tested, 'commands,', failures.length, 'missed')
        if (output) writeFileSync(output, JSON.stringify(failures))
      }
    }
    assert.deepEqual(errors, [])
  } finally {
    await p.close()
  }
}
try {
  if (distributed) await walkTableProfiles('Card inputs', check)
  else await check({ browser, index: 0, layout: [1280,720], label: 'chromium-1280-720' })
} finally {
  await browser.close()
  if (output) writeFileSync(output, JSON.stringify(failures))
}
console.log(tested, 'commands,', failures.length, 'missed')
if (!process.env.PROFILE) assert.equal(tested, only?.size ?? rows.length)
if (failures.length) console.error(failures.slice(0,4))
if (!tested || failures.length) process.exitCode = 1
