// Consecutive, seat-projected decisions in the actual table. Interrupt each
// cue by restoring an earlier branch while it is still on screen.
import assert from 'node:assert/strict'
import { checkLayout, reachable } from './responsive.mjs'
import { boardMoves } from '../../boardMoves.ts'
import { privateBoard } from '../../server/model.ts'
import { openScenario, scenarios } from './boardMotionCases.mjs'
import { tablePage, walkTableGroups } from './browserTable.mjs'

async function exercise({ hand, still, label, touch }) {
  const root = document.documentElement
  root.dataset.actionHand = hand
  const find = selector => document.querySelector(selector)
  const all = selector => [...document.querySelectorAll(selector)]
  const tick = () => new Promise(resolve => requestAnimationFrame(resolve))
  const moving = '.counterTrail, .damageGuard, .runBranch, .scoreOutline, [data-archive-uid] .faceReverse'
  const effects = moving + ', .deckPeek, .archivesFlip'
  let context, clipped = 0
  const check = (ok, reason) => { if (!ok) throw Error(context + ' · ' + reason) }
  async function expect(selector, hidden) {
    const start = performance.now()
    while (!find(selector) && performance.now() - start < 1500) {
      if (hidden && performance.now() - start > 425 && hidden()) { clipped++; return }
      await tick()
    }
    check(find(selector), 'Missing ' + selector)
    return find(selector)
  }
  const inside = el => {
    const r = el.getBoundingClientRect()
    check(r.width && r.height && r.left >= -1 && r.right <= innerWidth + 1 && r.top >= -1 &&
      r.bottom <= innerHeight + 1, 'Clipped ' + el.className + ' ' + JSON.stringify(r))
    check(getComputedStyle(el).pointerEvents === (el.matches('.archivesOverflow') ? 'auto' : 'none'),
      'Unexpected input target ' + el.className)
  }
  function pausedStop(show, cascade) {
    // Watching the Runner pass Palisade shows the same fired instruction
    // in the opponent's move receipt and in the live decision panel.
    const requests = []
    show(2, 0, { busy: false, next: () => requests.push('next'), set: () => requests.push('auto') })
    const rows = all('.task [data-cascade="' + cascade.seq + '"] > [data-status=fired] > i')
    const receipt = rows.find(row => row.closest('.opponentPlay'))
    const live = rows.find(row => !row.closest('.opponentPlay'))
    check(rows.length === 2 && live && receipt, 'Missing live or recorded subroutine')
    const sweeps = row => row.getAnimations().filter(a => a.id === 'boardMotion').length
    check(!sweeps(receipt) && sweeps(live) === Number(!still), 'Wrong subroutine sweep')
    const next = find('[data-opponent-pace=next]:enabled')
    check(next, 'Missing Next move')
    const r = next.getBoundingClientRect()
    const at = [r.x + r.width / 2, r.y + r.height / 2]
    check(next.contains(document.elementFromPoint(...at)), 'Obscured Next move')
    const time = window.tapAt(touch, performance.now(), at)
    window.tapAt(touch, time, at)
    check(requests.join() === 'next' && !window.moved.length, 'Repeated input advanced more than one move')
  }
  for (const { id, frames } of window.cases) for (const side of ['corp', 'runner']) {
    context = [label, hand, still ? 'still' : 'motion', id, side].join(' ')
    const v = frames[1][side], prefix = hand + id + side + still
    const show = (step, branch = 0, pace) => {
      const view = frames[step][side], brief = { id: prefix, side, branch, level: 0, revision: step }
      const paused = pace && { opponentSteps: 'paused', opponentMoveFrom: step - 1, lastDecisionBy: 'runner' }
      window.show(view, prefix, step, { view, step, brief, chat: [], ...paused }, pace)
    }
    show(0)
    if (id === 'transfer' || id === 'charge') find('.rig').scrollIntoView({ block: 'center' })
    await tick()
    show(1)
    if (id === 'stack' || id === 'peek') {
      if (side === 'runner') {
        inside(await expect('.deckPeek'))
        const expected = v.events.findLast(e => e.kind === 'look').ids.map(id => String(window.lang.title({ id })))
        const names = all('.peekTitle').map(el => el.textContent)
        check(names.length && names.every((name, i) => name === expected[i]), 'Wrong deck order')
        if (names.length < expected.length)
          check(find('.peekHeading').textContent.endsWith('+' + (expected.length - names.length)), 'Missing overflow count')
        if (still) check(!find('.peekEntry').getAnimations().length, 'Moving private cards')
      } else if (id === 'peek') {
        const fan = await expect('.deckPeek')
        inside(fan)
        check(find('.peekHeading').textContent.endsWith('3') && all('.peekSleeve').length === 3,
          'Missing public peek count')
        check(!fan.querySelector('.peekTitle, .peekNumber, .peekEntry, [data-uid], .cardart'), 'Opponent saw private cards')
        for (const sleeve of all('.peekSleeve')) {
          inside(sleeve)
          if (still) check(!sleeve.getAnimations().length, 'Moving card backs')
        }
      } else {
        await tick(); await tick(); await tick()
        check(!find('.deckPeek'), 'Opponent saw a private decision')
      }
    } else if (id.startsWith('archives')) {
      const turned = frames[0].corp.corp.discard.filter(c => c.facedown)
      const total = turned.length
      if (v.archivesQuote && side === 'runner') {
        check((await expect('.archivesFlipCount')).textContent.includes('+' + total), 'Wrong picker count')
        check(all('.quickPortrait .archivesFlipBadge').length === total, 'Missing Archives copy badges')
        if (!still) {
          await expect('[data-archive-uid] .faceReverse')
          const old = frames[0][side].corp.discard
          for (const row of all('[data-archive-uid]')) {
            const card = old.find(f => f.uid === row.dataset.archiveUid)
            check(!!row.querySelector('.faceReverse') === (!card?.id || !!card.facedown), 'Wrong picker copy')
          }
        }
        check(!find('.archivesFlip'), 'Duplicate Archives reveal')
      } else {
        inside(await expect('.archivesFlip .discardHeading'))
        const length = all('.archivesFlip .discardTitle').length
        const distinct = new Set(turned.map(c => c.id)).size
        check(length >= Math.min(distinct, 3) && length <= Math.min(total, 5) && all('.archivesFlip .discardPage').length === 1 &&
          find('.archivesFlip .discardHeading').textContent.includes('+' + total), 'Wrong reveal count')
        check(!!find('.archivesFlip .discardSheet') === !still, 'Wrong Archives movement')
        if (id === 'archives-large') {
          const counts = new Map()
          for (const copy of turned) {
            const title = String(window.lang.title(copy))
            counts.set(title, (counts.get(title) ?? 0) + 1)
          }
          for (const el of all('.archivesFlip .discardTitle')) {
            const title = el.firstChild.textContent, n = counts.get(title)
            check(n && el.textContent === title + (n > 1 ? ' ×' + n : ''), 'Wrong revealed group ' + el.textContent)
            counts.delete(title)
          }
        }
        if (id === 'archives-steal') {
          show(2)
          check(!find('.archivesFlip'), 'Reveal covered steal')
        }
      }
    } else if (still) {
      await tick(); await tick()
    } else if (id.startsWith('score')) {
      const offered = v.actions.find(a => a.kind === 'score')
      const outline = find('.scoreOutline')
      check(all('.scoreOutline').length === Number(side === 'corp') &&
        outline?.parentElement.dataset.uid === offered?.card, 'Wrong scoring copy or seat')
      if (outline) {
        for (const a of outline.getAnimations({ subtree: true })) {
          const { delay, duration } = a.effect.getComputedTiming()
          a.currentTime = delay + duration * .32
        }
        const face = outline.parentElement.getBoundingClientRect()
        const rim = outline.querySelector('[data-light=rim]').getBoundingClientRect()
        check(rim.width > 0 && Math.abs(face.left + face.right - rim.left - rim.right) < 4 &&
          Math.abs(face.top + face.bottom - rim.top - rim.bottom) < 4, 'Scoring outline slipped off the card')
      }
    } else if (id === 'block' || id === 'partial') {
      const guard = await expect('.damageGuard')
      inside(guard)
      check(id === 'block'
        ? guard.dataset.prevented === '3' && !!find('.guardShield') && !find('.shockline')
        : guard.dataset.remaining === '1' && all('.guardPip').length === 3 && all('.guardSafe').length === 2, 'Wrong prevention')
    } else if (id === 'transfer' || id === 'charge') {
      const from = v.rig[0].uid, to = v.rig.at(-1).uid
      const covered = uid => {
        const card = find('.rig .face[data-uid="' + uid + '"]')
        const badge = card.querySelector('.token[data-stat="' + (id === 'charge' ? 'power' : 'virus') + '"]')
        return ![card, badge].filter(Boolean).some(el => {
          const r = el.getBoundingClientRect()
          return card.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2))
        })
      }
      const route = await expect('.counterTrail', () => covered(from) || covered(to))
      if (route) check(route.dataset.from === from && route.dataset.to === to, 'Wrong counter source or recipient')
    } else if (id.startsWith('forced')) {
      await expect('.runBranch[data-direction=out] .branchRing')
      check(find('.runMarker').closest('[data-site]').dataset.site === 'hq', 'Marker followed forced ice')
      if (id === 'forced-stop' && side === 'corp') pausedStop(show, frames[2].corp.cascades.at(-1))
      else show(2)
      if (id === 'forced') await expect('.runBranch[data-direction=back] .branchRing')
      else check(!find('.runBranch, .runMarker'), 'Stopped run resumed')
    }
    if (still) check(!find(moving), 'Reduced motion ignored')
    check(root.scrollWidth <= innerWidth + 1, 'Page overflow')
    show(0, 1)
    check(!find(effects), 'Stale effect after rewind')
    if (id.startsWith('archives')) check(!find('[data-archives-review], [data-picker-review]'),
      'Newly public cards exposed before the breach')
  }
  return clipped
}

