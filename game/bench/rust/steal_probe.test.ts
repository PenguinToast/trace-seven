import assert from 'node:assert/strict'
import test from 'node:test'
import { cards, cardLegality, deckStats, validate } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { agendas, costs, probe } from './steal_probe.ts'
import { TEXT_PROFILE } from './tensor.ts'

type Probe = ReturnType<typeof probe>

function at(p: Probe, step: number) {
  const row = p.rows[step + 1]
  assert.ok(row?.type === 'step' && row.step === step, p.id + ' step ' + step)
  return row
}

function selected(p: Probe, step: number) {
  const row = at(p, step)
  return row.actions[row.choice]
}

test('Each printed Corp agenda is installed from HQ and stolen from a remote in a legal Open game', () => {
  const expected = Object.values(cards).filter(c => c.type === 'agenda' && c.side === 'corp')
  assert.deepEqual(agendas, expected.map(c => c.id).sort())
  assert.ok(expected.some(c => cardLegality(c, 'standard') === 'banned'))
  for (const id of agendas) {
    const p = probe(id), header = p.rows[0], end = p.rows.at(-1)
    assert.equal(p.blocked, '', id)
    assert.equal(p.banned, cardLegality(cards[id], 'standard') === 'banned')
    assert.ok(header.type === 'game' && header.target === id && header.variant === 'steal')
    assert.ok(canPair(header.corp, header.runner), id)
    for (const deck of [header.corp, header.runner]) {
      assert.equal(deck.format, 'open')
      assert.deepEqual(validate(deck), [], id)
    }
    const { size, points } = deckStats(header.corp)
    assert.deepEqual([size, points], [46, 20])
    const install = selected(p, p.install), run = selected(p, p.run)
    assert.ok(install.kind === 'play' && install.hand !== undefined)
    assert.equal(at(p, p.install).view.corp.hand[install.hand], id)
    assert.ok(p.install < p.run && p.run < p.access)
    assert.ok(run.kind === 'run' && run.server?.startsWith('remote'))
    const access = at(p, p.access)
    assert.equal(access.view.run?.server, run.server)
    assert.equal(access.side, 'runner')
    assert.equal(access.phase, 'access')
    assert.ok(access.view.focus && 'id' in access.view.focus && access.view.focus.id === id)
    assert.equal(selected(p, p.access).access, 'steal')
    assert.deepEqual(access.state.runner.scored, [])
    assert.ok(p.access < p.stolen && p.stolen <= p.settled && p.settled <= p.boundary, id)
    assert.deepEqual(at(p, p.stolen).state.runner.scored, [id])
    const resolved = at(p, p.settled)
    assert.equal(resolved.view.run, undefined)
    assert.equal(resolved.state.runner.points,
      id === 'project_vacheron' ? 0 : id === 'let_them_dream' ? 1 : cards[id].points, id)
    assert.equal(at(p, p.boundary).phase, 'action')
    assert.ok(end?.type === 'end' && end.truncated && !end.winner)
    assert.equal(end.step, p.boundary + 1)
  }
  assert.throws(() => probe('tithe'), /agenda ID/)
  assert.throws(() => probe('offworld_office', false, 'decline'), /variant/)
})

test('Declining a printed cost preserves the same pre-access deal, credits, clicks and programs', () => {
  for (const id of costs) {
    const paid = probe(id), refused = probe(id, false, 'decline')
    assert.equal(refused.blocked, '')
    assert.equal(paid.access, refused.access)
    const before = at(paid, paid.access), other = at(refused, refused.access)
    assert.deepEqual(before.state, other.state)
    assert.deepEqual(before.actions, other.actions)
    assert.equal(selected(refused, refused.access).access, 'leave')
    const after = at(refused, refused.settled).state
    assert.deepEqual(after.runner, before.state.runner)
    assert.deepEqual(after.rig, before.state.rig)
    assert.equal(refused.stolen, -1)
  }
  const bellona = probe('bellona')
  assert.equal(at(bellona, bellona.access).state.runner.credits - at(bellona, bellona.stolen).state.runner.credits, 5)
  const melies = probe('melies_city_luxury_line')
  const before = at(melies, melies.access).state.runner, paid = at(melies, melies.stolen).state.runner
  assert.equal(before.clicks - paid.clicks, 1)
  // Thule asks for a separate payment after the agenda changed hands.
  assert.equal(selected(melies, melies.stolen).answer, true)
  const settled = at(melies, melies.settled).state.runner
  assert.deepEqual([paid.clicks - settled.clicks, paid.credits - settled.credits], [1, 2])
  const sds = probe('sds_drone_deployment')
  const trash = at(sds, sds.access + 1)
  assert.deepEqual(trash.actions.map(a => a.id), ['marjanah', 'mayfly'])
  assert.deepEqual(trash.state.runner.scored, [])
  assert.equal(selected(sds, trash.step).pickPurpose, 'trash')
  assert.deepEqual(at(sds, sds.stolen).state.runner.discard, ['mayfly'])
})

