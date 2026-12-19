import { assertFreshOffer } from './savedPosition.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { localServer, peerSeat, session } from './testServer.ts'
import { decks } from '../../catalog.ts'
import { library } from '../../lists.ts'
import { getChapter } from '../../story/index.ts'
import { legacyAdaptiveLevel, campaignId, movePrefix, playbackVersion, retiredChapter, rival, type Snapshot } from '../../protocol.ts'
import { restorePlayback } from '../../engine/playback.ts'
import { matchStats } from '../../ui/table/matchStats.ts'

function assertRewoundLesson(actual: Snapshot, previous: Snapshot) {
  assertFreshOffer(actual.view, previous.view)
  const remap = (key: string) => {
    const index = previous.view.actions.findIndex(a => a.key === key)
    return index < 0 ? key : actual.view.actions[index].key
  }
  const expected = structuredClone(previous.instruction!)
  expected.key = remap(expected.key)
  if (expected.alternatives) expected.alternatives = expected.alternatives.map(remap)
  assert.deepEqual(actual.instruction, expected)
}

function withHandClosed({ view }: Snapshot) {
  const other = rival(view.side)
  const hand = view[other].hand.map((_, i) => ({ uid: 'hidden-' + i }))
  return { ...view, [other]: { ...view[other], hand } }
}

// Bot moves advance the revision, including the opening mulligan.
async function afterBot(watch: () => Promise<Snapshot>) {
  for (let i = 0; i < 160; i++) {
    const state = await watch()
    assert.equal(state.botError, undefined)
    if (state.brief.winner || state.view.decision === state.brief.side) return state
    assert.equal(state.instruction, undefined) // Never expose the bot's planned action.
    await new Promise((resolve) => setTimeout(resolve, 25))
  }
  throw Error('Bot did not pass control to the player')
}

