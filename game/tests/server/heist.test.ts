import { assertFreshOffer } from './savedPosition.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { bank, emptyCollection, heistEdition, maxSecurity, nextHeist, offers, planHeist, validCollection } from '../../heist/model.ts'
import { corps, divisions, lineups } from '../../heist/plans.ts'
import { sideboardFor } from '../../heist/kits.ts'
import { mastery } from '../../heist/roster.ts'
import { heistDeck } from '../../heist/rules.ts'
import { report } from '../../heist/setup.ts'
import { restorePlayback } from '../../engine/playback.ts'
import { currentGames, matchErrors, playbackVersion } from '../../protocol.ts'
import { matchStats } from '../../ui/table/matchStats.ts'
import { serializeProfile } from '../../server/accounts/profile.ts'
import { readStored, archiveStep, readArchiveBase } from '../../server/boardStorage.ts'
import { limits } from '../../server/limits.ts'
import { matchStore, type MatchStore } from '../../server/matchStore.ts'
import { brief, type Match } from '../../server/model.ts'
import { sweepReplays } from '../../server/replayRetention.ts'
import { startSolo } from '../../server/solo.ts'
import { openStorage } from '../../server/storage.ts'
import { localServer, session, testDB } from './testServer.ts'

async function clearCentralRaid(store: MatchStore, raid: Match) {
  // Corp declines to rez. Use normal runs and resolve all accesses.
  for (let i = 0; i < 50 && !raid.winner; i++) {
    const { frame } = await store.head(raid)
    const v = frame[frame.runner.decision]
    const action = v.actions.find(a => a.kind === 'run' && a.server === v.heist!.targets[0])
      ?? v.actions.find(a => a.kind === 'continue') ?? v.actions.find(a => a.kind !== 'rez')!
    await store.move(raid, v.side, action.key)
  }
  assert.equal(raid.winner, 'runner')
}

