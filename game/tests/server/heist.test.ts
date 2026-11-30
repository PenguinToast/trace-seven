import test from 'node:test'
import assert from 'node:assert/strict'
import { bank, emptyCollection, maxSecurity, nextHeist, offers } from '../../heist/model.ts'
import { serializeProfile } from '../../server/accounts/profile.ts'
import { limits } from '../../server/limits.ts'
import { matchStore } from '../../server/matchStore.ts'
import { brief } from '../../server/model.ts'
import { startSolo } from '../../server/solo.ts'
import { openStorage } from '../../server/storage.ts'
import { testDB } from './testServer.ts'

test('Prep rewards survive a restart and a later loss, but cannot be taken twice or forged', async t => {
  const { url } = await testDB(t)
  const db = await openStorage(url)
  try {
    let store = matchStore(db)
    const start = (heist: object, owner = 'runner') => store.write(() =>
      startSolo(store, limits(db), { owner, name: owner, ready: true }, { heist }))
    const plan = { signature: 'jailbreak', security: 1, rule: 'subsidy', job: 'warehouse', attempt: 1 }
    const { value: id } = await start(plan)
    const warehouse = await store.get('matches', id)
    await assert.rejects(start(plan), /Finish your current heist/)
    await assert.rejects(start({ previous: id }), /cannot advance/)
    // Corp declines to rez. Use normal runs and resolve all accesses.
    for (let i = 0; i < 50 && !warehouse.winner; i++) {
      const { frame } = await store.head(warehouse)
      const v = frame[frame.runner.decision]
      const action = v.actions.find(a => a.kind === 'run' && a.server === v.heist!.targets[0])
        ?? v.actions.find(a => a.kind === 'continue') ?? v.actions.find(a => a.kind !== 'rez')!
      await store.move(warehouse, v.side, action.key)
    }
    assert.equal(warehouse.winner, 'runner')
    assert.equal(brief(warehouse, 'runner').shared, false)
    assert.ok(!JSON.stringify(brief(warehouse, 'runner')).includes(warehouse.heistSeed!))
    store = matchStore(db)
    const request = { previous: id, reward: offers(warehouse.heist!)[0] }
    await assert.rejects(start(request, 'other'), /latest job/)
    await assert.rejects(start({ ...request, reward: 'swift' }), /Choose a reward/)
    const { value: second } = await start(request)
    await assert.rejects(start(request), /latest job/)
    const lab = await store.get('matches', second)
    assert.equal(lab.heistSeed, warehouse.heistSeed)
    assert.deepEqual(lab.heist!.intel, warehouse.heist!.intel)
    assert.deepEqual(lab.heist!.loot, [request.reward])
    assert.ok((await store.head(lab)).frame.runner.runner.hand.some(c => c.id === request.reward))
    await store.move(lab, 'runner', 'concede')
    await assert.rejects(store.requestRewind(lab, 'runner', 0), /final/)
    const c = bank(emptyCollection, lab, request.reward)
    assert.deepEqual(c.unlocked, ['jailbreak', 'docklands_pass'])
    assert.equal(maxSecurity(c), 1)
    assert.equal(bank(c, lab, request.reward), c)
    assert.deepEqual(JSON.parse(serializeProfile({}, serializeProfile({ heist: c }))).heist, c)
    const { value: retry } = await start({ ...plan, signature: request.reward, attempt: 2 })
    const opening = (await store.get('matches', retry)).heist!
    assert.ok(opening.bonusCard)
    assert.deepEqual(opening.loot, [])
    assert.deepEqual(opening.intel, [])
    const hq = nextHeist(nextHeist(opening))
    const won = bank(c, { heist: hq, winner: 'runner' })
    assert.equal(won.clears.docklands_pass, 1)
    assert.equal(maxSecurity(won), 2)
  } finally { await db.end() }
})