let clipped = 0
const failures = []
const cases = scenarios.filter(c => new RegExp(process.env.CASE ?? '').test(c.id))
assert(cases.length, 'No matching cases')
const picks = cases.find(c => c.id === 'archives-picks')?.frames[1].runner
const agenda = picks?.actions.find(a => a.id === 'offworld_office')
function singlePick(view, action, verb = 'access') {
  const pick = { key: action.key }
  if (verb !== 'access') pick.source = action.archives.tools.find(t => t.action === verb).uid
  return { quote: view.archivesQuote, picks: [pick] }
}
function applyPick(g, archives) {
  for (const move of boardMoves(g, archives.picks[0].key, { archives })) g.apply(g.actingSeat, move.key, move.plan)
  return privateBoard(g.project('runner'), 'runner')
}
const remaining = picks && applyPick(openScenario('archives-picks', 1), singlePick(picks, agenda))

async function dragSecond(p, finger, cancel = false) {
  const [a, b] = await p.evaluate(async cancel => {
    const list = document.querySelector('.quickCards')
    // A cancelled drag slides back into place. Wait for those rows
    // before measuring the next pointer gesture.
    await Promise.allSettled(Array.from(list.children).flatMap(row => row.getAnimations().map(a => a.finished)))
    list.scrollTop = 0
    const [first, second] = list.querySelectorAll('[data-archive-order]')
    const bounds = list.getBoundingClientRect()
    // On short landscape screens the center of row two may be in the
    // automatic scroll zone. Drop just inside the row, away from that edge.
    list.scrollTop = Math.max(0, second.getBoundingClientRect().top + 30 - bounds.bottom)
    const a = first.getBoundingClientRect(), b = second.getBoundingClientRect()
    const x = a.left + a.width / 2, y = (Math.max(a.top, bounds.top) + a.bottom) / 2
    const dest = b.top + 5
    if (!first.contains(document.elementFromPoint(x, y)) ||
        !second.closest('li').contains(document.elementFromPoint(x, dest)))
      throw Error('Cannot reach adjacent Archives rows')
    const end = document.querySelector('[data-rest-archives]').getBoundingClientRect()
    return [{ x, y }, cancel ? { x: end.left + end.width / 2, y: end.top + end.height / 2 } : { x, y: dest }]
  }, cancel)
  const preview = async () => {
    if (cancel) return
    await p.locator('.quickCards li[data-lifted]').waitFor()
    await p.locator('.quickCards li[data-drop=after]').waitFor()
  }
  if (finger) {
    const cdp = await p.context().newCDPSession(p)
    const touch = (type, point) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: point ? [point] : [] })
    try {
      await touch('touchStart', a)
      await touch('touchMove', b)
      await preview()
      await touch('touchEnd')
    } finally { await cdp.detach() }
  } else {
    await p.mouse.move(a.x, a.y)
    await p.mouse.down()
    await p.mouse.move(b.x, b.y, { steps: 4 })
    await preview()
    await p.mouse.up()
  }
}