test('Prep rewards survive a restart and a later loss, but cannot be taken twice or forged', async t => {
  const { url } = await testDB(t)
  const db = await openStorage(url)
  try {
    let store = matchStore(db)
    const start = (heist: object, owner = 'runner') => store.write(() =>
      startSolo(store, limits(db), { owner, name: owner, ready: true }, { heist }))
    const plan = { edition: heistEdition, runner: 'criminal', signature: 'docklands_pass', security: 1, rule: 'subsidy', job: 'warehouse', attempt: 1 }
    for (const runner of ['shaper', 'anarch', 'sable'])
      await assert.rejects(start({ ...plan, runner }), /Zahya/)
    await assert.rejects(start({ ...plan, edition: undefined }), /Reload Trace Seven/)
    await assert.rejects(start({ ...plan, lead: 'swift' }), /starting signature leads/)
    const sideboard = ['bravado', 'tailgate', 'tread_lightly', 'tread_lightly', 'vrcation', 'vrcation']
    await assert.rejects(start({ ...plan, sideboard }), /six cards/)
    await assert.rejects(start({ ...plan, corp: 'hb' }), /Corp is drawn/)
    await assert.rejects(start({ ...plan, division: 'au' }), /Corp identity is drawn/)
    await assert.rejects(start({ ...plan, kitCount: 5 }), /come from your collection/)
    await assert.rejects(start({ ...plan, guests: ['loup'] }), /come from your collection/)
    await assert.rejects(start({ ...plan, signature: 'swift' }), /signature from your collection/)
    await assert.rejects(start({ ...plan, sideboard: ['tailgate', 'tailgate', 'tailgate', 'tread_lightly', 'vrcation', 'vrcation'] }), /six cards/)
    const { value: id } = await start(plan)
    const warehouse = await store.get('matches', id)
    const faction = warehouse.heist!.corp!
    assert.ok(Object.hasOwn(corps, faction))
    assert.equal(warehouse.heist!.division, faction)
    assert.equal(warehouse.seats.corp.deck!.identity, corps[faction].identity)
    await assert.rejects(start(plan), /Finish your current heist/)
    await assert.rejects(start({ previous: id }), /cannot advance/)
    await clearCentralRaid(store, warehouse)
    assert.equal(brief(warehouse, 'runner').shared, false)
    assert.equal(brief(warehouse, 'runner').heistReveal, undefined)
    assert.ok(!JSON.stringify(brief(warehouse, 'runner')).includes(warehouse.heistSeed!))
    assert.deepEqual(Object.keys(warehouse.heist!.scouts!), ['hq'])
    store = matchStore(db)
    const request = { previous: id, job: 'lab', reward: offers(warehouse.heist!)[0] }
    await assert.rejects(start(request, 'other'), /latest job/)
    await assert.rejects(start({ ...request, reward: 'conduit' }), /Choose a reward/)
    for (const job of ['warehouse', 'relay', 'exchange', 'hq', undefined])
      await assert.rejects(start({ ...request, job }), /reachable site/)
    await assert.rejects(start({ ...request, focus: 'conduit' }), /Refit/)
    await assert.rejects(start({ ...request, signature: request.reward }), /signature stays fixed/)
    for (const lead of ['conduit', 'bravado', 'missing', ['swift'], null])
      await assert.rejects(start({ ...request, lead }), /kit recovered/)
    await assert.rejects(start({ ...request, gear: ['unity', 'cleaver'] }), /before headquarters/)
    await assert.rejects(start({ ...request, runner: 'anarch' }), /Identities/)
    await assert.rejects(start({ ...request, corp: 'weyland' }), /Identities/)
    await assert.rejects(start({ ...request, division: 'thule' }), /Corp identity is drawn/)
    await assert.rejects(start({ ...request, contact: 'dockworker' }), /contact/)
    await assert.rejects(start({ ...request, sideboard: [...sideboard.slice(1), 'ghosttongue'] }), /six cards/)
    const { value: second } = await start({ ...request, sideboard, lead: request.reward })
    await assert.rejects(start(request), /latest job/)
    let lab = await store.get('matches', second)
    assert.equal(lab.heistSeed, warehouse.heistSeed)
    assert.equal(lab.heist!.corp, faction)
    assert.equal(lab.heist!.division, warehouse.heist!.division)
    assert.deepEqual(lab.heist!.intel, warehouse.heist!.intel)
    assert.deepEqual(Object.keys(lab.heist!.dossier!), ['plan'])
    assert.deepEqual(lab.heist!.scouts, warehouse.heist!.scouts)
    assert.deepEqual(lab.heist!.loot, [request.reward])
    assert.ok(heistDeck(lab.heist!).cards[request.reward] >= 2)
    const offered = (await store.head(lab)).frame.runner
    assert.equal(lab.heist!.signature, plan.signature)
    assert.equal(lab.heist!.lead, request.reward)
    assert.deepEqual(offered.runner.hand.slice(0, 2).map(c => c.id), [request.reward, sideboardFor(lab.heist!)[0]])
    await store.move(lab, 'runner', offered.actions.find(a => a.kind === 'mulligan')!.key)
    const redrawn = (await store.head(lab)).frame.runner
    assert.deepEqual(redrawn.runner.hand.slice(0, 2), offered.runner.hand.slice(0, 2))
    store = matchStore(db)
    lab = await store.get('matches', second)
    const restoredGrip = (await store.head(lab)).frame.runner
    assert.deepEqual(restoredGrip.runner.hand, redrawn.runner.hand)
    assert.equal(restoredGrip.phase, 'action')
    assert.ok(!restoredGrip.actions.some(a => a.kind === 'mulligan'))
    // Recover mid-raid after the first R&D breach. The agenda, earned
    // intel and progress must survive without an exit prompt or a new clock.
    let restored = false
    for (let i = 0; i < 300 && !lab.winner; i++) {
      const { frame } = await store.head(lab)
      const v = frame[frame.runner.decision]
      assert.ok(!v.actions.some(a => a.mode === 'push' || a.mode === 'extract'))
      const action = v.actions.find(a => a.kind === 'run' && v.turn >= 5 && a.server === 'rd' && v.heist!.targets.includes('rd'))
        ?? v.actions.find(a => ['credit', 'end-turn', 'continue'].includes(a.kind))
        ?? v.actions.find(a => a.kind !== 'rez')!
      await store.move(lab, v.side, action.key)
      if (!restored && (await store.head(lab)).frame.runner.heist!.progress === 1) {
        store = matchStore(db)
        lab = await store.get('matches', second)
        const restoredView = (await store.head(lab)).frame.runner
        assert.equal(restoredView.heist!.progress, 1)
        assert.equal(restoredView.heist!.systemTarget?.status, 'installed')
        assert.equal(restoredView.heist!.pushDeadline, undefined)
        restored = true
      }
    }
    assert.equal(restored, true)
    assert.equal(lab.reason, 'Job complete')
    const intoRelay = { previous: second, reward: offers(lab.heist!)[0], job: 'relay' }
    for (const job of [undefined, 'warehouse', 'lab', 'evidence', 'hq'])
      await assert.rejects(start({ ...intoRelay, job }), /reachable site/)
    await assert.rejects(start({ ...intoRelay, gear: ['dreamnet', 'sang_kancil'] }), /before headquarters/)
    const { value: third } = await start(intoRelay)
    store = matchStore(db)
    const relay = await store.get('matches', third)
    assert.equal(relay.heistSeed, warehouse.heistSeed)
    assert.equal(relay.heist!.job, 'relay')
    assert.equal(relay.heist!.stage, 3)
    assert.deepEqual(relay.heist!.loot, [request.reward, intoRelay.reward])
    assert.equal(relay.heist!.gear, undefined)
    assert.deepEqual(relay.heist!.sideboard, sideboard)
    assert.equal(relay.heist!.lead, request.reward)
    assert.deepEqual((await store.head(relay)).frame.runner.runner.hand.slice(0, 2).map(c => c.id), [request.reward, sideboard[0]])
    assert.deepEqual(Object.keys(relay.heist!.dossier!).sort(), ['ice', 'plan'])
    assert.equal(brief(relay, 'runner').heistReveal, undefined)
    await clearCentralRaid(store, relay)
    const toHQ = { previous: third, reward: offers(relay.heist!)[0] }
    await assert.rejects(start({ ...toHQ, job: 'evidence', gear: ['dreamnet', 'sang_kancil'] }), /fixed destination/)
    for (const gear of [undefined, ['unity'], ['unity', 'unity'], ['orca', 'echelon'], ['echelon', 'dreamnet'], ['unity', 'cacophony'], ['unity', 'num'], ['unity', 'swift'], ['unity', 'azimat'], ['cacophony', 'dreamnet']])
      await assert.rejects(start({ ...toHQ, gear }), /two different/)
    await assert.rejects(start({ ...toHQ, gear: ['dreamnet', 'sang_kancil'], lead: 'pichacao' }), /kit recovered/)
    const { value: fourth } = await start({ ...toHQ, gear: ['dreamnet', 'sang_kancil'], lead: intoRelay.reward })
    store = matchStore(db)
    const finale = await store.get('matches', fourth)
    assert.equal(finale.heist!.stage, 4)
    assert.equal(finale.heist!.job, 'hq')
    assert.deepEqual(finale.heist!.loot, [request.reward, intoRelay.reward, toHQ.reward])
    for (const card of finale.heist!.loot) assert.ok(heistDeck(finale.heist!).cards[card] >= 2)
    assert.deepEqual(finale.heist!.sites!.filter(s => !s.result).map(s => s.job), ['evidence', 'exchange'])
    assert.equal(finale.heist!.runner, 'criminal')
    assert.equal(finale.heist!.corp, faction)
    assert.equal(finale.heist!.division, warehouse.heist!.division)
    assert.deepEqual(finale.heist!.sideboard, sideboard)
    const openingView = (await store.head(finale)).frame.runner
    assert.equal(finale.heist!.signature, plan.signature)
    assert.equal(finale.heist!.lead, intoRelay.reward)
    assert.deepEqual(openingView.runner.hand.slice(0, 2).map(c => c.id), [intoRelay.reward, sideboard[0]])
    assert.equal(openingView.rig.length, 2)
    assert.deepEqual(finale.heist!.gear, ['sang_kancil', 'dreamnet'])
    assert.ok(openingView.rig.some(card => card.id === 'sang_kancil'))
    assert.deepEqual(Object.keys(finale.heist!.dossier!).sort(), ['ice', 'plan'])
    assert.equal(openingView.heist!.pushDeadline, undefined)
    assert.equal(brief(finale, 'runner').heistReveal, undefined)
    await store.move(finale, 'runner', 'concede')
    const result = brief(finale, 'runner')
    assert.ok(result.heistReveal?.ice)
    assert.equal(result.heistReveal.plan, result.heist!.dossier!.plan)
    assert.equal(result.heist!.dossier!.ice, result.heistReveal.ice)
    assert.ok(!JSON.stringify(result).includes(finale.heistSeed!))
    await assert.rejects(store.requestRewind(finale, 'runner', 0), /final/)
    const c = bank(emptyCollection, finale, request.reward)
    assert.deepEqual(c.opposition, { [faction]: 0 })
    assert.deepEqual(c.unlocked, ['docklands_pass', 'swift'])
    assert.equal(maxSecurity(c), 1)
    assert.equal(bank(c, finale, request.reward), c)
    assert.deepEqual(JSON.parse(serializeProfile({}, serializeProfile({ heist: c }))).heist, c)
    const invitation = { ...plan, job: planHeist(request.reward, 1, c).job, signature: request.reward, security: 1, attempt: 2, contact: 'dockworker', collection: c }
    await assert.rejects(start(invitation), /unlocked contact/)
    const available = { ...c, unlocked: [...c.unlocked, 'wake_implant_v2a_jrj'] }
    const support = ['bravado', 'concerto', 'concerto', 'vrcation', 'vrcation']
    const permanent = ['maintenance_access', ...support]
    const open = { ...invitation, contact: undefined, collection: available, sideboard: permanent }
    await assert.rejects(start({ ...open, collection: c }), /six cards/)
    await assert.rejects(start({ ...open, collection: undefined, suppliers: ['dockworker'] }), /come from your collection/)
    const { value: openId } = await start(open, 'open-route')
    const stocked = await store.get('matches', openId)
    assert.deepEqual(stocked.heist!.suppliers, ['dockworker'])
    assert.equal(stocked.heist!.kitCount, 3)
    assert.equal(stocked.heist!.lender, undefined)
    assert.equal((await store.head(stocked)).frame.runner.runner.hand[1].id, 'maintenance_access')
    const loan = ['pennyshaver', ...support]
    await assert.rejects(start({ ...invitation, collection: available, sideboard: loan }), /six cards/)
    const rider = { ...available, unlocked: [...available.unlocked, 'jeitinho'],
      favors: { dockworker: 0, courier: 0 }, crews: { courier: ['criminal'] } }
    await assert.rejects(start({ ...invitation, collection: rider, lender: 'courier' }), /outpost/)
    const linked = { ...rider, crews: { courier: ['criminal', 'anarch'] } }
    assert.ok(validCollection(linked))
    await assert.rejects(start({ ...invitation, collection: linked, lender: 'courier', sideboard: loan }), /six cards/)
    const { value: retry } = await start({ ...invitation, collection: linked, lender: 'courier',
      sideboard: ['virtuoso', ...loan.slice(1)] })

    const opening = (await store.get('matches', retry)).heist!
    assert.notEqual(opening.corp, faction)
    assert.equal(opening.lender, 'courier')
    assert.equal(opening.sideboard?.[0], 'virtuoso')
    assert.equal(opening.sites!.find(s => s.job === 'relay')?.contract, 'dockworker')
    const preview = planHeist(request.reward, 1, linked, undefined, 'dockworker')
    assert.deepEqual(opening.sites, preview.sites)
    assert.equal(opening.sites!.length, 6)
    assert.ok(opening.sites!.every(site => !site.result))
    assert.deepEqual(opening.loot, [])
    assert.deepEqual(opening.intel, [])
    const hq = nextHeist(nextHeist(nextHeist(opening)))
    const won = bank(c, { heist: hq, winner: 'runner' })
    assert.equal(won.records?.['criminal/' + opening.corp], 1)
    assert.equal(won.clears[request.reward], 1)
    assert.equal(maxSecurity(won), 2)
  } finally { await db.end() }
})

