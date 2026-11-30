import assert from 'node:assert/strict'
import test from 'node:test'
import { contactIds, network, theftTarget } from '../../heist/contacts.ts'
import { poolFor, presets, validSideboard } from '../../heist/kits.ts'
import { bank, contacts, emptyCollection, nextHeist, offers, planHeist, raid, recruited, signatures, validCollection } from '../../heist/model.ts'
import { heistDeck } from '../../heist/rules.ts'
import { control } from '../../heist/systems.ts'

test('Invites replace only the job, preserve three distinct sites and never reroll loot or threats', () => {
  for (const contact of contactIds) for (let i = 2; i < 32; i++) {
    const job = network[contact].job
    const plain = planHeist('swift', 2, i)
    const invited = planHeist('swift', 2, i, job, contact)
    assert.deepEqual(invited.sites!.map(s => [s.system, s.loot]), plain.sites!.map(s => [s.system, s.loot]))
    assert.equal(new Set(invited.sites!.map(s => s.job)).size, 3)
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
    const h = planHeist('docklands_pass', 3, 7, job, id)
    const picked = offers(h)[0]
    const next = nextHeist({ ...h, bonus: true }, picked)
    const lost = { heist: next, winner: 'corp' as const, reason: 'Flatline' }
    const earned = bank(c, lost, c.unlocked.includes(picked) ? undefined : picked)
    assert.ok(validCollection(earned))
    assert.equal(earned.favors?.[id], 0)
    assert.equal(bank(earned, lost), earned)
    assert.ok(!poolFor(next).includes(card))
    const later = planHeist('docklands_pass', 3, 8, job, id, true)
    const slots = [card, ...presets(later).signature.slice(0, 5)]
    assert.ok(validSideboard(slots, later))
    assert.ok(!validSideboard(slots, planHeist('docklands_pass', 3, 8)))
    assert.equal(Object.values(heistDeck({ ...later, sideboard: slots }).cards).reduce((a, b) => a + b, 0), 30)
    const ready = nextHeist(nextHeist({ ...later, bonus: true }, offers(later)[0]))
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
    const finale = nextHeist(nextHeist({ ...h, bonus: true, payload }, picked))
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
  assert.equal(raid(planHeist('swift', 1, 6, 'warehouse'))!.system, 'probe')
  for (const runner of ['criminal', 'anarch', 'shaper'] as const) {
    const relay = { ...planHeist('swift', 1, 6, 'relay', 'dockworker'), runner }
    const { setup } = heistDeal(relay, 'matching-guards')
    const ice = (id: string) => setup.servers!.find(s => s.id === id)!.ice
    assert.deepEqual(ice('hq'), ice('archives'))
    assert.notDeepEqual(ice('hq'), ice('rd'))
    for (const id of ['courier', 'technician'] as const) {
      const map = { ...planHeist('swift', 1, 6, undefined, id), runner }
      const target = network[id].job
      const other = map.sites!.find(s => s.job !== target)!
      const h = nextHeist({ ...map, first: other.job, job: other.job }, other.loot, undefined, target)
      const hand = prepKit(h).hand
      assert.equal(hand.length, 5)
      assert.ok(hand.includes('mutual_favor') && hand.includes(other.loot))
      assert.ok(!hand.includes('sure_gamble'))
    }
  }
})
