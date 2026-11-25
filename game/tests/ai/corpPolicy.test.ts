import test from 'node:test'
import assert from 'node:assert/strict'
import { fixture, add, rez, play, put, run } from '../rulings/rigCases.ts'
import type { Match } from '../../engine.ts'
import type { Option } from '../../engine/api.ts'
import type { View } from '../../types.ts'
import { choose, type Memory } from '../../ai.ts'

// Offer legal actions exactly as the seat sees them, then drive any resulting
// prompts through the same policy. No hidden engine state enters the chooser.
function pilot(m: Match, decklist: Record<string, number>, memory: Memory = {}) {
  m.active = 'corp'
  function decide(options: Option[], extra: Partial<View> = {}) {
    const v: View = {
      ...m.project('corp'),
      decklist,
      active: 'corp',
      decision: 'corp',
      phase: 'action',
      prompt: undefined,
      focus: undefined,
      actions: options.map(({ exec, ...a }, i) => ({ ...a, key: String(i) })),
      ...extra,
    }
    return Number(choose(v, 'hard', memory))
  }
  return (execute = true) => {
    const options = [...m['basics']('corp'), ...m['paid']('corp', 'action', true, true)]
    const a = options[decide(options)]
    if (execute && a.exec)
      play(a.exec(), (d) =>
        decide(d.options, {
          phase: d.phase,
          prompt: d.prompt,
          focus: d.focus && { uid: d.focus.uid, id: d.focus.id },
        }),
      )
    return a
  }
}

test('A known Holo Man line scores a three-advance agenda from HQ with no intervening Runner turn', () => {
  const m = fixture()
  m.corp.clicks = 3
  m.corp.credits = 6
  const tool = rez(m, 'the_holo_man', 'new')
  const doc = add(m, 'off_the_books')
  const step = pilot(m, { the_holo_man: 2, off_the_books: 3 })
  assert.equal(step().server, tool.server)
  assert.equal(step().card, tool.uid)
  assert.equal(doc.counters.advancement, 2)
  assert.equal(step().kind, 'advance')
  assert.equal(step().kind, 'score')
  assert.ok(m.corp.scored.includes(doc))
})

test('Reinforce HQ when a cheap break lets Docklands Pass see the whole hand', () => {
  const m = fixture()
  rez(m, 'whitespace', 'hq')
  put(m, 'unity')
  put(m, 'docklands_pass')
  m.corp.clicks = 1
  add(m, 'send_a_message')
  const wall = add(m, 'palisade')
  const a = pilot(m, { send_a_message: 3, nico_campaign: 3, palisade: 3, whitespace: 3 })(false)
  assert.equal(a.card, wall.uid)
  assert.equal(a.server, 'hq')
})

test('Anoetic Void protects a score but does not empty HQ just to save itself', () => {
  for (const scoring of [false, true]) {
    const m = fixture()
    const gate = rez(m, 'anoetic_void', 'new')
    if (scoring) put(m, 'send_a_message', gate.server)
    add(m, 'hedge_fund')
    add(m, 'whitespace')
    run(m, undefined, gate.server)
    const key = choose(
      {
        ...m.project('corp'),
        decision: 'corp',
        phase: 'choice',
        focus: { uid: gate.uid, id: gate.id },
        prompt: 'End the run for 2 credits and 2 cards from HQ?',
        actions: [
          { key: 'yes', kind: 'choice', label: 'Yes' },
          { key: 'no', kind: 'choice', label: 'No' },
        ],
      },
      'hard',
      {},
    )
    assert.equal(key, scoring ? 'yes' : 'no')
  }
})

test('With one tag and five credits, Mindscaping must deal its damage before End of the Line removes the tag', () => {
  const m = fixture()
  for (let i = 0; i < 4; i++) add(m, 'sure_gamble')
  m.runner.tags = 1
  m.corp.credits = 5
  m.corp.clicks = 2
  add(m, 'end_of_the_line')
  add(m, 'mindscaping')
  const step = pilot(m, { mindscaping: 2, end_of_the_line: 3 })
  assert.equal(step().id, 'mindscaping')
  assert.equal(m.runner.hand.length, 3)
  assert.equal(step(false).id, 'end_of_the_line')
})

