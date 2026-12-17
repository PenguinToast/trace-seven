import assert from 'node:assert/strict'
import test from 'node:test'
import { encode as original } from '../../bench/neural/encode.ts'
import { encode } from '../../bench/neural/encode2.ts'
import { cards, decks } from '../../catalog.ts'
import { publicAction } from '../../engine/projection.ts'
import { add, exercise, fixture, install, pass, start, step } from '../rulings/corpRulingsHelpers.ts'
import { fixture as rig, next, put, rez } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

const corp = decks['starter-corp'].cards, runner = decks['starter-runner'].cards

test('The Runner can use an earlier disclosure but cannot detect a swapped agenda or hidden order', () => {
  const g = fixture()
  step(g, 'keep')
  const prize = install(g, 'offworld_office', 'new')
  const trap = install(g, 'urtica_cipher', 'new')
  const before = encode(g.project('runner'), corp, {})
  const roots = (x: typeof before) => x.board.filter(b => b[1] === 16).map(b => b[0])
  assert.deepEqual(roots(before), [0, 0])
  const known = { knownRoots: { [prize.uid]: prize.id } }
  const remembered = roots(encode(g.project('runner'), corp, known))
  assert.ok(remembered[0] > 0 && remembered[1] === 0)
  Object.assign(prize, { uid: g.uid(), id: trap.id, card: trap.card })
  Object.assign(trap, { uid: g.uid(), id: 'offworld_office', card: cards.offworld_office })
  g.corp.hand.reverse()
  g.corp.deck.reverse()
  g.runner.deck.reverse()
  assert.deepEqual(encode(g.project('runner'), corp, known), before)
  assert.throws(() => encode(g.project('omni'), corp, {}), /acting seat/)
})

test('Install options refer to their copy and destination across key, handle and menu changes', () => {
  const g = fixture()
  install(g, 'offworld_office', 'new')
  install(g, 'urtica_cipher', 'new')
  const ice = add(g, 'whitespace')
  start(g)
  const v = g.project('corp')
  const first = encode(v, runner, {})
  const options = first.actions.filter((_, i) => v.actions[i].card === ice.uid)
  assert.equal(options.length, v.servers.length + 1)
  const source = options[0][2]
  assert.equal(first.board[source - 1][1], 5)
  assert.ok(options.every(a => a[2] === source))
  assert.equal(new Set(options.map(a => a[3])).size, options.length)
  v.corp.hand.find(f => f.uid === ice.uid)!.uid = 'renamed'
  v.actions.reverse().forEach((a, i) => {
    if (a.card === ice.uid) a.card = 'renamed'
    a.key = String(i)
  })
  const reversed = Object.fromEntries(Object.entries(runner).reverse())
  assert.deepEqual(encode(v, reversed, {}), { ...first, actions: first.actions.slice().reverse() })
  assert.notDeepEqual(encode(v, {}, {}).board, first.board)
})

test('Complete Image can name every Runner print offered, including those outside the two lists', () => {
  const g = fixture()
  g.runner.points = 3
  g.flags.lastSuccess = 1
  const prints = Object.keys(cards).sort()
  let named = false
  exercise(g.play(add(g, 'complete_image')), d => {
    if (d.prompt !== 'Name a card') return pass(d)
    const actions = d.options.map((o, i) => publicAction(g, o, String(i)))
    const input = encode({ ...g.project('corp'), actions, phase: d.phase }, runner, {})
    assert.deepEqual(input.actions.map(a => prints[a[0] - 1]), actions.map(a => a.id))
    named = true
    return actions.findIndex(a => !runner[a.id!])
  })
  assert.ok(named)
})

test('The chosen ice remains linked to Boomerang and its server after the marking prompt', () => {
  function mark(which: number) {
    const g = rig()
    const ice = [0, 1].map(() => {
      const agenda = put(g, 'offworld_office', 'new')
      agenda.faceup = true
      return rez(g, 'tocsin', agenda.server)
    })
    g.runner.points = g.runner.credits = 5
    let previous: number[] | undefined
    put(g, 'boomerang', undefined, d => {
      if (!d.options.some(a => a.pickPurpose === 'markIce')) return next(d)
      const v = decisionView(g, d)
      const selected = v.actions.findIndex(a => a.card === ice[which].uid)
      previous = encode(v, corp, {}).actions[selected]
      return selected
    })
    assert.ok(previous)
    const v = decisionView(g, { side: 'runner', phase: 'action', options: [...g['basics']('runner')] })
    const { board, actions } = encode(v, corp, {}, previous)
    const choice = board.find(row => row[1] === 23)!
    const target = board[choice[20] - 1]
    const destination = v.actions.findIndex(a => a.kind === 'run' && a.server === ice[which].server)
    assert.equal(target[1], 15)
    assert.equal(target[21], choice[21])
    assert.equal(choice[21], actions[destination][3])
    assert.equal(choice[2], board.find(row => row[1] === 22)![4])
    return { legacy: original(v, corp, {}), choice, previous }
  }
  const left = mark(0), right = mark(1)
  assert.deepEqual(left.legacy, right.legacy)
  assert.notDeepEqual(left.choice, right.choice)
  assert.notDeepEqual(left.previous, right.previous)
})
