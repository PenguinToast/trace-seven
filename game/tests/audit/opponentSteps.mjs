// Exercise the player's inputs against real seat-specific snapshots. A
// request to see another opponent move must never submit a game action.
import assert from 'node:assert/strict'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleListing } from '../../puzzles/listing.ts'
import { hidden, position, puzzleTable, run } from './nativeTable.mjs'
import { walkTableSeats } from './browserTable.mjs'

const stops = { 'approach-ice': 'always' }
const game = puzzleTable(position({
  active: 'corp', clicks: 2,
  servers: [{ id: 'rd', ice: [hidden('palisade')] }],
  corp: { credits: 20, hand: ['hedge_fund'] },
  rig: ['cleaver'], runner: { hand: ['sure_gamble', 'cache'] },
}), { timing: { corp: { stops }, runner: { stops } } })
const project = side => structuredClone(game.project(side))
function move(kind, id) {
  const side = game.actingSeat
  const action = game.project(side).actions.find(a => a.kind === kind && (!id || a.id === id))
  assert(action, [side, kind, id].join(' '))
  game.apply(side, action.key)
}
const seats = {}
// Follow the player watching each paid event or operation and the next
// basic action. Then approach ice with a genuine paid option on either seat.
for (const side of ['runner', 'corp']) {
  if (side === 'corp') move('end-turn')
  const before = project(side)
  const card = side === 'runner' ? 'hedge_fund' : 'sure_gamble'
  move('play', card)
  const play = project(side)
  move('credit')
  const position = puzzleListing(findPuzzle(side === 'corp' ? 'pocket-change' : 'seed-money'))
  seats[side] = { before, card, play, credit: project(side), position }
}
move('play', 'cache')
game.pick(run('rd'))
game.until(v => v.run?.phase === 'approach-ice')
for (const side of ['corp', 'runner']) {
  const approach = project(side)
  if (side === 'corp') move('ability', 'cleaver')
  else move('rez', 'palisade')
  const paid = project(side)
  assert.equal(paid.actions.length, 0)
  move('continue')
  const decision = project(side)
  assert(decision.actions.some(a => a.kind === 'continue'))
  Object.assign(seats[side], { approach, paid, decision })
}