function openArchives(p, name, side = 'runner') {
  return p.evaluate(({ name, side }) => {
    const { frames } = window.cases.find(c => c.id === name)
    const id = crypto.randomUUID()
    window.show(frames[0][side], id)
    window.show(frames[1][side], id, 1)
    return id
  }, { name, side })
}

async function take({ p, press, sent }, view, action, verb = 'access') {
  const button = p.locator('[data-archives-key="' + action.key + '"] [data-quick-verb="' + verb + '"]')
  if (verb !== 'access') await reachable(button)
  await press(button)
  const commands = await sent()
  assert.equal(commands.length, 1)
  assert.deepEqual(commands[0].plan.archives, singlePick(view, action, verb))
}

function watchSurvivor(p, card) {
  return p.evaluate(card => {
    const list = document.querySelector('.quickArchives .quickCards')
    const dialog = list.closest('dialog'), row = list.querySelector('[data-archive-uid="' + card + '"]')
    const stable = () => dialog.isConnected && dialog.open && dialog.contains(list) && list.contains(row)
    let interrupted = false
    const watch = new MutationObserver(events => {
      if (!stable() || events.some(e => e.target === dialog && e.attributeName === 'open')) interrupted = true
    })
    watch.observe(dialog, { subtree: true, childList: true, attributeFilter: ['open'] })
    window.sameQuickDialog = () => { watch.disconnect(); return !interrupted && stable() }
  }, card)
}

