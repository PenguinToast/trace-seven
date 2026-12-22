// Choosing how to watch an opponent must never choose an opening hand.
import assert from 'node:assert/strict'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { gameTips } from '../../gameTips.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleDecks, puzzleSeed } from '../../puzzles/setup.ts'
import { puzzleListing } from '../../puzzles/listing.ts'
import { privateBoard } from '../../server/model.ts'
import { walkTableSeats } from './browserTable.mjs'

const game = new Match('opponent-tip', decks['starter-corp'], decks['starter-runner'])
const seats = {}
for (const side of ['corp', 'runner']) {
  const view = structuredClone(privateBoard(game.project(side), side))
  assert.equal(view.phase, 'mulligan')
  const decklist = decks['starter-' + side].cards
  const puzzle = findPuzzle(side === 'corp' ? 'pocket-change' : 'seed-money')
  const { corp, runner } = puzzleDecks(puzzle)
  const solve = new Match(puzzleSeed(puzzle), corp, runner, undefined, puzzle)
  const opening = privateBoard(solve.project(side), side)
  assert(opening.actions.some(a => a.kind === 'credit'))
  seats[side] = { view, opening, position: puzzleListing(puzzle), decklist, copy: gameTips['opponent-moves'] }
  game.apply(side, view.actions.find(a => a.kind === 'keep').key)
}