test('The server remembers the reachable lines after a reload in each district', async t => {
  const { url } = await testDB(t)
  const db = await openStorage(url)
  try {
    // Every example takes Warehouse second. Test both ways into it on
    // the same Underway map. Only the through line fixes the last stop.
    for (const [attempt, entry, blockedMiddle, blockedLast, destination] of [
      [17, 'relay', 'vault', 'vault', 'exchange'],
      [8, 'relay', 'exchange', 'switchyard', 'lab'],
      [8, 'switchyard', 'lab', 'lab', 'evidence'],
      [132, 'relay', 'evidence', 'vault', 'exchange'],
      [42, 'relay', 'sluice', 'lab', 'sluice'],
    ] as const) {
      const owner = entry + attempt
      let store = matchStore(db)
      const start = (heist: object) => store.write(() =>
        startSolo(store, limits(db), { owner, name: 'Runner', ready: true }, { heist }))
      const plan = { edition: heistEdition, signature: 'docklands_pass', security: 1, attempt }
      await assert.rejects(start({ ...plan, job: 'warehouse' }), /current route/)
      const { value: first } = await start({ ...plan, job: entry })
      const opening = await store.get('matches', first)
      assert.equal(offers(opening.heist!).length, 1)
      await clearCentralRaid(store, opening)
      store = matchStore(db)
      const choices = offers(opening.heist!)
      assert.equal(choices.length, 2)
      assert.deepEqual(offers((await store.get('matches', first)).heist!), choices)
      const second = { previous: first, reward: choices[1], lead: choices[1] }
      const forged = Object.values(mastery).find(id => id !== choices[1])
      await assert.rejects(start({ ...second, job: 'warehouse', reward: forged }), /Choose a reward/)
      await assert.rejects(start({ ...second, job: 'warehouse', lead: choices[0] }), /kit recovered/)
      await assert.rejects(start({ ...second, job: blockedMiddle }), /reachable site/)
      const { value: id } = await start({ ...second, job: 'warehouse' })
      const warehouse = await store.get('matches', id)
      assert.deepEqual(warehouse.heist!.loot, [choices[1]])
      assert.equal(warehouse.heist!.sites!.find(s => s.job === entry)!.loot, choices[1])
      assert.equal((await store.head(warehouse)).frame.runner.runner.hand[0].id, choices[1])
      await clearCentralRaid(store, warehouse)
      assert(!offers(warehouse.heist!).includes(choices[1]))
      store = matchStore(db)
      const last = { previous: id, reward: offers(warehouse.heist!)[0] }
      await assert.rejects(start({ ...last, job: blockedLast }), /reachable site/)
      const { value: third } = await start({ ...last, job: destination })
      assert.equal((await store.get('matches', third)).heist!.job, destination)
    }
  } finally { await db.end() }
})