function showRemaining(p, id, v, key, still = false) {
  return p.evaluate(({ v, key, id, still }) => {
    const page = document.querySelector('.quickArchives')
    const rows = [...page.querySelectorAll('[data-archives-key], footer')]
    const top = rows.map(row => row.getBoundingClientRect().top)
    const card = rows.find(row => row.dataset.archivesKey === key).getBoundingClientRect()
    const box = page.querySelector('.quickCards').getBoundingClientRect()
    const visible = card.top >= box.top - 1 && card.bottom <= box.bottom + 1
    window.show(v, id, 2)
    const ghost = document.querySelector('.quickDeparture')
    const moves = rows.some(row => row.isConnected && row.getAnimations().some(a => a.id === 'boardMotion'))
    if (still) {
      if (moves || ghost) throw Error('Animated Archives choice under reduced motion')
    } else {
      const shift = rows.some((row, i) => row.isConnected && Math.abs(row.getBoundingClientRect().top - top[i]) > 1)
      if ((visible || shift) && !moves && !ghost) throw Error('Archives row disappeared without a transition')
      if (ghost && getComputedStyle(ghost).pointerEvents !== 'none') throw Error('Departing row blocks actions')
    }
  }, { v, key, id, still })
}

async function quickPicks(profile, page, hand) {
  const { p, press, sent, touch } = page
  const handles = p.locator('[data-archive-order]')
  const handle = a => p.locator('[data-archive-order="' + a.key + '"]')
  const order = () => handles.evaluateAll(els => els.map(el => el.dataset.archiveOrder))
  // The turning portrait must not hold up a single immediate action.
  await openArchives(p, 'archives-picks')
  await take(page, picks, agenda)
  const id = await openArchives(p, 'archives-picks')
  const help = p.locator('[data-settings-help=archives-order]')
  const tip = p.locator('[data-settings-help=archives-order] + [role=tooltip]')
  await press(help)
  await tip.waitFor()
  await reachable(tip)
  await press(help)
  await tip.waitFor({ state: 'hidden' })
  const [old, fresh] = picks.actions.filter(a => a.id === 'hedge_fund')
  const launch = picks.actions.find(a => a.id === 'seamless_launch')
  await handle(agenda).press('End')
  await handle(old).press('Home')
  const finger = profile.engine === 'chromium' && (touch || (profile.mixedPrimary && hand === 'left'))
  await dragSecond(p, finger, true)
  assert.deepEqual(await order(), [old.key, launch.key, agenda.key])
  assert.deepEqual(await sent(), [])
  await dragSecond(p, finger)
  const grouped = [launch.key, old.key, agenda.key]
  assert.deepEqual(await order(), grouped)
  assert.match(await handle(old).innerText(), /2–3/)
  assert.deepEqual(await sent(), [])
  if (profile.layout[0] === 382 && profile.layout[1] === 580) {
    for (const size of [{ width: 669, height: 867 }, { width: 382, height: 580 }]) {
      await p.setViewportSize(size)
      await p.evaluate(() => new Promise(resolve => requestAnimationFrame(resolve)))
      assert.deepEqual(await order(), grouped)
    }
  }
  for (const tab of ['manual', 'quick']) {
    await press(p.locator('[data-archives-' + tab + ']'))
    assert.match(await p.locator('.archivesFlipCount').innerText(), /\+3/)
    assert.equal(await p.locator('[data-archive-uid] .faceReverse').count(), 0)
  }
  assert.deepEqual(await order(), grouped)
  await press(p.locator('.quickCardName button[aria-expanded]'))
  assert(await p.evaluate(() => [...document.querySelectorAll('[data-archive-uid]')].every(row => {
    const cards = window.cases.find(c => c.id === 'archives-picks').frames[0].runner.corp.discard
    const old = cards.find(f => f.uid === row.dataset.archiveUid)
    const badge = row.querySelector('.archivesFlipBadge'), copy = row.querySelector('.abilityCopy')
    return !!badge === (!old?.id || !!old.facedown) &&
      (!badge || !copy || copy.getBoundingClientRect().bottom <= badge.getBoundingClientRect().top + 1)
  })))
  await handle(old).press('End')
  assert.deepEqual(await order(), [launch.key, fresh.key, agenda.key, old.key])
  await watchSurvivor(p, launch.card)
  await take(page, picks, agenda)
  // A new decision signs the remaining copies again. Their display
  // order and the batch must still follow the same physical cards.
  await showRemaining(p, id, remaining, agenda.key)
  assert(await p.evaluate(() => window.sameQuickDialog()), 'Archives reopened during consecutive choices')
  const keys = [launch, fresh, old].map(a => remaining.actions.find(next => next.card === a.card).key)
  assert.deepEqual(await order(), keys)
  await p.locator('[data-rest-archives]').press('Enter')
  const commands = await sent()
  assert.equal(commands.length, 1)
  assert.deepEqual(commands[0].plan.archives, { quote: remaining.archivesQuote, picks: keys.map(key => ({ key })) })
}

