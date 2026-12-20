import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { rank } from '../../ai/policy.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'

function attack(g: ReturnType<typeof fixture>, list: Record<string, number>, runner?: Record<string, number>) {
  g.runner.extraPoints = g.goal - 3
  g.check()
  const choose = hardPilot(g, 'runner', list)
  function pick() {
    const options = g['clickActions']('runner')
    g['current'] = { options, phase: 'action', side: 'runner' }
    const v = g.project('runner')
    if (runner) v.decklist = runner
    const selected = rank(context(v, 'hard', {}, list))!
    return { selected, action: options[v.actions.indexOf(selected.action)] }
  }
  function win() {
    assert.throws(() => {
      for (let i = 0; i < 8; i++) play(pick().action.exec!(), choose)
    }, () => g.winner === 'runner')
  }
  return { pick, win }
}

test('Chain a click gain and two different breaker installs, reserving a click to steal Ikawah', () => {
  const g = fixture(), prize = put(g, 'ikawah_project', 'new')
  prize.faceup = true
  const site = prize.server!
  rez(g, 'ice_wall', site)
  rez(g, 'enigma', site)
  const bank = put(g, 'kati_jones')
  put(g, 'all_nighter')
  add(g, 'corroder')
  add(g, 'gordian_blade')
  g.runner.credits = 0
  g.runner.clicks = 4
  const { pick, win } = attack(g, { ikawah_project: 3, ice_wall: 3, enigma: 3 })
  bank.counters.credit = 6
  assert.equal(pick().selected.prize, undefined)
  bank.counters.credit = 12
  assert.deepEqual(new Set(pick().selected.sequence), new Set([
    'all_nighter', 'kati_jones', 'corroder', 'gordian_blade', 'run', site,
  ]))
  win()
})

test('Credits and grip from different actions combine to pay a toll and an Obokata steal', () => {
  const g = fixture(), prize = put(g, 'obokata_protocol', 'new')
  prize.faceup = true
  const site = prize.server!
  rez(g, 'ice_wall', site)
  put(g, 'corroder')
  put(g, 'professional_contacts')
  add(g, 'diesel')
  g.runner.credits = 0
  g.runner.clicks = 3
  const { pick, win } = attack(g, { obokata_protocol: 3, ice_wall: 3 })
  assert.equal(pick().selected.prize, 3)
  win()
})

test('Earn before clearing three tags when basic credits alone leave the Corp a lethal shot', () => {
  const g = fixture('sync_everything_everywhere'), list = { scorched_earth: 2 }
  put(g, 'armitage_codebusting')
  put(g, 'all_nighter')
  add(g, 'easy_mark')
  g.runner.credits = 1
  g.runner.tags = 3
  g.runner.clicks = 4
  const { pick } = attack(g, list)
  // Without a removal offer at one credit, the front of SYNC
  // still charges three per tag. Flipping it restores the normal price.
  assert.equal(pick().selected.sequence, undefined)
  g.corp.identity.marks.face = 1
  assert.deepEqual(new Set(pick().selected.sequence), new Set([
    'armitage_codebusting', 'all_nighter', 'easy_mark', 'remove-tag',
  ]))
  for (let i = 0; i < 6; i++) play(pick().action.exec!(), hardPilot(g, 'runner', list))
  assert.equal(g.runner.tags, 0)
})

test('Dig for one missing fracter without knowing where it is in the stack', () => {
  const g = fixture(), prize = put(g, 'ikawah_project', 'new')
  prize.faceup = true
  rez(g, 'ice_wall', prize.server!)
  g.runner.credits = 6
  g.runner.clicks = 4
  g.runner.deck.splice(3)
  add(g, 'corroder', 'deck')
  for (let i = 0; i < 4; i++) add(g, 'easy_mark')
  add(g, 'diesel')
  const pool = { sure_gamble: 3, easy_mark: 4, diesel: 1, corroder: 1 }
  const { pick, win } = attack(g, { ikawah_project: 3, ice_wall: 3 }, pool)
  const first = pick().selected
  assert.deepEqual(first.dig, { draws: 3, probability: 0.75, outs: ['corroder'] })
  assert.equal(first.action.id, 'diesel')
  assert.equal(first.prize, undefined)
  g.runner.deck.reverse()
  assert.deepEqual(pick().selected, first)
  g.runner.deck.reverse()
  win()
})

test('Two clicks can find and play a bypass event but cannot install a drawn breaker and run', () => {
  const g = fixture(), prize = put(g, 'send_a_message', 'new')
  prize.faceup = true
  rez(g, 'ice_wall', prize.server!)
  g.runner.credits = 6
  g.runner.clicks = 2
  g.runner.deck.splice(2)
  add(g, 'corroder', 'deck')
  add(g, 'inside_job', 'deck')
  for (let i = 0; i < 4; i++) add(g, 'easy_mark')
  const pool = { sure_gamble: 2, easy_mark: 4, inside_job: 1, corroder: 1 }
  const { pick, win } = attack(g, { send_a_message: 3, ice_wall: 3 }, pool)
  const first = pick().selected
  assert.deepEqual(first.dig, { draws: 1, probability: 0.25, outs: ['inside_job'] })
  assert.equal(first.action.kind, 'draw')
  win()
})

test('An installed R&D Interface rewards finding a missing breaker without claiming hidden points', () => {
  const g = fixture()
  // Match the registered counts below, including the installed wall.
  g.corp.deck.length = 2
  for (let i = 0; i < 2; i++) {
    add(g, 'send_a_message', 'deck')
    add(g, 'ice_wall', 'deck')
  }
  add(g, 'send_a_message', 'deck')
  add(g, 'hedge_fund', 'deck')
  rez(g, 'ice_wall', 'rd')
  put(g, 'r_d_interface')
  g.runner.credits = 12
  g.runner.clicks = 3
  g.runner.deck.length = 0
  add(g, 'armitage_codebusting', 'deck')
  add(g, 'armitage_codebusting', 'deck')
  add(g, 'corroder', 'deck')
  for (let i = 0; i < 4; i++) add(g, 'easy_mark')
  add(g, 'diesel')
  const pool = { armitage_codebusting: 2, easy_mark: 4, diesel: 1, corroder: 1, r_d_interface: 1 }
  const { pick, win } = attack(g, { send_a_message: 3, hedge_fund: 3, ice_wall: 3 }, pool)
  const first = pick().selected
  assert.deepEqual(first.dig?.outs, ['corroder'])
  assert.equal(first.prize, undefined)
  win()
})

test('Combine a held bypass with an install before contesting a partly hidden remote', () => {
  const g = fixture(), prize = put(g, 'project_beale', 'new')
  prize.counters.advancement = 1
  rez(g, 'ice_wall', prize.server!)
  put(g, 'enigma', prize.server!)
  add(g, 'corroder')
  add(g, 'inside_job')
  g.runner.credits = 6
  g.runner.clicks = 2
  const answer = hardPilot(g, 'runner', { project_beale: 3, ice_wall: 1, enigma: 3 })
  for (const id of ['corroder', 'inside_job']) {
    const options = g['clickActions']('runner')
    const choice = options[answer({ side: 'runner', phase: 'action', options })]
    assert.equal(choice.id, id)
    play(choice.exec!(), answer)
  }
  assert.ok(g.runner.scored.includes(prize))
})