test('Runner reactions resolve before Corp damage, with identical choices and chance under compact-5', () => {
  const p = probe('fujii_asset_retrieval', true)
  const reaction = at(p, p.stolen), settled = at(p, p.settled).state
  assert.equal(reaction.side, 'runner')
  assert.ok(reaction.view.focus && 'id' in reaction.view.focus && reaction.view.focus.id === 'pantograph')
  assert.equal(selected(p, p.stolen).id, 'telework_contract')
  assert.equal(reaction.state.runner.discard.length, 0)
  assert.equal(settled.runner.discard.length, 2)
  assert.deepEqual(settled.rig.map(f => 'id' in f && f.id), ['pantograph', 'telework_contract'])
  assert.ok(p.rows[0].type === 'game' && p.rows[0].tensorProfile === TEXT_PROFILE)
  const plain = probe(p.id)
  for (let i = 0; i < p.steps; i++) {
    const { tensor, ...row } = at(p, i)
    assert.ok(tensor?.length)
    assert.deepEqual(row, at(plain, i))
  }
  const sting = probe('sting')
  assert.deepEqual(at(sting, sting.access).state.corp.scored, ['sting'])
  assert.equal(at(sting, sting.stolen).state.runner.discard.length - at(sting, sting.access).state.runner.discard.length, 2)
})

test('The location of a stolen Project Vacheron controls when its points count', () => {
  const remote = probe('project_vacheron'), archives = probe(remote.id, false, 'archives')
  assert.equal(archives.blocked, '')
  assert.equal(selected(archives, archives.run).server, 'archives')
  assert.deepEqual(at(archives, archives.access).state.corp.discard, [remote.id])
  assert.equal(at(archives, archives.stolen).state.runner.points, 3)
  const before = at(remote, remote.stolen).state, after = at(remote, remote.boundary).state
  assert.equal(before.runner.points, 0)
  assert.equal(after.runner.points, 3)
  assert.equal(after.turn - before.turn, 4)
})

test('Daeg can charge the newly installed Propeller only if Pantograph resolves first', () => {
  const install = probe('offworld_office', false, 'install-first')
  const charge = probe('offworld_office', false, 'charge-first')
  assert.deepEqual(at(install, install.stolen).state, at(charge, charge.stolen).state)
  for (const p of [install, charge]) {
    assert.equal(p.blocked, '')
    const trigger = selected(p, p.stolen)
    assert.equal(trigger.trigger, 'steal')
    assert.equal(trigger.id, p === install ? 'pantograph' : 'daeg_first_net_cat')
    const program = at(p, p.settled).state.rig.at(-1)
    assert.ok(program && 'id' in program && program.id === 'propeller')
    assert.ok('counters' in program && program.counters && typeof program.counters === 'object')
    assert.deepEqual(program.counters, { power: p === install ? 5 : 4 })
  }
})

test('Trashed Tucana persists until its steal trigger resolves, even when the Corp recovers it first', () => {
  for (const id of ['send_a_message', 'the_basalt_spire']) {
    const agenda = probe(id, false, 'agenda-first'), upgrade = probe(id, false, 'tucana-first')
    assert.deepEqual(at(agenda, agenda.stolen).state, at(upgrade, upgrade.stolen).state)
    for (const p of [agenda, upgrade]) {
      assert.equal(p.blocked, '')
      const trash = at(p, p.access - 1)
      assert.ok(trash.view.focus && 'id' in trash.view.focus && trash.view.focus.id === 'tucana')
      assert.ok('rezzed' in trash.view.focus && trash.view.focus.rezzed)
      assert.equal(selected(p, trash.step).access, 'trash')
      assert.equal(trash.view.run?.server, at(p, p.access).view.run?.server)
      const order = at(p, p.stolen)
      assert.equal(order.side, 'corp')
      assert.deepEqual(order.state.corp.discard, ['tucana'])
      assert.deepEqual(order.actions.map(a => a.card), ['runner.scored.0', 'corp.discard.0'])
      assert.equal(selected(p, order.step).id, p === agenda ? id : 'tucana')
      const { corp, servers } = at(p, p.settled).state
      const installed = servers[1].ice[0]
      assert.ok('id' in installed && installed.id === 'tithe' && 'rezzed' in installed && installed.rezzed)
      if (id === 'send_a_message') {
        const hq = servers[0].ice[0]
        assert.ok('id' in hq && hq.id === 'palisade' && 'rezzed' in hq && hq.rezzed)
        assert.deepEqual(corp.discard, ['tucana'])
      } else {
        assert.deepEqual(corp.discard, [])
        assert.ok(corp.hand.includes('tucana'))
      }
    }
  }
})

test('Corp choices follow the stolen physical card into the Runner score area', () => {
  const think = probe('oracle_thinktank')
  assert.equal(at(think, think.stolen).state.runner.tags, 1)
  assert.equal(selected(think, think.ability).card, 'runner.scored.0')
  const returned = at(think, think.boundary).state
  assert.deepEqual(returned.runner.scored, [])
  assert.equal(returned.runner.tags, 0)
  assert.ok(Array.isArray(returned.corp.deck) && returned.corp.deck.includes(think.id))

  const next = probe('next_big_thing')
  assert.equal(selected(next, next.ability).card, 'runner.scored.0')
  const hq = at(next, next.ability).state.corp.hand.length
  assert.equal(at(next, next.ability + 1).state.corp.hand.length, hq + 4)
  assert.equal(selected(next, next.ability + 1).pickPurpose, 'recycle')
  assert.deepEqual(at(next, next.boundary).state.runner.scored, [next.id])
})