test(
  'chapter archives and practice rematches retain the original branches',
  { timeout: 20000 },
  async (t) => {
    const { peer, restart, db } = await localServer(t)
    let a = await peer('a')
    const flags = { contact: 'beto', route: 'conduit', custody: 'decoy', body: 'clinic', tape: 'commission' }
    const cardAnimations = { hedge_fund: 'Bull market' }
    const pinned = { hedge_fund: '01110' }
    await db.query("INSERT INTO player_rewards VALUES ($1,'bull_run')", [peerSeat('a').owner])
    const match = await a.send('solo', { side: 'corp', chapter: 10, runId: 'campaign', flags, level: 1, cardBack: 'Koi',
      cardAnimations, printings: { ...pinned, sure_gamble: '01050' } })
    await session(match).move(a, 'concede')
    await restart()
    a = await peer('a')
    const archived = (await session(match).watch(a)).brief
    assert.deepEqual((await session(match).watch(a)).printings, pinned)
    assert.equal(archived.campaign, campaignId)
    assert.deepEqual(archived.storyFlags, flags)
    assert.equal(archived.mission, 'seal')
    assert.equal(getChapter(archived.chapter!, archived.storyFlags).side, 'corp')
    const stats = await a.send('replay', { match, perspective: 'corp', formatVersion: playbackVersion, stats: true })
    assert.deepEqual(stats.opponentClicks, { basicDraw: 0, basicCredit: 0 })
    assert.deepEqual(stats.cardAnimations, { corp: cardAnimations })
    await assert.rejects(a.send('rematch', { match, cardAnimations: { hedge_fund: '/custom.webp' } }), /card animation/)
    const replay = await a.send('rematch', { match, cardBack: 'Orbit' })
    const { brief: practice, cardBacks, cardAnimations: inherited } = await session(replay).watch(a)
    assert.deepEqual(inherited, { corp: cardAnimations })
    assert.deepEqual((await session(replay).watch(a)).printings, pinned)
    const reset = await a.send('rematch', { match, cardAnimations: {}, printings: {} })
    assert.deepEqual((await session(reset).watch(a)).printings, {})
    assert.equal((await session(reset).watch(a)).cardAnimations, undefined)
    assert.deepEqual(cardBacks, { corp: 'Orbit', runner: 'Classic' })
    assert.deepEqual(practice.storyFlags, flags)
    assert.equal(practice.campaign, campaignId)
    assert.equal(practice.chapter, 10)
    assert.equal(practice.runId, 'practice')
    assert.equal(practice.mission, 'seal')
    const tape = await a.send('replay', { match, perspective: 'omni' })
    assert.equal(tape.views[0].mission.id, 'seal')
    assert.deepEqual(tape.cardBacks, { corp: 'Koi', runner: 'Classic' })
    assert.deepEqual(tape.cardAnimations, { corp: cardAnimations })
    const early = await a.send('solo', { side: 'corp', chapter: 4, runId: 'practice', flags, level: 0 })
    assert.deepEqual((await session(early).watch(a)).brief.storyFlags, { contact: 'beto', route: 'conduit' })

    // Earlier archives recorded decks and the player seat without story choices.
    const stored = JSON.parse((await db.query('SELECT data FROM matches WHERE id=$1', [match])).rows[0].data)
    stored.seats.corp.cardAnimations = { hedge_fund: 'Vault lock' }
    await db.query('UPDATE matches SET data=$2 WHERE id=$1', [match, JSON.stringify(stored)])
    const beforeUnlocks = await a.send('rematch', { match })
    assert.equal((await session(beforeUnlocks).watch(a)).cardAnimations, undefined)
    assert.deepEqual((await a.send('replay', { match, perspective: 'corp' })).cardAnimations,
      { corp: { hedge_fund: 'Vault lock' } })
    delete stored.campaign
    delete stored.storyFlags
    delete stored.seats.corp.cardBack
    delete stored.seats.corp.cardAnimations
    await db.query('UPDATE matches SET data=$2 WHERE id=$1', [match, JSON.stringify(stored)])
    const { brief: legacy, cardBacks: legacyBacks } = await session(match).watch(a)
    assert.deepEqual(legacyBacks, { corp: 'Classic', runner: 'Classic' })
    const oldTape = await a.send('replay', { match, perspective: 'corp' })
    assert.deepEqual(oldTape.cardBacks, legacyBacks)
    assert.equal(oldTape.cardAnimations, undefined)
    assert.ok(retiredChapter(legacy))
    assert.deepEqual(legacy.storyFlags, { address: 'seal', route: 'conduit', custody: 'decoy' })
  },
)

test(
  'Full games retain their story and ordinary rules after restart and rematch',
  { timeout: 20000 },
  async (t) => {
    const { peer, restart } = await localServer(t)
    let a = await peer('a')
    const match = await a.send('solo', { side: 'corp', chapter: 9, runId: 'story', level: 1 })
    const { watch, move } = session(match)
    const opening = await watch(a)
    assert.equal(opening.brief.mission, 'ballots')
    assert.equal(opening.brief.fullGame, true)
    assert.equal(opening.view.mission, undefined)
    assert.equal(opening.view.servers.length, 3)
    await restart()
    a = await peer('a')
    await move(a, 'keep')
    assert.equal((await afterBot(() => watch(a))).view.mission, undefined)
    await move(a, 'concede')
    const again = await session(await a.send('rematch', { match })).watch(a)
    assert.equal(again.brief.runId, 'practice')
    assert.equal(again.brief.fullGame, true)
    assert.equal(again.view.mission, undefined)
  },
)