const tools = cases.find(c => c.id === 'archives-tools')?.frames[1].runner
async function quickTools(page) {
  for (const [id, verb] of [['hedge_fund', 'host'], ['cyberdex_virus_suite', 'remove']]) {
    await openArchives(page.p, 'archives-tools')
    await take(page, tools, tools.actions.find(a => a.id === id), verb)
  }
}

// Confirm each ending with a fresh match. A replacement skips access,
// while the hosting permission costs a credit and happens during access.
const last = cases.find(c => c.id === 'archives-last')?.frames[1].runner
function lastCard(verb) {
  const g = openScenario('archives-last', 1)
  const first = last.actions.find(a => a.id === 'offworld_office')
  const offer = applyPick(g, singlePick(last, first))
  const card = offer.actions.find(a => a.id === 'hedge_fund')
  assert(offer.archivesQuote && card?.archives, 'Last card lost its Quick offer')
  const done = applyPick(g, singlePick(offer, card, verb))
  assert(!done.archivesQuote && !done.run)
  assert.equal(done.corp.discard.some(f => f.id === card.id), verb === 'access')
  assert.equal(done.rig.some(f => f.hosted?.some(h => h.id === card.id)), verb === 'host')
  return { first, offer, card, done }
}
const endings = last && Object.fromEntries(['host', 'remove', 'access'].map(verb => [verb, lastCard(verb)]))