async function walk({ touch, side, hand }) {
  document.documentElement.dataset.actionHand = hand
  const seat = window.seats[side]
  const { decklist, copy, position } = seat
  const { t, locale } = window.lang
  const find = selector => document.querySelector(selector)
  const all = selector => [...document.querySelectorAll(selector)]
  const cards = () => all('.hand .face[data-uid]').map(el => el.dataset.uid).join()
  const command = action => find('.desk button[data-action="' + action.key + '"]')
  const check = (ok, why) => { if (!ok) throw Error(side + ' ' + why) }
  async function until(ok, why) {
    const end = performance.now() + 5000
    while (!ok()) {
      check(performance.now() < end, why)
      await new Promise(resolve => setTimeout(resolve, 1))
    }
  }
  function point(button, fraction = .5) {
    const r = button.getBoundingClientRect()
    const at = [r.left + r.width * fraction, r.top + r.height / 2]
    check(button.contains(document.elementFromPoint(...at)), 'obscured ' + button.textContent)
    return at
  }
  const bounds = window.viewport?.segments ?? [{ left: 0, top: 0, right: innerWidth, bottom: innerHeight }]
  const style = getComputedStyle(document.documentElement)
  const safe = edge => parseFloat(style.getPropertyValue('--safe-' + edge)) || 0
  check(locale === 'en' || (t(copy.title) !== copy.title && t(copy.message) !== copy.message), 'missing translation')
  for (const mode of ['step', 'auto', 'puzzle']) {
    const step = mode !== 'auto'
    const puzzle = mode === 'puzzle' ? { position, revealed: 0, demonstrate() {} } : undefined
    const view = puzzle ? seat.opening : seat.view
    const id = side + mode
    const brief = { id, side, revision: 0, level: 0, puzzle: puzzle?.position.id }
    const snap = { brief, view, decklist: puzzle ? undefined : decklist, chat: [], step: 0, opponentSteps: 'auto', opponentPaceOpening: true }
    let release
    const claims = []
    const claimTip = tip => new Promise(resolve => {
      claims.push(tip)
      release = resolve
    })
    const requests = []
    const pace = { shouldOffer: true, busy: false, set: async enabled => { requests.push(enabled) } }
    window.show(view, id, 0, snap, pace, { claimTip, puzzle })
    await until(() => release, 'missing claim')
    if (!puzzle) for (const a of view.actions) check(command(a)?.matches(':disabled'), 'unprotected ' + a.kind)
    const before = cards()
    check(before, 'no opening cards')
    const menu = all('.matchOptions, .playMenu').find(el => el.offsetWidth)
    check(menu, 'missing Match or Menu')
    // An overflowed desk must not jump just to show the settings button.
    if (!step) menu.style.translate = '0 200vh'
    const scroll = find('.desk').scrollTop
    release(true)
    const tip = () => find('.tipLayer[open] [data-tip=opponent-moves]')
    await until(tip, 'missing opening tip')
    tip().getBoundingClientRect()
    await document.fonts.ready
    // On a cold load the font change also schedules a fresh measurement.
    // Wait for React to commit it instead of relying on a frame count.
    const spot = () => find('.tipSpotlight rect')?.getBoundingClientRect()
    if (step) await until(() => {
      const m = menu.getBoundingClientRect(), s = spot()
      if (!s) return m.top < 0 || m.bottom > innerHeight
      return Math.abs(m.left + m.right - s.left - s.right) <= 3 &&
        Math.abs(m.top + m.bottom - s.top - s.bottom) <= 3 && s.width >= m.width && s.height >= m.height
    }, 'missing or misplaced spotlight')
    else check(!spot(), 'highlighted offscreen control')
    check(find('.desk').scrollTop === scroll, 'desk scrolled')
    const name = menu.matches('.playMenu') ? 'Menu' : 'Match'
    check(find('#tipKind').textContent === t(name) + ' → ' + t('Opponent moves'), 'wrong settings path')
    check(find('#tipHeading').textContent === t(copy.title) && find('#tipMessage').textContent.trim() === t(copy.message), 'wrong tip text')
    const r = tip().getBoundingClientRect()
    check(bounds.some(b => r.left >= b.left && r.top >= b.top && r.right <= b.right && r.bottom <= b.bottom), 'tip outside display')
    check(r.left >= safe('left') && r.top >= safe('top') &&
      r.right <= innerWidth - safe('right') && r.bottom <= innerHeight - safe('bottom'), 'tip in unsafe area')
    const s = spot()
    if (s) check(r.right <= s.left || s.right <= r.left || r.bottom <= s.top || s.bottom <= r.top, 'covered spotlight')
    const accept = find('[data-accept-tip]')
    const dismiss = find('[data-dismiss-tip]')
    check(accept?.textContent === t('Step by step') && dismiss?.textContent === t('Keep Auto'), 'wrong pace choices')
    for (const el of [tip(), accept, dismiss]) {
      check(el.scrollHeight <= el.clientHeight + 1 && el.scrollWidth <= el.clientWidth + 1, 'clipped ' + el.textContent)
      if (el === tip()) continue
      check(el.clientHeight >= 24 && el.clientWidth >= 24, 'small target')
      for (const x of [.2, .5, .8]) point(el, x)
    }
    const button = step ? accept : dismiss
    const shifted = point(button, .8)
    let time = window.tapAt(touch, performance.now(), point(button))
    await until(() => !tip(), 'tip stayed open')
    menu.style.translate = ''
    check(requests.length === 1 && requests[0] === step && !window.moved.length, 'wrong pace request')
    window.show(view, id, 0, { ...snap, opponentSteps: step ? 'step' : 'auto' }, { ...pace, shouldOffer: false }, { claimTip, puzzle })
    check(claims.join() === 'opponent-moves', 'stacked tip ' + claims)
    check(!find('.tipLayer, .progressDock, [data-opponent-pace]') && before === cards(), 'changed opening hand')
    // Even if the desk puts either action under the old button, a burst
    // must not submit it. A deliberate tap must still use its exact key.
    const actions = puzzle ? view.actions.filter(a => a.kind === 'credit') : view.actions
    for (const a of actions) {
      check(command(a)?.matches(':enabled'), 'missing ' + a.kind)
      time = window.tapAt(touch, time, shifted, command(a))
      check(!window.moved.length, 'repeat submitted ' + a.kind)
    }
    const action = actions.find(a => a.kind === (puzzle ? 'credit' : step ? 'keep' : 'mulligan'))
    command(action).scrollIntoView({ block: 'nearest', behavior: 'instant' })
    window.tapAt(touch, time + 500, point(command(action)))
    check(window.moved.length === 1 && window.moved[0].key === action.key, 'deliberate ' + action.kind + ' failed')
  }
}

await walkTableSeats('Opponent tip', seats, walk)