test(
  'a retired guided match keeps its board and objective without borrowing the new campaign script',
  { timeout: 20000 },
  async (t) => {
    const { peer, restart, db } = await localServer(t)
    let a = await peer('a')
    const setup = { side: 'corp', chapter: 4, runId: 'lessons', level: 0 }
    const match = await a.send('solo', setup)
    const { watch, move } = session(match)
    const first = await watch(a)
    assert.ok(first.instruction)
    assert.ok(!retiredChapter(first.brief))
    const stored = JSON.parse((await db.query('SELECT data FROM matches WHERE id=$1', [match])).rows[0].data)
    delete stored.campaign
    await db.query('UPDATE matches SET data=$2 WHERE id=$1', [match, JSON.stringify(stored)])
    await restart()
    a = await peer('a')
    const saved = await watch(a)
    assert.ok(retiredChapter(saved.brief))
    assert.ok(first.openHands && !saved.openHands)
    assert.deepEqual(saved.view, withHandClosed(first))
    assert.equal(saved.independent, true)
    assert.equal(saved.instruction, undefined)
    await move(a, 'keep')
    await afterBot(() => watch(a))
    await move(a, 'concede')
    const tape = await a.send('replay', { match, perspective: 'corp' })
    assert.deepEqual(tape.views[0].mission, first.view.mission)
    const rematch = await session(await a.send('rematch', { match })).watch(a)
    assert.ok(retiredChapter(rematch.brief))
    assert.equal(rematch.instruction, undefined)
    const fresh = await session(await a.send('solo', setup)).watch(a)
    assert.ok(!retiredChapter(fresh.brief))
    assert.ok(fresh.instruction)
  },
)

test(
  'mission deals resume and rewind through PostgreSQL while ordinary games ignore supplied missions',
  { timeout: 20000 },
  async (t) => {
    const { peer, restart } = await localServer(t)
    let a = await peer('a')
    const match = await a.send('solo', { side: 'corp', chapter: 4, runId: 'practice', level: 1 })
    const opening = await session(match).watch(a)
    assert.equal(opening.view.mission?.id, 'line')
    assert.equal(opening.opponentDecklist, undefined)
    assert.ok(opening.view.servers.some((s) => s.id === 'remote1' && s.ice.length))

    const ordinary = await a.send('solo', {
      side: 'corp',
      deck: decks['starter-corp'],
      enemy: 'starter-runner',
      level: 1,
      mission: 'seal',
    })
    const normal = session(ordinary)
    const { view: initial } = await normal.watch(a)
    assert.equal(initial.mission, undefined)
    await normal.move(a, 'funding')
    await restart()
    a = await peer('a')
    await normal.watch(a)
    await normal.move(a, 'keep')
    assert.equal((await normal.watch(a)).view.mission, undefined)
    const log = await a.send('log', { match: ordinary, revision: 2, branch: 0 })
    assert.deepEqual(log, [...initial.log, 'corp keeps their hand'])

    const { move, watch, stamp } = session(match)
    await move(a, 'keep')
    for (let i = 0; i < 80; i++) {
      if ((await watch(a)).view.phase === 'action') break
      await new Promise((resolve) => setTimeout(resolve, 25))
    }
    await move(a, 'credit')
    await move(a, 'undo')
    assert.deepEqual((await watch(a)).view.mission, opening.view.mission)
    await a.send('rewind', { ...stamp(await watch(a)), to: 0 })
    assertFreshOffer((await watch(a)).view, opening.view)
  },
)