test('a live Heist can return to the position after a draw but cannot rewind across it or reopen a finished raid', async t => {
  const { peer, restart } = await localServer(t)
  let runner = await peer('a')
  const heist = { edition: heistEdition, signature: 'docklands_pass', security: 1, job: 'warehouse', attempt: 1 }
  const match = await runner.send('solo', { heist })
  const { watch, stamp, move, history } = session(match)
  await move(runner, 'keep')
  const before = await watch(runner)
  assert.equal(before.opponentDecklist, undefined)
  await move(runner, 'draw')
  const drawn = await watch(runner)
  assert.equal(drawn.view.runner.hand.length, before.view.runner.hand.length + 1)
  assert.equal(drawn.undo, false)
  await move(runner, 'credit')
  await move(runner, 'credit')
  await restart()
  runner = await peer('a')
  const live = await watch(runner)
  assert.deepEqual((await history(runner)).filter(p => p.free).map(p => p.rev), [drawn.step, drawn.step! + 1])
  const rewind = (to: number) => runner.send('rewind', { ...stamp(live), to })
  await assert.rejects(rewind(before.step!), /reveal/)
  await rewind(drawn.step!)
  const back = await watch(runner)
  assertFreshOffer(back.view, drawn.view)
  assert.equal(back.undo, false)
  assert.equal(back.rewind, undefined)
  assert.deepEqual(back.brief.heist, live.brief.heist)
  await assert.rejects(move(runner, 'undo'), /locked/)
  await move(runner, 'concede')
  const result = await watch(runner)
  await assert.rejects(runner.send('rewind', { ...stamp(result), to: drawn.step }), /final/)
  assert.deepEqual(await watch(runner), result)
})