async function review({ p, press }, selector, copies, inspect = false) {
  const button = p.locator(selector)
  // The fan's invisible pointer target extends past its heading. Check
  // the visible label here; the full heading is measured in exercise.
  await reachable(selector === '.archivesOverflow' ? button.locator('span') : button)
  await press(button)
  const rows = p.locator('.archivesReview [data-archives-copy]')
  await rows.first().waitFor()
  assert.deepEqual(await rows.evaluateAll(els => els.map(el => el.dataset.archivesCopy).sort()),
    copies.map(c => c.uid).sort())
  if (inspect) {
    const before = await p.locator('dialog[open]').count()
    await reachable(rows.last())
    await press(rows.last())
    assert.equal(await p.locator('dialog[open]').count(), before + 1)
    await p.keyboard.press('Escape')
    await p.waitForFunction(count => document.querySelectorAll('dialog[open]').length === count, before)
  }
  await p.keyboard.press('Escape')
  await rows.first().waitFor({ state: 'detached' })
  assert.deepEqual(await p.evaluate(() => window.moved), [], 'Reviewing a card submitted an action')
}

const large = cases.find(c => c.id === 'archives-large')
async function reviewLarge(page, side) {
  await openArchives(page.p, large.id, side)
  const copies = large.frames[0].corp.corp.discard.filter(f => f.facedown)
  // Allow a real tap even on a busy emulated phone.
  await page.p.locator('.archivesFlip').evaluate(fan => {
    for (const a of fan.getAnimations({ subtree: true })) a.playbackRate = .4
  })
  await review(page, '.archivesOverflow', copies, true)
  await review(page, '[data-archives-review]', copies)
}