test('The first lesson opens at HQ and restores that decision after a theft', { timeout: 20000 }, async t => {
  const { peer } = await localServer(t)
  const player = await peer('learner')
  const match = await player.send('solo', { side: 'runner', runId: 'lessons', lesson: 'firstRun', level: 0 })
  const { watch, stamp } = session(match)
  const opening = await watch(player)
  assert.equal(opening.view.decision, 'runner')
  assert.equal(opening.view.runner.clicks, 4)
  assert.equal(opening.instruction?.number, 1)
  assert.equal(opening.instruction?.total, 3)
  assert.equal(opening.view.actions.find(a => a.key === opening.instruction?.key)?.server, 'hq')
  assert.ok(opening.view.corp.hand.some(f => f.id === 'offworld_office'))
  let current = opening
  for (let i = 0; i < 3; i++) {
    await player.send('move', { ...stamp(current), key: current.instruction!.key })
    current = await afterBot(() => watch(player))
  }
  assert.equal(current.view.runner.points, 2)
  assert.equal(current.brief.winner, 'runner')
  // The recorded prelude includes three Corp credit clicks before the
  // learner's first decision. A mission win still records the final steal.
  const request = { match, perspective: 'runner', formatVersion: playbackVersion, stats: true }
  const tape = restorePlayback(await player.send('replay', request))
  const stats = matchStats(tape)!
  assert.equal(stats.corp.basicCredit, 3)
  assert.equal(stats.runner.agendas, 1)
  assert.equal(stats.agendas[0].step, tape.views.length - 1)
  await player.send('rewind', { ...stamp(current), to: opening.brief.revision })
  await assert.rejects(player.send('replay', request), /Complete the match/)
  const restored = await watch(player)
  assertRewoundLesson(restored, opening)
  assert.equal(restored.view.runner.points, 0)
})

test(
  'guided decisions survive a rewind and restart, then free play releases only that lesson',
  { timeout: 20000 },
  async (t) => {
    const { peer, restart } = await localServer(t)
    let a = await peer('a')
    const setup = { side: 'runner', chapter: 1, level: 0 }
    const match = await a.send('solo', { ...setup, runId: 'lessons' })
    const { watch, stamp, move } = session(match)
    const runnerDecision = (id: string) => afterBot(() => session(id).watch(a))
    const follow = (snap: Snapshot) => {
      assert.ok(snap.instruction)
      return a.send('move', { ...stamp(snap), key: snap.instruction.key })
    }
    const first = await runnerDecision(match)
    assert.equal(first.brief.lesson, 'runnerIntro')
    assert.equal(first.opponentDecklist, undefined)
    assert.equal(first.instruction?.number, 1)
    assert.equal(first.openHands, true)
    assert.deepEqual(first.lessonBoard, [])
    assert.ok(first.view.corp.hand.some(f => f.id === 'superconducting_hub'))
    assert.equal(first.view.corp.deckOrder, undefined)
    assert.ok(first.view.servers.every(s => !s.ice.length))
    await follow(first)
    const attack = await runnerDecision(match)
    assert.equal(attack.instruction?.number, 2)
    assert.deepEqual(attack.lessonBoard, ['hq', 'ice', 'clicks', 'credits', 'bothCredits'])
    assert.equal(attack.view.servers.find(s => s.id === 'hq')!.ice[0].id, undefined)
    assert.ok(attack.view.corp.hand.every(f => f.id && f.id !== 'superconducting_hub'))
    assert.equal(attack.view.corp.discard[0].id, undefined)
    await follow(attack)
    const hq = await runnerDecision(match)
    assert.equal(hq.instruction?.number, 3)
    assert.equal(hq.view.servers.find(s => s.id === 'hq')!.ice[0].id, 'palisade')
    assert.equal(hq.view.runner.clicks, 3)

    await move(a, 'concede')
    const loss = await watch(a)
    assert.equal(loss.brief.winner, 'corp')
    await a.send('rewind', { ...stamp(loss), to: attack.brief.revision })
    const back = await watch(a)
    assertRewoundLesson(back, attack)
    assert.deepEqual(back.lessonBoard, attack.lessonBoard)
    await assert.rejects(follow(attack))
    await follow(back)
    await runnerDecision(match)
    await restart()
    a = await peer('a')
    const resumed = await watch(a)
    assertRewoundLesson(resumed, hq)
    assert.deepEqual(resumed.lessonBoard, hq.lessonBoard)
    await move(a, 'free-play')
    const free = await watch(a)
    assert.equal(free.independent, true)
    assert.equal(free.instruction, undefined)
    assert.ok(!free.openHands)
    assert.equal(free.lessonBoard, undefined)
    assert.deepEqual(free.view, withHandClosed(resumed))
    await move(a, 'continue')
    assert.deepEqual((await watch(a)).view.mission?.progress, [0])

    // Older clients requested guidance by default when starting a campaign.
    const normal = await a.send('solo', { ...setup, runId: 'second-shift-test', guided: true })
    const opening = await runnerDecision(normal)
    assert.equal(opening.brief.lesson, undefined)
    assert.equal(opening.instruction, undefined)
    assert.ok(!opening.openHands && opening.view.corp.hand.every(f => !f.id))
    await session(normal).move(a, 'mulligan')
    const next = await runnerDecision(normal)
    assert.equal(next.view.mission?.id, 'receipt')
    assert.equal(next.instruction, undefined)
  },
)