test('Only the owner can end a heist with incompatible earlier rules and keep the recording and loot', async t => {
  const { db, peer } = await localServer(t)
  const owner = await peer('a'), other = await peer('b')
  const plan = { edition: heistEdition, signature: 'docklands_pass', security: 1, job: 'warehouse', attempt: 1 }
  const store = matchStore(db)
  const first = await store.get('matches', await owner.send('solo', { heist: plan }))
  await clearCentralRaid(store, first)
  const reward = offers(first.heist!)[0]
  const match = await owner.send('solo', { heist: { previous: first.id, job: 'lab', reward, lead: reward } })
  assert.equal((await store.get('matches', match)).heist!.lead, reward)
  const game = session(match)
  await game.move(owner, 'keep')
  await game.move(owner, 'credit')
  const old = await store.get('matches', match)
  const steps = async () => (await db.query('SELECT * FROM steps WHERE id=$1 ORDER BY rev', [match])).rows
  // An old raid with an unsupported effect is still watchable, but has
  // no playable continuation. Changing today's setup cannot simulate this.
  const latest = (await steps()).at(-1)
  const base = await readArchiveBase(db, match, latest.parent)
  const saved = readStored(latest.frame)
  const { frame } = await store.head(old)
  const retired = archiveStep({ frame, build: 'earlier-engine' }, saved.playback, old.head, base)
  await db.query('UPDATE steps SET frame=$3 WHERE id=$1 AND rev=$2', [match, old.head, retired.bytes])
  const before = await steps()
  old.version = 'earlier-engine'
  await store.save(old)

  const paused = await game.watch(owner)
  assert.match(paused.botError!, /earlier rules.*Concede/)
  const concede = { ...game.stamp(paused), key: 'concede' }
  await assert.rejects(other.send('move', concede), /unavailable/)
  await assert.rejects(game.move(owner, 'credit'), /earlier rules/)
  assert.deepEqual(await steps(), before)
  await owner.send('move', concede)
  await assert.rejects(owner.send('move', concede))
  const finished = await game.watch(owner)
  assert.equal(finished.view.winner, 'corp')
  assert.equal(finished.view.reason, 'Concession')
  assert.equal(finished.undo, false)
  assert.equal(finished.botError, undefined)
  const after = await steps()
  assert.deepEqual(after.slice(0, -1), before)
  for (const row of after) {
    const stored = readStored(row.frame)
    assert.ok('delta' in stored && !('frame' in stored) && !('menu' in stored))
  }
  const tape = await owner.send('replay', { match, perspective: 'runner' })
  assert.equal(tape.version, old.version)
  assert.equal(tape.decisions.at(-1), 'runner · Concede')
  assert.equal(tape.views.at(-1).reason, 'Concession')
  const stats = matchStats(restorePlayback(await owner.send('replay',
    { match, perspective: 'runner', formatVersion: playbackVersion, stats: true })))!
  assert.equal(stats.runner.basicCredit, 1)
  assert.equal(stats.runs, 0)
  await assert.rejects(owner.send('replay', { match, perspective: 'omni' }), /share/)
  assert(bank(emptyCollection, finished.brief, reward).unlocked.includes(reward))
  const retry = await owner.send('solo', { heist: { ...plan, attempt: 2, job: 'lab' } })
  const compatible = await store.get('matches', retry)
  await store.save({ ...compatible, version: old.version })
  await session(retry).move(owner, 'concede')
  assert.equal((await store.get('matches', retry)).version, compatible.version)
})

