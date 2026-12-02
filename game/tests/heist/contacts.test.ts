import assert from 'node:assert/strict'
import test from 'node:test'
import { atRaid, toHeadquarters } from './finish.ts'
import { chooseLender, contactIds, lenders, network, outpost, theftTarget } from '../../heist/contacts.ts'
import { poolFor, presets, validSideboard } from '../../heist/kits.ts'
import { bank, contacts, emptyCollection, nextHeist, offers, planHeist, raid, recruited, signatures, validCollection, type Collection, type RunnerKey } from '../../heist/model.ts'
import { bridgeUsed } from '../../heist/routes.ts'
import { heistDeck } from '../../heist/rules.ts'
import { control } from '../../heist/systems.ts'

test('A Safehouse invitation reaches the contract without crossing or rerolling any job, reward or threat', () => {
  for (const contact of contactIds) for (let i = 2; i < 32; i++) {
    const job = network[contact].job
    const plain = planHeist('swift', 2, i)
    const invited = atRaid('swift', 2, i, job, contact)
    assert.deepEqual(invited.sites!.map(s => [s.job, s.system, s.loot, s.grid]), plain.sites!.map(s => [s.job, s.system, s.loot, s.grid]))
    assert.equal(bridgeUsed(invited), false)
    assert.equal(raid(invited)!.contract, contact)
    assert.equal(!!raid(invited)!.audit, contact === 'journalist')
    assert.equal(invited.sites!.filter(s => s.contract).length, 1)
  }
  assert.deepEqual(planHeist('swift', 1, 1, undefined, 'fence', true), planHeist('swift', 1, 1))
})

test('A contact bonus survives a later flatline. Only a future invitation opens that loan slot', () => {
  for (const id of contactIds.filter(k => k !== 'journalist')) {
    const { job, name, card } = network[id]
    const pair = signatures.filter(k => contacts[k] === name)
    const c = { ...emptyCollection, attempts: 6, unlocked: [...new Set([...emptyCollection.unlocked, ...pair])] }
    assert.equal(recruited(c, id), true)
    const h = atRaid('docklands_pass', 3, 7, job, id)
    const picked = offers(h)[0]
    const next = nextHeist({ ...h, bonus: true }, picked)
    const lost = { heist: next, winner: 'corp' as const, reason: 'Flatline' }
    const earned = bank(c, lost, c.unlocked.includes(picked) ? undefined : picked)
    assert.ok(validCollection(earned))
    assert.equal(earned.favors?.[id], 0)
    assert.equal(bank(earned, lost), earned)
    assert.ok(!poolFor(next).includes(card))
    const later = atRaid('docklands_pass', 3, 8, job, id, true)
    const slots = [card, ...presets(later).signature.slice(0, 5)]
    assert.ok(validSideboard(slots, later))
    assert.ok(!validSideboard(slots, planHeist('docklands_pass', 3, 8)))
    assert.equal(Object.values(heistDeck({ ...later, sideboard: slots }).cards).reduce((a, b) => a + b, 0), 30)
    const ready = toHeadquarters(nextHeist({ ...later, bonus: true }, offers(later)[0]))
    const loot = ready.loot.find(k => !earned.unlocked.includes(k))
    const upgraded = bank(earned, { heist: ready, winner: 'runner' }, loot)
    assert.equal(upgraded.favors?.[id], 3)
    assert.notEqual(theftTarget(id), 'remote1')
  }
})

test('Only publishing the first Audit trail recruits the Journalist. A sale still replaces the standard system', () => {
  const h = planHeist('docklands_pass', 1, 5, 'evidence')
  assert.equal(raid(h)?.audit, true)
  for (const payload of ['sell', 'publish'] as const) {
    const picked = offers(h)[0]
    const finale = toHeadquarters(nextHeist({ ...h, bonus: true, payload }, picked))
    const c = bank(emptyCollection, { heist: finale, winner: 'corp' }, picked)
    assert.ok(validCollection(c))
    assert.equal(recruited(c, 'journalist'), payload === 'publish')
    assert.equal(control(finale).runner.length, 0)
    assert.ok(!control(finale).corp.includes(raid(h)!.system))
  }
  assert.ok(!validCollection({ ...emptyCollection, favors: { journalist: 8 } }))
  assert.ok(!validCollection({ ...emptyCollection, favors: { fake: 0 } }))
})