test('Archives practice lets the Runner earn credits and retry Palisade while clicks remain', { timeout: 20000 }, async t => {
  const { peer } = await localServer(t)
  const player = await peer('learner')
  const match = await player.send('solo', { side: 'runner', runId: 'lessons', lesson: 'runnerIntro', level: 0 })
  const { watch, stamp } = session(match)
  const next = () => afterBot(() => watch(player))
  let state = await next()
  const taught = () => {
    const action = state.view.actions.find(a => a.key === state.instruction?.key)
    assert.ok(action, 'The learner still has a guided action')
    return action
  }
  const alternative = (kind: string) => state.view.actions.find(a =>
    a.kind === kind && state.instruction?.alternatives?.includes(a.key))
  const play = async (action = taught()) => {
    await player.send('move', { ...stamp(state), key: action.key })
    state = await next()
  }

  while (taught().server !== 'archives') await play()
  const start = state
  const gain = alternative('credit')
  assert.ok(gain)
  await play(gain)
  assert.equal(state.instruction?.number, start.instruction?.number)
  assert.equal(state.view.runner.credits, start.view.runner.credits + 1)
  const funded = state
  await play()
  const encounter = state
  for (const clicks of [2, 1]) {
    assert.equal(state.view.runner.clicks, clicks)
    const pass = alternative('continue')
    assert.ok(pass)
    await play(pass)
    assert.equal(state.view.run, undefined)
    assert.equal(taught().server, 'archives')
    assert.equal(state.instruction?.number, encounter.instruction?.number)
    await play()
    assert.equal(state.instruction?.number, encounter.instruction?.number)
  }
  assert.equal(state.view.runner.clicks, 0)
  assert.equal(alternative('continue'), undefined)
  assert.equal(taught().id, 'cleaver')

  await player.send('rewind', { ...stamp(state), to: funded.brief.revision })
  state = await next()
  assertRewoundLesson(state, funded)
  while (state.view.runner.clicks > 1) {
    const extra = alternative('credit')
    assert.ok(extra)
    await play(extra)
  }
  assert.equal(alternative('credit'), undefined, 'Reserve the last click for the run')
  while (!state.brief.winner) await play()
  assert.equal(state.brief.winner, 'runner')
  assert.equal(state.view.runner.credits, 3)
})