test('Abandon follows play on the current raid and allows a fresh deal at the same attempt', async t => {
  const { db, peer } = await localServer(t)
  const owner = await peer('a'), other = await peer('b')
  const plan = { edition: heistEdition, signature: 'docklands_pass', security: 1, job: 'warehouse', attempt: 1 }
  const store = matchStore(db)
  const first = await store.get('matches', await owner.send('solo', { heist: plan }))
  await clearCentralRaid(store, first)
  const raid = { previous: first.id, reward: offers(first.heist!)[0], job: 'lab' }
  const lab = await owner.send('solo', { heist: raid })
  const game = session(lab)
  const reviewed = game.stamp(await game.watch(owner))
  await game.move(owner, 'keep')
  await game.move(owner, 'credit')
  const live = game.stamp(await game.watch(owner))
  assert.ok(live.revision > reviewed.revision)
  for (const revision of [undefined, '0', -1, 0.5, live.revision + 1])
    await assert.rejects(owner.send('abandonHeist', { ...reviewed, revision }), /board changed/)
  await assert.rejects(owner.send('abandonHeist', { ...reviewed, branch: live.branch + 1 }), /board changed/)
  await assert.rejects(other.send('abandonHeist', reviewed), /current heist/)
  await owner.send('abandonHeist', reviewed)
  const after = (await game.watch(owner)).brief
  assert.equal(after.revision, live.revision + 1)
  assert.equal(after.heistAbandoned, true)
  assert.equal(after.winner, 'corp')
  await assert.rejects(owner.send('abandonHeist', reviewed), /already ended/)
  assert.equal(bank(emptyCollection, after, raid.reward), emptyCollection)
  const results = await store.archive.page(first.seats.runner.owner, 'abandoned', 0, 0, true)
  assert.deepEqual(results.games.map(g => g.id), [lab])
  await assert.rejects(owner.send('solo', { heist: { previous: lab } }), /cannot advance/)
  const retry = await owner.send('solo', { heist: plan })
  const fresh = await store.get('matches', retry)
  assert.notEqual(fresh.heistSeed, first.heistSeed)
  assert.notEqual(fresh.heist!.corp, first.heist!.corp)
  assert.equal(fresh.heist!.attempt, 1)
  assert.equal(fresh.heist!.stage, 1)
  assert.deepEqual(fresh.heist!.loot, [])
  assert.deepEqual(fresh.heist!.intel, [])
  assert.equal(fresh.heistAbandoned, undefined)
  await assert.rejects(owner.send('abandonHeist', live), /current heist/)
  assert.equal((await store.get('matches', retry)).winner, undefined)
})

