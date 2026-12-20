import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { rank } from '../../ai/policy.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

function scoringRemote(stack: string[], event = 'diesel', identity?: string) {
  const g = fixture(undefined, identity), prize = put(g, 'send_a_message', 'new')
  prize.faceup = true
  rez(g, 'ice_wall', prize.server!)
  rez(g, 'enigma', prize.server!)
  g.runner.extraPoints = g.goal - 3
  g.runner.credits = 12
  g.runner.deck.length = 0
  // At a full grip the ordinary draw policy prefers spending cards.
  for (let i = 0; i < 3; i++) add(g, 'easy_mark')
  add(g, 'armitage_codebusting')
  add(g, event)
  const decklist: Record<string, number> = { [event]: 1, easy_mark: 3, armitage_codebusting: 1 }
  for (const id of stack.slice().reverse()) {
    add(g, id, 'deck')
    decklist[id] = (decklist[id] ?? 0) + 1
  }
  g.check()
  const corp = { send_a_message: 3, ice_wall: 3, enigma: 3 }
  const answer = hardPilot(g, 'runner', corp)
  function pick() {
    const options = g['clickActions']('runner')
    const v = decisionView(g, { options, phase: 'action', side: 'runner' })
    v.decklist = decklist
    const selected = rank(context(v, 'hard', {}, corp))!
    return { selected, act: () => play(options[v.actions.indexOf(selected.action)].exec!(), answer) }
  }
  return { g, pick }
}

test('Diesel can find a fracter plus either decoder for the winning steal', () => {
  const { g, pick } = scoringRemote(['corroder', 'gordian_blade', 'sure_gamble', 'yog_0'])
  const first = pick().selected
  assert.equal(first.action.id, 'diesel')
  assert.equal(first.prize, undefined)
  assert.ok(first.dig)
  assert.equal(first.dig.draws, 3)
  assert.deepEqual(first.dig.outs, [])
  assert.deepEqual(first.dig.sets?.map(pair => pair.slice().sort()).sort(), [
    ['corroder', 'gordian_blade'], ['corroder', 'yog_0'],
  ])
  // Only missing Corroder loses. Drawing both answers to Enigma
  // alongside Corroder still counts as just one winning hand.
  assert.equal(first.dig.probability, 0.75)
  g.runner.deck.reverse()
  assert.deepEqual(pick().selected, first)
  g.runner.deck.reverse()

  // The actual draw leaves Yog behind. Replan with the breakers in
  // hand and resolve the run through the live menus.
  pick().act()
  assert.equal(g.runner.deck[0].id, 'yog_0')
  assert.throws(() => {
    for (let i = 0; i < 3; i++) pick().act()
  }, () => g.winner === 'runner')
})

test('With three clicks, a bypass event can replace the second install and initiate the run', () => {
  const { g, pick } = scoringRemote(['corroder', 'inside_job', 'gordian_blade', 'sure_gamble'])
  g.runner.clicks = 3
  const first = pick()
  assert.equal(first.selected.action.id, 'diesel')
  assert.equal(first.selected.dig?.probability, 0.5)
  assert.deepEqual(first.selected.dig?.sets?.map(pair => pair.slice().sort()), [['corroder', 'inside_job']])
  first.act()
  pick().act()
  assert.throws(() => pick().act(), () => g.winner === 'runner')
})

test('Even a certain draw of both breakers needs two installs, a run and the credits to break', () => {
  const { g, pick } = scoringRemote(['corroder', 'gordian_blade'])
  assert.equal(pick().selected.dig?.probability, 1)
  g.runner.clicks = 3
  assert.equal(pick().selected.dig, undefined)
  g.runner.clicks = 4
  g.runner.credits = 6 // Install prices alone.
  assert.equal(pick().selected.dig, undefined)
})

test('Without Diesel, two basic draws still leave time to install Corroder and play Inside Job', () => {
  const { g, pick } = scoringRemote(['inside_job', 'corroder'], 'sure_gamble')
  const first = pick()
  assert.equal(first.selected.action.kind, 'draw')
  assert.equal(first.selected.dig?.followDraw, true)
  assert.equal(first.selected.dig?.probability, 1)
  first.act()
  const second = pick()
  assert.equal(second.selected.action.kind, 'draw')
  assert.deepEqual(second.selected.dig?.outs, ['corroder'])
  second.act()
  pick().act()
  assert.throws(() => pick().act(), () => g.winner === 'runner')
})

test('A same-type bonus install lets two newly drawn breakers open a remote with two clicks left', () => {
  const { g, pick } = scoringRemote(['corroder', 'gordian_blade', 'sure_gamble'], 'diesel', 'hayley_kaplan_universal_scholar')
  g.runner.clicks = 3
  assert.deepEqual(pick().selected.dig?.sets, [['corroder', 'gordian_blade']])
  pick().act()
  pick().act()
  assert.equal(g.runner.clicks, 1)
  assert.throws(() => pick().act(), () => g.winner === 'runner')
})

test('The first-tool discount makes the drawn pair affordable only once per turn', () => {
  const { g, pick } = scoringRemote(['corroder', 'gordian_blade', 'sure_gamble'], 'diesel', 'reboot_kate_mac_mccaffrey_digital_tinker')
  // Five for the two installs and one per stop. Enigma can't take a
  // click when the run already spent the last one.
  g.runner.credits = 6
  assert.equal(pick().selected.dig, undefined)
  g.runner.credits = 7
  assert.deepEqual(pick().selected.dig?.sets, [['corroder', 'gordian_blade']])
  for (let i = 0; i < 3; i++) pick().act()
  assert.equal(g.runner.credits, 2)
  assert.throws(() => pick().act(), () => g.winner === 'runner')
})