test('The breaker lesson handles unsafe discards, partial breaks and rewinding to a different choice', { timeout: 60000 }, async t => {
  const { peer, restart } = await localServer(t)
  let player = await peer('a')
  const setup = { side: 'runner', runId: 'lessons', lesson: 'runnerBreakers', level: 0 }
  await assert.rejects(player.send('solo', { ...setup, chapter: 1 }), /No lesson/)
  const match = await player.send('solo', setup)
  const { watch, stamp } = session(match)
  const next = () => afterBot(() => watch(player))
  let state = await next()
  assert.equal(state.brief.lesson, 'runnerBreakers')
  assert.equal(state.brief.chapter, undefined)
  assert.equal(state.view.mission?.id, 'receipt')
  let discarded = false, practiced = false
  while (!state.brief.winner) {
    assert.ok(state.instruction)
    const { key, keep } = state.instruction
    if (keep) {
      const copies = (id: string) => state.view.runner.hand.filter(f => f.id === id).map(f => f.uid)
      const discard = (discards: string[]) =>
        player.send('move', { ...stamp(state), key: movePrefix.discard + key, discards })
      await assert.rejects(discard(copies('carmen')), /Keep at least one/)
      const unchanged = await watch(player)
      assert.deepEqual(unchanged.instruction, state.instruction)
      assert.deepEqual(unchanged.view, state.view)
      await discard([copies('carmen')[0], copies('unity')[0]])
      discarded = true
    } else if (state.instruction.practice && !practiced) {
      const before = state
      const line = state.view.actions.find(a => a.id === 'carmen' && a.breakQuote)
      assert.ok(line?.breakQuote && state.instruction.alternatives?.includes(line.key))
      await assert.rejects(player.send('move', { ...stamp(state), key: line.key }), /Select subroutines/)
      await player.send('move', { ...stamp(state), key: 'break/' + line.key, breakPlan: { ice: line.breakQuote.ice, subs: [0] } })
      await restart()
      player = await peer('a')
      const partial = await next()
      assert.equal(partial.instruction?.number, before.instruction?.number)
      assert.equal(partial.view.runner.credits, 2)
      const pass = partial.view.actions.find(a => a.kind === 'continue')!
      await player.send('move', { ...stamp(partial), key: pass.key })
      const past = await next()
      assert.equal(past.instruction?.number, state.instruction.number + 1)
      assert.equal(past.view.corp.credits, before.view.corp.credits + 1)
      assert.equal(past.view.runner.hand.length, before.view.runner.hand.length)
      await player.send('rewind', { ...stamp(past), to: partial.brief.revision })
      const back = await next()
      assertRewoundLesson(back, partial)
      await player.send('rewind', { ...stamp(back), to: before.brief.revision })
      const retry = await next()
      assertRewoundLesson(retry, before)
      await player.send('move', { ...stamp(retry), key: retry.view.actions.find(a => a.kind === 'continue')!.key })
      const hit = await next()
      assert.equal(hit.instruction?.number, past.instruction?.number)
      assert.equal(hit.view.runner.credits, 3)
      assert.equal(hit.view.runner.hand.length, before.view.runner.hand.length - 1)
      practiced = true
    } else await player.send('move', { ...stamp(state), key })
    state = await next()
  }
  assert.ok(discarded && practiced)
  assert.equal(state.brief.winner, 'runner')
})

test('An existing guided campaign resumes its script, but a practice rematch gets a fresh deal', async t => {
  const { peer, db, restart } = await localServer(t)
  let a = await peer('a')
  const setup = { side: 'corp', runId: 'lessons', level: 0 }
  await assert.rejects(a.send('solo', { ...setup, chapter: 5 }), /No lesson/)
  const match = await a.send('solo', { ...setup, chapter: 4 })
  const { watch, move } = session(match)
  await move(a, 'keep')
  const ready = await afterBot(() => watch(a))
  assert.ok(ready.instruction)

  // Before the mode split, a story save could carry the same lesson and seed.
  const record = async (id: string) =>
    JSON.parse((await db.query('SELECT data FROM matches WHERE id=$1', [id])).rows[0].data)
  const saved = await record(match)
  saved.runId = 'second-shift-test'
  await db.query('UPDATE matches SET data=$2 WHERE id=$1', [match, JSON.stringify(saved)])
  await restart()
  a = await peer('a')
  const resumed = await watch(a)
  assert.equal(resumed.brief.runId, saved.runId)
  assert.ok(ready.openHands && !resumed.openHands)
  assert.deepEqual(resumed.view, withHandClosed(ready))
  assert.deepEqual(resumed.instruction, ready.instruction)

  await move(a, 'concede')
  const id = await a.send('rematch', { match })
  const again = await session(id).watch(a)
  assert.equal(again.brief.runId, 'practice')
  assert.equal(again.view.mission?.id, ready.view.mission?.id)
  assert.equal(again.brief.lesson, undefined)
  assert.equal(again.instruction, undefined)
  assert.notEqual((await record(id)).seed, saved.seed)
})