test('Expiring a later Heist raid retires the attempt without reopening its completed prep or awarding a loss', async t => {
  const { db, peer } = await localServer(t)
  const owner = await peer('a')
  const plan = { edition: heistEdition, signature: 'docklands_pass', security: 1, job: 'warehouse', attempt: 1 }
  const store = matchStore(db)
  const first = await store.get('matches', await owner.send('solo', { heist: plan }))
  await clearCentralRaid(store, first)
  const player = first.seats.runner.owner
  const raid = { previous: first.id, reward: offers(first.heist!)[0], job: 'lab' }
  const start = Date.now()
  const lab = await store.get('matches', await owner.send('solo', { heist: raid }))
  const lifetime = 30 * 86400000
  assert.ok(lab.openExpiresAt! >= start + lifetime && lab.openExpiresAt! <= Date.now() + lifetime)
  const game = session(lab.id)
  const stamp = game.stamp(await game.watch(owner))
  assert.equal((await store.archive.lobbyGames(player))[0].id, lab.id)
  await store.save({ ...lab, openExpiresAt: Date.now() })

  // A stale tab and the Safehouse must agree before and after recording cleanup.
  async function retired() {
    const latest = (await store.archive.lobbyGames(player)).find(g => g.heist)!
    assert.equal(latest.id, lab.id)
    assert.equal(latest.heistAbandoned, true)
    assert.equal(latest.winner, undefined)
    assert.equal(bank(emptyCollection, latest, raid.reward), emptyCollection)
    assert.deepEqual(await owner.send('openMatches'), [])
    const history = await store.archive.page(player, '', 0, 0, false)
    assert.deepEqual(history.counts, [2, 0, 1, 1])
    assert.deepEqual(history.games.map(g => g.id), [lab.id, first.id])
    const [expired, prep] = history.games
    assert.equal(expired.winner, undefined)
    assert.equal(prep.winner, 'runner')
    assert.equal(prep.heistAbandoned, undefined)
    // Reviewing the win prepends it to the browser cache. Its older deal
    // must not displace the marker for the expired second raid.
    assert.deepEqual(currentGames([prep, latest]), [prep, latest])
    assert.equal((await session(first.id).watch(owner)).view.winner, 'runner')
    await assert.rejects(game.watch(owner), { message: matchErrors.expired })
    await assert.rejects(owner.send('move', { ...stamp, key: 'concede' }), { message: matchErrors.expired })
    await assert.rejects(owner.send('abandonHeist', stamp), /expired|unavailable/)
    await assert.rejects(owner.send('solo', { heist: raid }), /latest job/)
  }
  await retired()
  await store.write(() => sweepReplays(db))
  await retired()
  const saved: Match = JSON.parse((await db.query('SELECT data FROM matches WHERE id=$1', [lab.id])).rows[0].data)
  assert.equal(saved.heistSeed, undefined)
  assert.equal(saved.winner, undefined)
  assert.equal((await db.query('SELECT id FROM steps WHERE id=$1', [lab.id])).rowCount, 0)
  const retry = await store.get('matches', await owner.send('solo', { heist: plan }))
  assert.notEqual(retry.heistSeed, first.heistSeed)
  assert.equal(retry.heist!.attempt, 1)
  assert.equal(retry.heist!.stage, 1)
  assert.deepEqual(retry.heist!.loot, [])
  assert.deepEqual(retry.heist!.intel, [])
})

test('A completed Heist prep can still advance after its replay expires', async t => {
  const { db, peer } = await localServer(t)
  const owner = await peer('a')
  const store = matchStore(db)
  const plan = { edition: heistEdition, signature: 'docklands_pass', security: 1, job: 'warehouse', attempt: 1 }
  const first = await store.get('matches', await owner.send('solo', { heist: plan }))
  await clearCentralRaid(store, first)
  assert.equal(first.openExpiresAt, undefined)
  await store.write(() => sweepReplays(db, '', first.replayExpiresAt!))
  assert.equal((await store.get('matches', first.id)).replayExpired, true)
  const raid = { previous: first.id, reward: offers(first.heist!)[0], job: 'lab' }
  const lab = await store.get('matches', await owner.send('solo', { heist: raid }))
  assert.equal(lab.heistSeed, first.heistSeed)
  assert.deepEqual(lab.heist!.loot, [raid.reward])
  assert.equal(lab.heist!.stage, 2)
})

