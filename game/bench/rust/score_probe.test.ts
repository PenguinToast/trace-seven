import assert from 'node:assert/strict'
import test from 'node:test'
import { cards, cardLegality, deckStats, validate } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { agendas, probe } from './score_probe.ts'
import { TEXT_PROFILE } from './tensor.ts'

type Probe = ReturnType<typeof probe>

function at(p: Probe, index: number) {
  const row = p.rows[index + 1]
  assert.ok(row?.type === 'step' && row.step === index, p.id + ' step ' + index)
  return row
}

function selected(p: Probe, index: number) {
  const row = at(p, index)
  return row.actions[row.choice]
}

test('Every Corp agenda including Standard bans is legally installed and scored in an Open match', () => {
  const expected = Object.values(cards).filter(c => c.side === 'corp' && c.type === 'agenda')
  assert.deepEqual(agendas, expected.map(c => c.id).sort())
  assert.ok(expected.some(c => cardLegality(c, 'standard') === 'banned'))
  for (const id of agendas) {
    const p = probe(id), header = p.rows[0], end = p.rows.at(-1)
    assert.equal(p.blocked, '', id)
    assert.equal(p.banned, cardLegality(cards[id], 'standard') === 'banned')
    assert.ok(header.type === 'game' && header.target === id)
    assert.ok(canPair(header.corp, header.runner))
    for (const deck of [header.corp, header.runner]) {
      assert.equal(deck.format, 'open')
      assert.deepEqual(validate(deck), [], id)
    }
    const { size, points } = deckStats(header.corp)
    assert.deepEqual([size, points], [46, 20])
    assert.ok(at(p, 0).state.corp.hand.includes(id))
    assert.equal(p.scores.length, p.installs.length)
    assert.equal(p.score, p.scores.at(-1))
    for (const [i, step] of p.scores.entries()) {
      const before = at(p, p.installs[i]), install = selected(p, p.installs[i]), score = selected(p, step)
      assert.ok(step > p.installs[i] && install.kind === 'play' && install.hand !== undefined)
      assert.equal(before.view.corp.hand[install.hand], id)
      assert.equal(score.kind, 'score')
      assert.equal(score.id, id)
      assert.equal(at(p, step).side, 'corp')
    }
    assert.ok(p.scored > p.score && p.settled >= p.scored && p.boundary >= p.settled, id)
    assert.equal(at(p, p.settled).state.corp.scored.filter(k => k === id).length, p.scores.length, id)
    assert.equal(at(p, p.boundary).phase, 'action')
    assert.equal(at(p, p.boundary).side, 'runner')
    assert.ok(end?.type === 'end' && end.truncated && !end.winner)
    assert.equal(end.step, p.boundary + 1)
  }
  assert.throws(() => probe('hedge_fund'), /agenda ID/)
})

test('Azef pays the installed-card cost before scoring and deals damage on a repeatable tape', () => {
  const p = probe('azef_protocol', true), cost = p.score + 1
  assert.equal(selected(p, cost).pickPurpose, 'trash')
  assert.equal(selected(p, cost).id, 'regolith_mining_license')
  assert.ok(cost < p.scored)
  const after = at(p, p.settled).state
  assert.deepEqual(after.corp.discard, ['regolith_mining_license'])
  assert.equal(after.runner.discard.length, 2)
  assert.equal(after.runner.hand.length, 3)
  assert.ok(p.rows[0].type === 'game' && p.rows[0].tensorProfile === TEXT_PROFILE)
  const replay = probe(p.id)
  for (let i = 0; i < p.steps; i++) {
    const { tensor, ...row } = at(p, i)
    assert.ok(tensor?.length)
    assert.deepEqual(row, at(replay, i))
  }
  assert.deepEqual(p.rows.at(-1), replay.rows.at(-1))
})

test('Scored and delayed choices operate on real counters and cards in Archives', () => {
  const second = probe('megaprix_qualifier')
  assert.equal(second.scores.length, 2)
  assert.equal(at(second, second.settled).state.corp.points, 3)
  const king = probe('kingmaking')
  const promoted = at(king, king.settled).state.corp
  assert.deepEqual(promoted.scored, ['kingmaking', 'superconducting_hub'])
  assert.equal(promoted.hand.length, at(king, king.score).state.corp.hand.length + 2)

  const purge = probe('cyberdex_sandbox')
  assert.equal(at(purge, purge.settled).state.corp.credits, at(purge, purge.score).state.corp.credits + 4)
  const virus = (s: number) => at(purge, s).state.rig[0] as { counters: { virus: number } }
  assert.equal(virus(purge.score).counters.virus, 1)
  assert.equal(virus(purge.settled).counters.virus, 0)

  const delayed = probe('project_ingatan')
  assert.deepEqual(at(delayed, delayed.settled).state.corp.discard, ['palisade'])
  assert.ok(delayed.focusChoices >= 2)
  const later = at(delayed, delayed.boundary).state
  assert.ok(!later.corp.discard.includes('palisade'))
  assert.ok(later.servers[0].ice.some(f => 'id' in f && f.id === 'palisade'))
})

test('Post-score probes spend counters during runs and forfeit scored agendas in live windows', () => {
  const yagi = probe('project_yagi_uda')
  assert.ok(yagi.score < yagi.run && yagi.run < yagi.ability)
  assert.equal(selected(yagi, yagi.ability).id, yagi.id)
  assert.equal(selected(yagi, yagi.ability + 1).id, 'palisade')
  assert.equal(selected(yagi, yagi.ability + 2).id, 'tithe')
  assert.ok(at(yagi, yagi.boundary).state.corp.hand.includes('palisade'))
  const lead = probe('false_lead')
  assert.equal(at(lead, lead.ability).state.active, 'runner')
  assert.deepEqual(at(lead, lead.boundary).state.corp.scored, [])
  assert.equal(at(lead, lead.boundary).state.runner.clicks, 2)
  const trust = probe('divested_trust')
  const restored = at(trust, trust.boundary).state
  assert.deepEqual(restored.corp.scored, [])
  assert.deepEqual(restored.runner.scored, [])
  assert.ok(restored.corp.hand.includes('superconducting_hub'))
})