test('a flatline victory can resume before the damage and play out again', { timeout: 15000 }, async t => {
  const { peer } = await localServer(t)
  const player = await peer('a')
  const match = await player.send('solo', { side: 'corp', chapter: 7, runId: 'lessons', level: 0 })
  const { watch, stamp, history } = session(match)
  const next = () => afterBot(() => watch(player))
  const follow = (state: Snapshot) => {
    assert.ok(state.instruction)
    return player.send('move', { ...stamp(state), key: state.instruction.key })
  }
  let state = await next(), before = state
  while (!state.brief.winner) {
    before = state
    await follow(state)
    state = await next()
  }
  assert.equal(state.brief.winner, 'corp')
  assert.equal(state.brief.reason, 'Flatline')
  const to = (await history(player)).at(-1)!.rev
  assert.equal(to, before.brief.revision)
  await player.send('rewind', { ...stamp(state), to })
  const restored = await watch(player)
  assert.equal(restored.brief.winner, undefined)
  assert.equal(restored.brief.reason, undefined)
  assertRewoundLesson(restored, before)
  await follow(restored)
  assert.deepEqual((await watch(player)).view, state.view)
})

test(
  'solo rewind after defeat restores the bot observations and opening game without a proposal',
  { timeout: 10000 },
  async (t) => {
    const { peer, db } = await localServer(t)
    const a = await peer('a')
    const match = await a.send('solo', {
      side: 'corp',
      deck: decks['starter-corp'],
      enemy: 'starter-runner',
      level: 2,
    })
    const { watch, history, stamp, move } = session(match)
    const opening = await watch(a)
    const memory = async () =>
      JSON.parse((await db.query('SELECT data FROM matches WHERE id=$1', [match])).rows[0].data).memory
    const deal = async () => {
      await move(a, 'keep')
      return afterBot(() => watch(a))
    }
    const state = await deal(),
      before = await memory()
    assert.notDeepEqual(before, {})
    assert.equal((await history(a)).at(-1)!.label, 'Runner decision')
    await move(a, 'credit')
    await move(a, 'concede')
    const loss = await watch(a)
    assert.equal(loss.brief.winner, 'runner')
    await a.send('rewind', { ...stamp(loss), to: state.brief.revision })
    assert.deepEqual(await memory(), before)
    assertFreshOffer((await watch(a)).view, state.view)
    await a.send('rewind', { ...stamp(await watch(a)), to: 0 })
    const returned = await watch(a)
    assert.deepEqual(await memory(), {})
    assertFreshOffer(returned.view, opening.view)
    assert.deepEqual(returned.brief.score, opening.brief.score)
    assert.equal(returned.rewind, undefined)
    assertFreshOffer((await deal()).view, state.view)
  },
)

