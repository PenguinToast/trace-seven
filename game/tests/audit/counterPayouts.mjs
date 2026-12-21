// Exercise the same repeatable paid ability from the board, selected-card
// panel and context menu. The other copy remains playable at exhaustion.
import assert from 'node:assert/strict'
import { privateBoard } from '../../server/model.ts'
import { counters, table } from '../matches/rigBoard.ts'
import { locales, setLocale, tablePage, walkTableGroups } from './browserTable.mjs'
import { checkLayout } from './responsive.mjs'

const match = table([counters('cache', 'virus', 3), counters('cache', 'virus', 3)])
const uid = match.project('runner').rig[1].uid, frames = []
for (let spent = 0; spent <= 3; spent++) {
  const view = structuredClone(privateBoard(match.project('runner'), 'runner'))
  assert.equal(view.runner.credits, 24 + spent)
  assert.equal(view.runner.clicks, 4)
  assert.equal(view.rig[0].counters.virus, 3)
  assert.equal(view.rig[1].counters.virus ?? 0, 3 - spent)
  const ability = view.actions.find(a => a.card === uid)
  assert.equal(!!ability, spent < 3)
  frames.push({ view, ability })
  if (ability) match.apply('runner', ability.key)
}

const drip = () => counters('gorman_drip_v1', 'virus', 3)
const pair = table([drip(), drip()])
const trash = [1, 0].map(i => {
  const view = structuredClone(privateBoard(pair.project('runner'), 'runner'))
  const ability = view.actions.find(a => a.card === view.rig[i].uid)
  pair.apply('runner', ability.key)
  return { view, ability }
})
assert.equal(pair.runner.credits, 30)
assert.equal(pair.runner.clicks, 2)
assert.equal(pair.rig.length, 0)

async function walk({ touch, hand }) {
  const { frames, uid, trash } = window.fixture
  document.documentElement.dataset.actionHand = hand
  let stage, time = performance.now()
  const check = (ok, message) => { if (!ok) throw Error(stage + ': ' + message) }
  function center(button) {
    check(button, 'control missing')
    button.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    const r = button.getBoundingClientRect()
    return { clientX: r.x + r.width / 2, clientY: r.y + r.height / 2 }
  }
  function quote(card, gain, ...costs) {
    const badge = card.querySelector('.activation')
    const bounds = badge?.getBoundingClientRect()
    const amount = badge?.querySelector('.chipEffect[data-gain]')
    check(amount?.textContent === '+' + gain && amount.scrollWidth <= amount.clientWidth + 1, 'wrong or clipped gain')
    for (const item of [amount, ...costs.map(cost => badge.querySelector('[data-cost=' + cost + ']'))]) {
      const glyph = item?.querySelector('svg')?.getBoundingClientRect()
      check(glyph?.width && glyph.height && glyph.left >= bounds.left - 1 && glyph.right <= bounds.right + 1 &&
        glyph.top >= bounds.top - 1 && glyph.bottom <= bounds.bottom + 1, 'hidden payout or price')
    }
  }
  function press(button, point, detail = 1, mode = 'tap') {
    const target = mode === 'redirect' ? button : document.elementFromPoint(point.clientX, point.clientY)
    check(button?.contains(target), 'old press point hits ' + target?.className)
    const init = { ...point, detail, bubbles: true, cancelable: true, pointerType: touch ? 'touch' : 'mouse' }
    const send = e => {
      Object.defineProperty(e, 'timeStamp', { value: time += 25 })
      target.dispatchEvent(e)
    }
    window.flush(() => {
      if (mode === 'context') send(new MouseEvent('contextmenu', { ...init, button: 2 }))
      else {
        send(new PointerEvent('pointerdown', init))
        send(new PointerEvent('pointerup', init))
        send(new MouseEvent('click', init))
      }
    })
  }
  // The probe's command returns moved.push(...). Keep the history
  // across renders so this is the server's next accepted revision.
  function show(view, id, revision, history) {
    window.show(view, id, revision, { view, step: revision, undo: !!revision, lastDecisionBy: 'runner',
      brief: { id, side: 'runner', level: 0, revision }, chat: [] })
    window.moved = history
  }
  const find = selector => document.querySelector(selector)
  const face = (id = uid) => find('.rig .face[data-uid="' + id + '"]')
  const menu = () => find('dialog.cardQuickMenu[open]')
  for (const route of ['board', 'panel', 'menu']) {
    const history = []
    let point, dialog
    for (const [revision, { view, ability }] of frames.entries()) {
      stage = route + ' after ' + revision + ' spends'
      show(view, route, revision, history)
      if (!revision) {
        document.body.getBoundingClientRect()
        if (document.fonts.status === 'loading') await document.fonts.ready
        if (route === 'panel') {
          const inspect = face().parentElement.querySelector('.peek')
          // On hover devices the inspection target appears on hover
          // or focus. Synthetic pointer events do not move the cursor.
          if (matchMedia('(hover: hover)').matches) inspect.focus({ preventScroll: true })
          press(inspect, center(inspect))
        } else if (route === 'menu') {
          press(face(), center(face()), 1, 'context')
          dialog = menu()
          check(dialog, 'context menu did not open')
        }
        check(!history.length, 'spent during inspection')
        time += 500
      }
      check((face().getAttribute('aria-pressed') === 'true') === (route === 'panel'), 'wrong card selection')
      if (route === 'panel') {
        const balance = find('.desk .tokenSummary [data-stat=virus]')
        check(balance?.textContent.includes(String(3 - revision)), 'missing live counter balance')
      }
      if (route === 'menu') check(menu() === dialog, 'context menu closed or switched cards')
      const button = route === 'board' ? face() : route === 'menu'
        ? dialog.querySelector('.quickMove') : find('.desk .abilityUse')
      check(button, 'missing payout')
      if (route !== 'board') {
        const label = window.lang.text(window.lang.translate(frames[0].ability.terms.effect))
        check(button.getAttribute('aria-label')?.includes(label), 'missing localized effect ' + label)
      }
      if (ability) {
        check(button.dataset.action === ability.key, 'wrong offer or copy')
        if (route === 'board') quote(button, 1, 'counter')
        point ??= center(button)
        if (revision === 1) {
          // The second press arrived before either the board or the
          // receipt. It must wait for both and then use the new key.
          const end = performance.now() + 1500
          while (history.length === 1 && performance.now() < end)
            await new Promise(resolve => setTimeout(resolve, 0))
        } else press(button, point, touch ? 1 : revision + 1)
        check(history.length === revision + 1 && history[revision].key === ability.key &&
          !Object.keys(history[revision].plan).length, 'press did not pay out exactly once')
        if (!revision) {
          press(button, point, touch ? 1 : 2)
          check(history.length === 1, 'repeat submitted a stale key before the receipt')
        } else await new Promise(resolve => setTimeout(resolve, 0))
      } else {
        check(!button.dataset.action, 'exhausted copy still offers a move')
        if (route !== 'board') {
          const tip = document.getElementById(button.getAttribute('aria-describedby'))
          const reason = window.lang.text(window.lang.translate(view.unavailable[uid][0].reason))
          check(button.matches('.unavailableAction[aria-disabled=true]:not(:disabled)') &&
            tip?.textContent === reason, 'missing exhaustion reason ' + reason)
        }
        press(button, point)
        check(history.length === revision, 'repeat spilled into another action')
      }
    }
  }
  // Identical payouts, different copies. Force the browser's touch
  // redirection even if the second card falls just outside the old point.
  stage = 'self-trash payout'
  const history = []
  let previous
  for (const [revision, { view, ability }] of trash.entries()) {
    show(view, 'trash', revision, history)
    const card = face(ability.card), point = center(card)
    check(card.dataset.action === ability.key, 'missing direct payout')
    quote(card, 3, 'clicks', 'trash')
    if (previous) {
      press(card, previous, 1, 'redirect')
      check(history.length === 1, 'repeat trashed the other copy')
      time += 500
    }
    press(card, point)
    check(history.length === revision + 1 && history[revision].key === ability.key, 'wrong self-trash command')
    previous = point
    await new Promise(resolve => setTimeout(resolve, 0))
  }
}