async function walk({ touch, side, hand }) {
  document.documentElement.dataset.actionHand = hand
  const views = window.seats[side]
  const find = selector => document.querySelector('.desk ' + selector)
  const next = () => find('[data-opponent-pace=next]')
  const auto = () => find('[data-opponent-pace=auto]')
  const requests = []
  let stage, time = performance.now()
  const check = (ok, why) => { if (!ok) throw Error(side + ' ' + stage + ': ' + why) }
  function show(frame, step, opponentSteps, busy = false, puzzle) {
    stage = frame
    const view = views[frame]
    const id = side + (view.run ? 'run' : 'turn')
    const brief = { id, side, revision: step, level: 0, puzzle: puzzle?.position.id }
    window.show(view, id, step, {
      view, brief, step, recordedAt: Date.now(), chat: [], opponentSteps,
      opponentMoveFrom: opponentSteps === 'paused' ? step - 1 : undefined,
      lastDecisionBy: side === 'runner' ? 'corp' : 'runner',
    }, { busy, next: () => requests.push('next'), set: async enabled => { requests.push(enabled) } }, puzzle && { puzzle })
  }
  function point(button, x = .5, y = .5) {
    const r = button.getBoundingClientRect()
    const at = [r.x + x * r.width, r.y + y * r.height]
    check(button.contains(document.elementFromPoint(...at)), 'obscured ' + button.textContent)
    return at
  }
  const tap = (at, target) => { time = window.tapAt(touch, time, at, target) }
  function stable(element, old) {
    const r = element.getBoundingClientRect()
    if (old) for (const k of ['x', 'y', 'width', 'height'])
      check(Math.abs(r[k] - old[k]) <= 1, element.className + ' moved: ' + k + ' ' + old[k] + ' → ' + r[k])
    return r
  }
  function controls(previous) {
    const pool = find('.opponentStatus .creditPool')
    const opponent = views[stage][side === 'runner' ? 'corp' : 'runner']
    check(pool?.textContent === opponent.credits + '₡' && pool.scrollWidth <= pool.clientWidth + 1, 'wrong or clipped opponent balance')
    point(pool)
    if (!views[stage].run) {
      const clicks = find('.opponentStatus .clicksLeft')
      check(clicks?.textContent === String(opponent.clicks), 'wrong remaining clicks')
      point(clicks)
    }
    return [next(), auto()].map((button, i) => {
      check(button?.matches('.progressDock .panelCommand:not(:disabled, [data-action])'), 'missing pace control')
      check(button.textContent === window.lang.t(i ? 'Auto' : 'Next move'), 'wrong pace label')
      const r = stable(button, previous?.[i])
      check(r.width >= 24 && r.height >= 24 && button.scrollHeight <= button.clientHeight + 1 &&
        button.scrollWidth <= button.clientWidth + 1, 'clipped ' + button.textContent)
      for (const x of [.2, .5, .8]) for (const y of [.2, .5, .8]) point(button, x, y)
      return r
    })
  }
  function amount(value, label = window.lang.text(value + '₡')) {
    const button = [...find('.opponentPlay').querySelectorAll('.logAmount')].find(el => el.getAttribute('aria-label') === label)
    check(button?.textContent.includes(value), 'missing visible amount ' + label)
    point(button)
  }
  const idle = () => check(!find(':is([data-opponent-pace], .opponentPlay, .opponentStatus .creditPool)'), 'leftover step UI')
  const sent = expected => check(requests.join() === expected && !window.moved.length, 'unexpected input ' + requests.join())

  show('before', 0, 'auto')
  idle()
  check(!find('.progressDock'), 'Auto added a dock outside the run')
  show('play', 1, 'paused')
  document.body.getBoundingClientRect()
  await document.fonts.ready
  const turn = controls()
  const title = window.lang.title({ id: views.card })
  check(find('.opponentPlay .eventCard')?.textContent === title, 'missing opponent card ' + title)
  check(find('.opponentPlay .eventClickCost'), 'missing click cost')
  amount('−5')
  amount('+9')
  const start = point(next())
  tap(start)
  tap(start)
  sent('next')
  show('play', 1, 'paused', true)
  check(next().matches(':disabled') && auto().matches(':disabled'), 'pending request is actionable')
  show('credit', 2, 'paused')
  controls(turn)
  check(!find('.opponentPlay .eventCard'), 'old play carried over')
  tap(start)
  sent('next,next')
  tap(start, auto())
  sent('next,next')
  time += 500
  tap(point(auto()))
  sent('next,next,false')
  show('credit', 2, 'auto')
  idle()
  check(!find('.progressDock'), 'Auto left an empty dock')

  show('approach', 0, 'step')
  idle()
  const dock = stable(find('.progressDock'))
  show('paid', 1, 'paused')
  stable(find('.progressDock'), dock)
  controls()
  const cost = window.lang.parts(views.paid.logMessages.at(-1).message).find(part => part.symbol)
  amount(side === 'runner' ? '3' : '2', cost.text)
  const at = point(next())
  const shifted = [at[0] + 20, at[1]]
  check(next().contains(document.elementFromPoint(...shifted)), 'missing adjacent Next target')
  tap(at)
  sent('next,next,false,next')
  // Space activates on release. A receipt can change the target while
  // the key is down, including before a repeated keydown.
  const space = (button, type, repeat = false) =>
    button.dispatchEvent(new KeyboardEvent(type, { key: ' ', repeat, bubbles: true, cancelable: true }))
  space(next(), 'keydown')
  show('decision', 2, 'step')
  idle()
  stable(find('.progressDock'), dock)
  const pass = find('[data-progress=ordinary]')
  const key = views.decision.actions.find(a => a.kind === 'continue').key
  check(pass?.dataset.action === key && pass.contains(document.elementFromPoint(...at)), 'missing pass at original spot')
  check(!space(pass, 'keydown', true) && !space(pass, 'keyup'), 'held Space allowed a pass')
  tap(shifted)
  tap(at)
  const alternative = views.decision.actions.find(a => side === 'runner' ? a.id === 'cache' : a.kind === 'rez')
  const other = document.querySelector('button[data-action="' + alternative.key + '"]')
  check(other, 'missing alternative to pass')
  tap(at, other)
  sent('next,next,false,next')
  time += 500
  tap(at)
  check(window.moved.length === 1 && window.moved[0].key === key, 'deliberate pass failed')

  // The puzzle goal shares the same space as a move receipt. Replay the
  // paid move inside that frame, particularly on short landscape screens.
  const puzzle = { position: views.position, revealed: 0, demonstrate() {} }
  show('before', 0, 'step', false, puzzle)
  show('play', 1, 'paused', false, puzzle)
  check(find('.puzzleDesk'), 'missing puzzle controls')
  controls()
  amount('−5')
  amount('+9')
}

await walkTableSeats('Opponent steps', seats, walk)