test(
  'Skirmish starts with the selected saved AI deck and rejects illegal pairings before saving a match',
  { timeout: 10000 },
  async (t) => {
    const { peer, db } = await localServer(t)
    const a = await peer('a')
    const runner = {
      ...decks.docklands,
      name: 'Long route',
      cards: { ...decks.docklands.cards, docklands_pass: 3, overclock: 2 },
    }
    const request = { side: 'corp', deck: decks.built, level: 1 }
    const match = await a.send('solo', { ...request, enemy: runner })
    const { view, opponentDecklist } = await session(match).watch(a)
    assert.deepEqual(opponentDecklist, runner.cards)
    assert.equal(view.runner.identity.id, runner.identity)
    assert.equal(view.runner.goal, 7)
    for (const enemy of [
      { ...runner, cards: { ...runner.cards, docklands_pass: 4 } },
      { ...runner, format: 'starter' },
      decks.built,
      'starter-runner',
      'unknown',
    ])
      await assert.rejects(a.send('solo', { ...request, enemy }))
    const { rows: data } = await db.query('SELECT data FROM matches')
    assert.equal(data.length, 1)
    const selected = JSON.parse(String(data[0].data)).seats.runner.deck
    assert.deepEqual(selected.cards, runner.cards)
    assert.equal(selected.name, runner.name)
    for (const level of [0, 2, legacyAdaptiveLevel]) {
      const id = await a.send('solo', { ...request, enemy: runner, level })
      const view = await session(id).watch(a)
      assert.deepEqual(view.opponentDecklist, runner.cards)
      assert.equal(view.brief.level, level === legacyAdaptiveLevel ? 1 : level)
    }
    const worlds = await a.send('solo', { side: 'runner', deck: runner, level: 1, enemy: 'nrdb92415' })
    assert.deepEqual((await session(worlds).watch(a)).opponentDecklist, library.nrdb92415.cards)
    assert.equal(
      (await session(worlds).watch(a)).view.corp.identity.id,
      'epiphany_analytica_nations_undivided',
    )
    const lesson = await a.send('solo', { side: 'runner', chapter: 1, level: 0, enemy: 'nrdb92415' })
    assert.equal((await session(lesson).watch(a)).view.corp.identity.id, decks['starter-corp'].identity)
  },
)

test('Timing follows the account by side across devices and rematches, leaving other games and lessons alone', async t => {
  const { peer, restart } = await localServer(t)
  let player = await peer('Ada')
  const skirmish = (side: 'runner' | 'corp') => player.send('solo', {
    side, level: 0, deck: decks['starter-' + side], enemy: decks['starter-' + rival(side)],
  })
  const runner = session(await skirmish('runner'))
  await afterBot(() => runner.watch(player))
  for (const key of ['stop/program-install/always', 'stop/inward/able', 'review-programs', 'hold', 'stop/payment/always'])
    await runner.move(player, key)

  player = await peer('Ada')
  const corp = session(await skirmish('corp'))
  assert.deepEqual((await corp.watch(player)).view.stops, {})
  await corp.move(player, 'stop/inward/pass')
  await corp.move(player, 'windows')
  const lesson = session(await player.send('solo', { side: 'runner', runId: 'lessons', lesson: 'firstRun', level: 0 }))
  await lesson.move(player, 'free-play')
  assert.deepEqual((await lesson.watch(player)).view.stops, {})
  await lesson.move(player, 'stop/inward/always')
  const puzzle = session(await player.send('solo', { puzzle: 'third-from-the-top' }))
  assert.equal((await puzzle.watch(player)).view.stops?.['program-install'], undefined)
  assert.equal((await puzzle.watch(player)).view.stops?.payment, undefined)
  await puzzle.move(player, 'stop/program-install/smart')

  const match = await skirmish('runner')
  const next = session(match)
  const { view } = await afterBot(() => next.watch(player))
  assert.deepEqual(view.stops, { 'program-install': 'always', inward: 'able', payment: 'always' })
  assert(!view.holding && !view.reviewPrograms && !view.manualFunding && !view.manualWindows)
  await next.move(player, 'stop/program-install/smart')
  await next.move(player, 'concede')
  await restart()
  player = await peer('Ada')
  const original = (await runner.watch(player)).view
  assert.equal(original.stops?.['program-install'], 'always')
  assert(original.reviewPrograms)
  const rematch = session(await player.send('rematch', { match }))
  const again = (await rematch.watch(player)).view
  assert.equal(again.stops?.['program-install'] ?? 'smart', 'smart')
  assert.equal(again.stops?.inward, 'able')
  const corpSettings = (await session(await skirmish('corp')).watch(player)).view
  assert(corpSettings.manualWindows)
  assert.deepEqual(corpSettings.stops, { inward: 'pass' })
})