test('A sparse asset deck can hide a short agenda in any of three new remotes, using private HQ order', () => {
  const list = { off_the_books: 3, urtica_cipher: 3, byte: 3 }
  const positions = new Set<number>()
  for (const a of Object.keys(list))
    for (const b of Object.keys(list).filter((k) => k !== a)) {
      const m = fixture()
      const c = Object.keys(list).find((k) => k !== a && k !== b)!
      for (const id of [a, b, c]) add(m, id)
      m.corp.clicks = 3
      const step = pilot(m, list)
      const actions = [step(), step(), step()]
      assert.ok(actions.every((o) => o.server === 'new'))
      positions.add(actions.findIndex((o) => o.id === 'off_the_books'))
    }
  assert.deepEqual([...positions].sort(), [0, 1, 2])
})

test('A previously caught bluff or a winning steal rules out another unprotected scoring attempt', () => {
  for (const caught of [true, false]) {
    const m = fixture()
    m.corp.clicks = 1
    put(m, 'urtica_cipher', 'new')
    put(m, 'byte', 'new')
    add(m, 'off_the_books')
    if (!caught) m.runner.extraPoints = m.runner.points = m.project('runner').runner.goal - 2
    const decklist = { off_the_books: 3, urtica_cipher: 3, byte: 3 }
    const memory: Memory = { turn: m.turn, initialRoots: [], bluffSlot: 1, bluffFailed: caught }
    assert.notEqual(pilot(m, decklist, memory)(false).id, 'off_the_books')
  }
})

test('Fully defended remotes let Flood the Market finish a five-advance agenda with two clicks left', () => {
  const m = fixture()
  m.active = 'corp'
  for (let i = 0; i < 4; i++) {
    const asset = put(m, 'spin_doctor', 'new')
    put(m, 'palisade', asset.server)
  }
  const wall = put(m, 'palisade', 'new')
  const doc = add(m, 'send_a_message')
  add(m, 'flood_the_market')
  m.corp.clicks = 3
  m.corp.credits = 3
  const step = pilot(m, { send_a_message: 3, spin_doctor: 3, palisade: 3, flood_the_market: 2 })
  assert.equal(step().server, wall.server)
  assert.equal(step().id, 'flood_the_market')
  assert.equal(doc.counters.advancement, 5)
  assert.equal(step().kind, 'score')
  assert.ok(m.corp.scored.includes(doc))
})

test('Recovering Flood cannot reuse the first Double discount to score a second agenda', () => {
  const m = fixture()
  m.active = 'corp'
  for (let i = 0; i < 5; i++) {
    const asset = i === 0 ? rez(m, 'synchrocyclotron', 'new') : put(m, 'spin_doctor', 'new')
    put(m, 'palisade', asset.server)
  }
  add(m, 'send_a_message')
  add(m, 'flood_the_market')
  m.corp.clicks = 2
  const list = { send_a_message: 3, spin_doctor: 3, palisade: 3, flood_the_market: 2 }
  assert.equal(pilot(m, list)(false).id, 'send_a_message')
  m.flags.double = 1
  assert.notEqual(pilot(m, list)(false).id, 'send_a_message')
})

test('A Teia refuses a free agenda install when it would be the only card in an exposed server', () => {
  const m = fixture('a_teia_ip_recovery')
  m.corp.clicks = 3
  add(m, 'palisade')
  const target = add(m, 'off_the_books')
  const step = pilot(m, { palisade: 2, off_the_books: 3, regolith_mining_license: 3 })
  const action = step()
  assert.equal(action.server, 'new')
  assert.ok(m.corp.hand.includes(target))
  assert.equal(m.servers.filter((s) => s.id.startsWith('remote')).length, 1)
})