// Hover reveals the rear copy's full quote above the next button. Use a
// real mouse to verify both halves, then the same spot with no card lifted.
async function raisedCopy(p) {
  const { view, ability } = frames[0]
  const rear = p.locator('.rig [data-rig-stack="strip"] .face')
  const payout = view.actions.find(a => a.card === view.rig[0].uid)
  let x, y
  for (const part of ['.badgeCost', '.badgeResult', null]) {
    await p.mouse.move(1, 1)
    await p.evaluate(id => window.show(window.fixture.frames[0].view, id), 'lift' + part)
    if (part) {
      await rear.hover()
      const bounds = await rear.boundingBox(), badge = await rear.locator(part).boundingBox()
      x = badge.x + badge.width / 2
      y = badge.y + badge.height / 2
      if (part === '.badgeResult') assert.ok(x > bounds.x + bounds.width, 'missing overhang')
    }
    await p.mouse.click(x, y)
    assert.deepEqual(await p.evaluate(() => window.moved.map(a => a.key)), [part ? payout.key : ability.key])
  }
  await p.mouse.move(1, 1)
}

let count = 0
await walkTableGroups('Counter payouts', async profiles => {
  const first = profiles[0]
  const { p, touch, errors } = await tablePage(...first.layout.slice(0, 2), false, first)
  try {
    await p.evaluate(data => { window.fixture = data }, { frames, uid, trash })
    for (const [i, locale] of locales.entries()) {
      await setLocale(p, locale)
      for (const { layout, index, label, mixedPrimary } of profiles) {
        try {
          if (profiles.length > 1) {
            const [width, height] = layout
            await p.setViewportSize({ width, height })
            // A resize closes the context menu. Deliver it before the next walk.
            await p.evaluate(() => new Promise(resolve => requestAnimationFrame(resolve)))
            await checkLayout(p, layout)
          }
          await p.evaluate(walk, { touch: touch || mixedPrimary === 'touch', hand: (index + i) % 2 ? 'left' : 'right' })
          if (!i && !touch && mixedPrimary !== 'touch') await raisedCopy(p)
          assert.deepEqual(errors, [])
          count++
        } catch (error) {
          console.error(label, locale)
          throw error
        }
      }
    }
  } finally {
    await p.close()
  }
})
console.log(count, 'layout and language pairs passed for repeatable payouts and self-trash protection')