test('The Warehouse teaches the patch on heist six and the Dockworker duplicates only the starting HQ guard', async () => {
  const { heistDeal } = await import('../../heist/setup.ts')
  const { prepKit } = await import('../../heist/rules.ts')
  const { sideboardFor } = await import('../../heist/kits.ts')
  assert.equal(raid(atRaid('swift', 1, 6, 'warehouse'))!.system, 'probe')
  for (const runner of ['criminal', 'anarch', 'shaper'] as const) {
    const relay = { ...planHeist('swift', 1, 6, 'relay', 'dockworker'), runner }
    const { setup } = heistDeal(relay, 'matching-guards')
    const ice = (id: string) => setup.servers!.find(s => s.id === id)!.ice
    assert.deepEqual(ice('hq'), ice('archives'))
    assert.notDeepEqual(ice('hq'), ice('rd'))
    for (const id of ['courier', 'technician'] as const) {
      const map = { ...planHeist('swift', 1, 4, network[id].job, id), runner }
      const target = network[id].job
      const other = raid(map)!
      const h = nextHeist(map, other.loot, undefined, target)
      assert.equal(raid(h)?.contract, id)
      const hand = prepKit(h).hand
      assert.deepEqual(hand, [h.signature, sideboardFor(h)[0]])
      assert.ok(heistDeck(h).cards[other.loot] >= 2)
      assert.equal(prepKit(h).credits, h.job === 'warehouse' ? 5 : 7)
    }
  }
})

test('Two different Runners establish an outpost. A repeat, a missed bonus or an abandoned job cannot open one', () => {
  let c: Collection = { ...emptyCollection, attempts: 7, unlocked: [...signatures] }
  function result(runner: RunnerKey, bonus: boolean) {
    const h = { ...atRaid('swift', 2, c.attempts + 1, 'warehouse', 'courier'), runner, bonus }
    const after = nextHeist(h, offers(h)[0])
    return { heist: after, winner: 'corp' as const, reason: 'Flatline' }
  }
  c = bank(c, result('anarch', true))
  assert.deepEqual(c.crews?.courier, ['anarch'])
  assert.equal(chooseLender(c, 'courier'), 'courier')
  assert.equal(chooseLender(c, 'fence', 'courier'), undefined)
  c = bank(c, result('anarch', true))
  c = bank(c, result('criminal', false))
  assert.equal(outpost(c, 'courier'), false)
  const second = result('shaper', true)
  assert.equal(bank(c, { ...second, heistAbandoned: true }), c)
  const developed = bank(c, second)
  assert.ok(validCollection(developed))
  assert.deepEqual(developed.crews?.courier, ['anarch', 'shaper'])
  assert.deepEqual(c.crews?.courier, ['anarch'])
  assert.ok(outpost(developed, 'courier'))
  assert.equal(chooseLender(developed, undefined, 'courier'), 'courier')
  const rich = { ...developed, favors: { ...developed.favors, fence: 0 as const } }
  assert.deepEqual(lenders(rich, 'fence'), ['courier', 'fence'])
  assert.equal(chooseLender(rich, 'fence'), 'fence')
  assert.equal(chooseLender(rich, 'fence', 'courier'), 'courier')
  assert.equal(chooseLender(rich, undefined, 'fence'), undefined)
  for (const crews of [{ courier: ['anarch', 'anarch'] }, { unknown: ['criminal'] },
    { courier: ['invalid'] }, { fence: ['criminal'] }, { courier: [] }]) {
    assert.equal(validCollection({ ...developed, crews }), false)
  }
})
