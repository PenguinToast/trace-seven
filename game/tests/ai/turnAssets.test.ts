import test from 'node:test'
import assert from 'node:assert/strict'
import type { Memory } from '../../ai.ts'
import type { Decision } from '../../engine/api.ts'
import { add, fixture, play, put } from '../rulings/rigCases.ts'
import { decision, window } from './rezPilot.ts'

test('Campaigns stay hidden through a Runner turn and pay at the first opportunity, even at half levels', () => {
  for (const level of [-1, 0, .5, 1, 1.5, 2])
    for (const [id, balance, hosted] of [
      ['nico_campaign', 6, 6], ['otto_campaign', 5, 4], ['anthill_excavation_contract', 6, 4],
    ] as const) {
      const m = fixture()
      m.active = 'corp'
      m.corp.credits = 5
      m.corp.clicks = 1
      const card = add(m, id)
      const memory: Memory = {}
      const pilot = (d: Decision) => decision(m, d, level, memory)
      // Start from a legal last-click install. Let the bot decide every rez.
      play(m['actionPhase']('corp', m.corp), d => {
        const install = d.options.findIndex(o => o.kind === 'play' && o.card === card.uid && o.server === 'new')
        return install < 0 ? pilot(d) : install
      })
      play(m['endTurn']('corp', m.corp), pilot)
      m.active = 'runner'
      play(m['beginTurn']('runner', m.runner), pilot)
      assert.equal(card.zone, 'installed')
      assert.equal(m.project('runner').servers.find(s => s.id === card.server)!.root[0].id, undefined)
      // Hold a window open even if Smart would normally pass automatically.
      m.apply('corp', 'stop/end-window/able')
      play(m['endTurn']('runner', m.runner), pilot)
      assert.equal(card.rezzed, false)
      assert.equal(m.corp.credits, 5)
      m.active = 'corp'
      play(m['beginTurn']('corp', m.corp), pilot)
      assert.equal(card.rezzed, true)
      assert.equal(m.corp.credits, balance)
      assert.equal(card.counters.credit, hosted)
    }
})

test('Trashing an unrezzed Nico costs the Runner two credits and the Corp nothing', () => {
  const m = fixture()
  const nico = put(m, 'nico_campaign', 'new')
  play(m.makeRun(nico.server!), d => {
    const trash = d.options.findIndex(o => o.access === 'trash')
    return trash >= 0 ? trash : decision(m, d)
  })
  assert.ok(m.corp.discard.includes(nico))
  assert.equal(m.corp.credits, 30)
  assert.equal(m.runner.credits, 28)
})

test('A turn-start question still lets the Corp bot rez a second campaign in time for its payout', () => {
  for (const id of ['csr_campaign', 'clearinghouse']) {
    const m = fixture()
    m.active = 'corp'
    const card = put(m, id, 'new')
    play(m.rez(card))
    const nico = put(m, 'nico_campaign', 'new')
    let combined = false
    play(m['beginTurn']('corp', m.corp), d => {
      if (d.earlyChoice && !nico.rezzed) {
        combined = true
        // Clearinghouse already had a combined menu in version 3.
        if (id === 'clearinghouse')
          assert.equal(d.options[decision(m, d, 'hard', { legacyPriority: true })].kind, 'continue')
      }
      return decision(m, d)
    })
    assert.ok(combined)
    assert.equal(nico.counters.credit, 6)
  }
})

test('The first payout keeps the ice reserve funded even when paying the rez temporarily dips below it', () => {
  const m = fixture()
  const wall = put(m, 'palisade', 'new')
  put(m, 'send_a_message', wall.server)
  const nico = put(m, 'nico_campaign', 'new')
  m.corp.credits = 3
  m.active = 'corp'
  play(m['beginTurn']('corp', m.corp), d => decision(m, d))
  assert.ok(nico.rezzed)
  assert.equal(m.corp.credits, 4)
})

test('Wait for Otto’s bonus clicks before paying for Bass to finish a four-advance agenda', () => {
  const m = fixture()
  const agenda = put(m, 'offworld_office', 'new')
  const bass = put(m, 'bass_ch1r180g4', 'new')
  const otto = put(m, 'otto_campaign', 'new')
  play(m.rez(otto))
  otto.counters.credit = 2
  m.active = 'corp'
  const memory: Memory = {}
  const pilot = (d: Decision) => decision(m, d, 'hard', memory)
  play(m['beginTurn']('corp', m.corp), pilot)
  assert.equal(bass.rezzed, false)
  assert.equal(m.corp.clicks, 5)
  play(m['actionPhase']('corp', m.corp), pilot)
  assert.ok(m.corp.scored.includes(agenda))
  assert.equal(bass.rezzed, false)
})

test('Two Anthill contracts leave room for the mandatory draw when R&D is almost empty', () => {
  const m = fixture()
  const contracts = [put(m, 'anthill_excavation_contract', 'new'), put(m, 'anthill_excavation_contract', 'new')]
  m.corp.deck.length = 2
  m.active = 'corp'
  play(m['beginTurn']('corp', m.corp), d => decision(m, d))
  assert.equal(contracts.filter(t => t.rezzed).length, 1)
  assert.equal(m.corp.hand.length, 2)
})

test('Even a zero-cost Clearinghouse stays hidden until it will actually fire', () => {
  const m = fixture()
  const card = put(m, 'clearinghouse', 'new')
  for (let i = 0; i < 4; i++) add(m, 'sure_gamble')
  m.active = 'corp'
  card.counters.advancement = 2
  window(m, 'start-window')
  assert.equal(card.rezzed, false)
  card.counters.advancement = 4
  window(m, 'response')
  assert.equal(card.rezzed, false)
  play(m['beginTurn']('corp', m.corp), d => decision(m, d))
  assert.ok(m.corp.discard.includes(card))
  assert.equal(m.runner.hand.length, 0)
})

test('Keeling waits until the Runner is out of clicks and can be forced to discard', () => {
  const m = fixture()
  const doc = put(m, 'dr_vientiane_keeling', 'new')
  for (let i = 0; i < 5; i++) add(m, 'sure_gamble')
  play(m['actionPhase']('runner', m.runner), d => {
    if (d.side === 'runner' && d.phase === 'action') {
      if (m.runner.clicks) assert.equal(doc.rezzed, false)
      return d.options.findIndex(o => o.kind === (m.runner.clicks ? 'credit' : 'end-turn'))
    }
    return decision(m, d)
  })
  assert.ok(doc.rezzed)
  play(m['endTurn']('runner', m.runner), d => decision(m, d))
  assert.equal(m.runner.hand.length, 4)
})

test('Turn-end triggers and action-only rezzes do not wait too late', () => {
  const m = fixture()
  m.active = 'corp'
  const quest = put(m, 'daily_quest', 'new')
  const phat = put(m, 'phat_gioan_baotixita', 'new')
  m.corp.clicks = 0
  play(m['actionPhase']('corp', m.corp), d => decision(m, d))
  assert.ok(quest.rezzed)
  assert.equal(phat.rezzed, false)
  play(m['endTurn']('corp', m.corp), d => decision(m, d))
  assert.equal(phat.counters.power, 1)
})