test('Abandon between jobs preserves the completed raid and blocks late continuation', async t => {
  const { db, peer } = await localServer(t)
  const owner = await peer('a')
  const plan = { edition: heistEdition, signature: 'docklands_pass', security: 1, job: 'warehouse', attempt: 1 }
  const store = matchStore(db)
  const raid = await store.get('matches', await owner.send('solo', { heist: plan }))
  await clearCentralRaid(store, raid)
  // Earlier board on a faster server clock. A retry must still become
  // the most recent job even though its stage and attempt are identical.
  raid.at = Date.now() + 5000
  await store.save(raid)
  const game = session(raid.id)
  const finished = await game.watch(owner)
  const stamp = game.stamp(finished)
  await owner.send('abandonHeist', stamp)
  const abandoned = await game.watch(owner)
  assert.equal(abandoned.brief.heistAbandoned, true)
  assert.equal(abandoned.brief.winner, 'runner')
  assert.equal(abandoned.brief.revision, finished.brief.revision)
  assert.deepEqual(abandoned.view, finished.view)
  await assert.rejects(owner.send('abandonHeist', stamp), /already ended/)
  await assert.rejects(owner.send('solo', { heist: {
    previous: raid.id, reward: offers(raid.heist!)[0], job: 'lab',
  } }), /cannot advance/)
  const retry = await owner.send('solo', { heist: plan })
  assert.ok((await store.get('matches', retry)).at > raid.at)
  await session(retry).move(owner, 'concede')
  const done = await session(retry).watch(owner)
  await assert.rejects(owner.send('abandonHeist', session(retry).stamp(done)), /already ended/)
  await assert.rejects(owner.send('solo', { heist: plan }), /Finish your current heist/)
})

test('Starts require a recruited Runner and a shared or earned in-faction kit', async t => {
  const { url } = await testDB(t)
  const db = await openStorage(url)
  try {
    const store = matchStore(db)
    const attempt = 5
    const collection = { ...emptyCollection, attempts: attempt - 1, raids: { criminal: 4 },
      opposition: { jinteki: 1, nbn: 0, weyland: 0, hb: 1 },
      records: { 'criminal/hb': 1, 'criminal/jinteki': 1 } }
    const launch = (runner: string, signature: string) => store.write(() => startSolo(store, limits(db),
      { owner: 'planner', name: 'planner', ready: true }, { heist: {
        edition: heistEdition, attempt, security: 1, runner, collection, signature, job: planHeist(signature, 1, attempt).job,
      } }))
    await assert.rejects(launch('mercury', 'docklands_pass'), /Recruit this Runner/)
    await assert.rejects(launch('loup', 'pan_weave'), /this faction/)
    await assert.rejects(launch('sable', 'masterwork_v37'), /this faction/)
    const { value } = await launch('sable', 'pan_weave')
    const match = await store.get('matches', value)
    assert.equal(match.heist!.runner, 'sable')
    assert.equal(match.heist!.signature, 'pan_weave')
    assert.equal(match.seats.runner.deck!.identity, 'nyusha_sable_sintashta_symphonic_prodigy')
    const { corp, division } = match.heist!
    assert.ok(corp && division && lineups[corp].includes(division) && division !== corp)
    assert.equal(match.seats.corp.deck!.identity, divisions[division].identity)
    assert.equal(brief(match, 'runner').heist!.division, division)
    assert.equal(brief(match, 'runner').heist!.dossier, undefined)
    // This seed selects the plan shared by the two newer identities in
    // each faction. The original identity cannot draw it.
    const heist = nextHeist(nextHeist(nextHeist(match.heist!)))
    const final = { ...match, heist, heistSeed: 'division' }
    assert.equal(brief(final, 'runner').heistReveal, undefined)
    assert.deepEqual(brief({ ...final, winner: 'corp' }, 'runner').heistReveal,
      report(heist, final.heistSeed, ['hq', 'rd']).dossier)
  } finally {
    await db.end()
  }
})
