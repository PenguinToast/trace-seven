// Exercise the player's inputs against real seat-specific snapshots. A
// request to see another opponent move must never submit a game action.
import assert from 'node:assert/strict'
import { privateBoard } from '../../server/model.ts'
import { deal, ready, run, until } from '../matches/resourceBoard.ts'
import { locales, setLocale, tablePage, walkTableGroups } from './browserTable.mjs'
import { checkLayout } from './responsive.mjs'

const game = deal(['cleaver'], ['sure_gamble', 'cache'], {
  servers: [{ id: 'rd', ice: ['palisade'] }],
  corp: { credits: 20, hand: ['hedge_fund'] },
})
const project = side => structuredClone(privateBoard(game.project(side), side))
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
  game.apply(side, 'stop/approach-ice/always')
  if (side === 'corp') ready(game)
  const before = project(side)
  const card = side === 'runner' ? 'hedge_fund' : 'sure_gamble'
  move('play', card)
  const play = project(side)
  move('credit')
  seats[side] = { before, card, play, credit: project(side) }
}
move('play', 'cache')
run(game, 'rd')
until(game, () => game.run?.phase === 'approach-ice')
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
  function show(frame, step, opponentSteps, busy = false) {
    stage = frame
    const view = views[frame]
    const id = side + (view.run ? 'run' : 'turn')
    const brief = { id, side, revision: step, level: 0 }
    window.show(view, id, step, {
      view, brief, step, recordedAt: Date.now(), chat: [], opponentSteps,
      opponentMoveFrom: opponentSteps === 'paused' ? step - 1 : undefined,
      lastDecisionBy: side === 'runner' ? 'corp' : 'runner',
    }, { busy, next: () => requests.push('next'), set: enabled => requests.push(enabled) })
  }
  function point(button, x = .5, y = .5) {
    const r = button.getBoundingClientRect()
    const at = [r.x + x * r.width, r.y + y * r.height]
    check(button.contains(document.elementFromPoint(...at)), 'obscured ' + button.textContent)
    return at
  }
  // A native double-tap can be redirected to the replacement control.
  // Keep its timing deterministic even while new fonts or images load.
  function tap([clientX, clientY], target = document.elementFromPoint(clientX, clientY)) {
    const init = { clientX, clientY, bubbles: true, cancelable: true, pointerType: touch ? 'touch' : 'mouse' }
    for (const event of [new PointerEvent('pointerdown', init), new PointerEvent('pointerup', init),
      new MouseEvent('click', { ...init, detail: 1 })]) {
      Object.defineProperty(event, 'timeStamp', { value: time += 25 })
      window.flush(() => target.dispatchEvent(event))
    }
  }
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
}

let count = 0
await walkTableGroups('Opponent steps', async profiles => {
  const first = profiles[0]
  const { p, touch, errors } = await tablePage(...first.layout.slice(0, 2), false, first)
  try {
    await p.evaluate(data => { window.seats = data }, seats)
    for (const [i, locale] of locales.entries()) {
      await setLocale(p, locale)
      for (const { layout, index, label, mixedPrimary } of profiles) {
        try {
          if (profiles.length > 1) {
            const [width, height] = layout
            await p.setViewportSize({ width, height })
            await checkLayout(p, layout)
          }
          for (const side of Object.keys(seats))
            await p.evaluate(walk, { side, touch: touch || mixedPrimary === 'touch', hand: (index + i) % 2 ? 'left' : 'right' })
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
console.log(count, 'layout and language pairs passed for opponent steps in both seats')
