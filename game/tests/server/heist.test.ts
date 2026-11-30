import test from 'node:test'
import assert from 'node:assert/strict'
import { bank, emptyCollection, heistEdition, maxSecurity, nextHeist, offers } from '../../heist/model.ts'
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
    const plan = { edition: heistEdition, runner: 'shaper', corp: 'hb', signature: 'docklands_pass', security: 2, rule: 'subsidy', job: 'warehouse', attempt: 1 }
    await assert.rejects(start({ ...plan, edition: undefined }), /Reload Trace Seven/)
    const sideboard = ['alarm_clock', 'coalescence', 'coalescence', 'steelskin_scarring', 'gourmand', 'vrcation']
    await assert.rejects(start({ ...plan, sideboard }), /six cards/)
    await assert.rejects(start({ ...plan, corp: 'invalid' }), /heist Corp/)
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
    assert.deepEqual(Object.keys(warehouse.heist!.scouts!), ['hq'])
    store = matchStore(db)
    const request = { previous: id, reward: offers(warehouse.heist!)[0] }
    await assert.rejects(start(request, 'other'), /latest job/)
    await assert.rejects(start({ ...request, reward: 'swift' }), /Choose a reward/)
    await assert.rejects(start({ ...request, focus: 'conduit' }), /Refit/)
    await assert.rejects(start({ ...request, gear: ['unity', 'cleaver'] }), /before headquarters/)
    await assert.rejects(start({ ...request, runner: 'anarch' }), /Identities/)
    await assert.rejects(start({ ...request, sideboard: [...sideboard.slice(1), 'ghosttongue'] }), /six cards/)
    const { value: second } = await start({ ...request, sideboard })
    await assert.rejects(start(request), /latest job/)
    const lab = await store.get('matches', second)
    assert.equal(lab.heistSeed, warehouse.heistSeed)
    assert.deepEqual(lab.heist!.intel, warehouse.heist!.intel)
    assert.deepEqual(Object.keys(lab.heist!.dossier!), ['plan'])
    assert.deepEqual(lab.heist!.scouts, warehouse.heist!.scouts)
    assert.deepEqual(lab.heist!.loot, [request.reward])
    assert.ok((await store.head(lab)).frame.runner.runner.hand.some(c => c.id === request.reward))
    // Wait out the lab. Even a failed job advances to the gear choice.
    for (let i = 0; i < 150 && !lab.winner; i++) {
      const { frame } = await store.head(lab)
      const v = frame[frame.runner.decision]
      const action = v.actions.find(a => ['credit', 'end-turn', 'continue'].includes(a.kind)) ?? v.actions[0]
      await store.move(lab, v.side, action.key)
    }
    assert.equal(lab.reason, 'Lockdown')
    for (const gear of [undefined, ['unity'], ['unity', 'unity'], ['unity', 'swift'], ['unity', 'azimat'], ['cacophony', 'dreamnet']])
      await assert.rejects(start({ previous: second, gear }), /two different/)
    const { value: third } = await start({ previous: second, gear: ['cacophony', 'unity'] })
    const finale = await store.get('matches', third)
    assert.equal(finale.heist!.runner, 'shaper')
    assert.equal(finale.heist!.corp, 'hb')
    assert.deepEqual(finale.heist!.sideboard, sideboard)
    const openingView = (await store.head(finale)).frame.runner
    assert.ok(openingView.runner.hand.some(c => c.id === sideboard[0]))
    assert.equal(openingView.rig.find(c => c.id === 'coalescence')?.counters?.power, 2)
    assert.deepEqual(finale.heist!.gear, ['unity', 'cacophony'])
    assert.deepEqual(Object.keys(finale.heist!.dossier!), ['plan'])
    await store.move(finale, 'runner', 'concede')
    await assert.rejects(store.requestRewind(finale, 'runner', 0), /final/)
    const c = bank(emptyCollection, finale, request.reward)
    assert.deepEqual(c.unlocked, ['docklands_pass', 'wake_implant_v2a_jrj'])
    assert.equal(maxSecurity(c), 1)
    assert.equal(bank(c, finale, request.reward), c)
    assert.deepEqual(JSON.parse(serializeProfile({}, serializeProfile({ heist: c }))).heist, c)
    const { value: retry } = await start({ ...plan, signature: request.reward, security: 1, attempt: 2 })
    const opening = (await store.get('matches', retry)).heist!
    assert.ok(opening.bonusCard)
    assert.deepEqual(opening.loot, [])
    assert.deepEqual(opening.intel, [])
    const hq = nextHeist(nextHeist(opening))
    const won = bank(c, { heist: hq, winner: 'runner' })
    assert.equal(won.records?.['shaper/hb'], 1)
    assert.equal(won.clears[request.reward], 1)
    assert.equal(maxSecurity(won), 2)
  } finally { await db.end() }
})