async function quickLast(page, verb, still = false) {
  const { p } = page
  const { first, offer, card, done } = endings[verb]
  const id = await openArchives(p, 'archives-last')
  if (still) {
    await page.press(p.locator('[data-archives-manual]'))
    await review(page, '[data-picker-review]', last.corp.discard)
    await page.press(p.locator('[data-archives-quick]'))
  }
  await watchSurvivor(p, card.card)
  await take(page, last, first)
  await showRemaining(p, id, offer, first.key, still)
  assert.equal(await p.locator('.quickCards > li').count(), 1)
  assert.equal(await p.locator('[data-rest-archives]').count(), 0)
  const award = p.locator('.quickArchives .archivesAward')
  assert.equal(await award.getAttribute('data-agenda'), first.card)
  assert.match(await award.innerText(), /\+2/)
  await p.evaluate(() => new Promise(requestAnimationFrame))
  assert.equal(await p.locator('.agendaArc').count(), 0)
  assert.deepEqual(await p.locator('[data-quick-verb]:enabled').evaluateAll(els =>
    els.map(button => button.dataset.quickVerb).sort()), ['access', 'host', 'remove'])
  await review(page, '[data-picker-review]', last.corp.discard)
  await take(page, offer, card, verb)
  // No exit until the new board confirms the command. The effect itself
  // must release the table and must never expose stale controls.
  await p.evaluate(({ done, id, still }) => {
    if (!window.sameQuickDialog() || document.querySelector('.archivesExit'))
      throw Error('Archives closed before the final answer')
    window.show(done, id, 3)
    const exit = document.querySelector('.archivesExit')
    if (document.querySelector('dialog[open]') || !!exit === still)
      throw Error('Wrong Archives exit')
    if (exit) {
      exit.querySelector('button')?.focus({ preventScroll: true })
      if (!exit.inert || exit.contains(document.activeElement) || getComputedStyle(exit).pointerEvents !== 'none' ||
          exit.querySelector('[data-shortcut-command], [data-quick-verb], [data-archive-order]'))
        throw Error('Interactive Archives exit')
    }
  }, { done, id, still })
  await p.locator('.archivesExit').waitFor({ state: 'detached' })
  await review(page, '[data-archives-review]', last.corp.discard)
}

async function walk(profile, page) {
  const { p, errors } = page
  const touch = page.touch || profile.mixedPrimary === 'touch'
  let covered = 0
  for (const hand of ['right', 'left']) {
    covered += await p.evaluate(exercise, { hand, still: false, label: profile.label, touch })
    if (picks) await quickPicks(profile, page, hand)
    if (tools) await quickTools(page)
    if (last) await quickLast(page, hand === 'left' ? 'remove' : 'host')
    if (large) await reviewLarge(page, hand === 'left' ? 'corp' : 'runner')
  }
  await p.emulateMedia({ reducedMotion: 'reduce' })
  await p.waitForFunction(() => document.documentElement.classList.contains('still'))
  await p.evaluate(exercise, { hand: 'right', still: true, label: profile.label, touch })
  if (picks) {
    const id = await openArchives(p, 'archives-picks')
    await take(page, picks, agenda)
    await showRemaining(p, id, remaining, agenda.key, true)
  }
  if (last) await quickLast(page, 'access', true)
  if (large) await reviewLarge(page, 'runner')
  assert.deepEqual(errors, [])
  return covered
}
await walkTableGroups('Board motion', async profiles => {
  const jobs = profiles.values()
  async function worker() {
    const first = profiles[0]
    const page = await tablePage(...first.layout.slice(0, 2), true, { ...first, locale: 'de' })
    const { p } = page
    p.setDefaultTimeout(5000)
    try {
      await p.evaluate(cases => { window.cases = cases }, cases)
      for (const profile of jobs) {
        if (profiles.length > 1) {
          const [width, height] = profile.layout
          await p.setViewportSize({ width, height })
          await p.emulateMedia({ reducedMotion: 'no-preference' })
          await p.evaluate(() => new Promise(resolve => requestAnimationFrame(resolve)))
          await checkLayout(p, profile.layout)
        }
        try {
          const covered = await walk(profile, page)
          clipped += covered
          if (covered) console.log(profile.label, 'covered counter routes', covered)
        } catch (error) {
          failures.push(profile.label)
          console.error(profile.label, error)
        }
      }
    } finally {
      await p.close()
    }
  }
  await Promise.all(Array.from({ length: Math.min(profiles.length, Number(process.env.WALK_WORKERS ?? 3)) }, worker))
})
console.log('Counter trails omitted for clipped or covered endpoints', clipped)
assert.deepEqual(failures, [])
