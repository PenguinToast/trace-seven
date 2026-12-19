import assert from 'node:assert/strict'
import test from 'node:test'
import { animationGoals } from '../../achievements.ts'
import { decks } from '../../catalog.ts'
import { restorePlayback } from '../../engine/playback.ts'
import { nextHeist, planHeist, raid } from '../../heist/model.ts'
import { heistDeal } from '../../heist/setup.ts'
import { overdriveRewards } from '../../heist/overdrive.ts'
import { initializeDatabase } from '../../server/initialize.ts'
import { matchStore, type MatchStore } from '../../server/matchStore.ts'
import { sweepReplays } from '../../server/replayRetention.ts'
import { playerRewards, selectCardAnimations } from '../../server/rewards.ts'
import { originalGameSchema } from '../../server/schema.ts'
import { accountNodes } from './publicServer.ts'
import { localServer, nextRevision, optOutOfReplaySharing, peerSeat, session, testDB, verifiedSignup } from './testServer.ts'

const setup = { corp: { hand: ['hedge_fund', 'hedge_fund', 'palisade'], discard: ['offworld_office', 'offworld_office'] } }
const corp = decks['starter-corp'], runner = decks['starter-runner']
const cardAnimations = { hedge_fund: 'Bull market', sure_gamble: 'Chip toss' }

// Finish the opening turns with a real Archives breach. The Corp enters
// turn two down four agenda points, with the operations still in HQ.
async function runnerLead(store: MatchStore, match: string) {
  await store.write(async () => {
    const m = await store.get('matches', match)
    for (const kind of ['keep', 'keep', 'credit', 'credit', 'credit', 'end-turn', 'select',
      'run', 'continue', 'choice', 'choice', 'choice', 'credit', 'credit', 'credit', 'end-turn']) {
      const { frame } = await store.head(m)
      const view = frame[frame.corp.decision]
      const action = view.actions.find(a => a.kind === kind &&
        (kind !== 'run' || a.server === 'archives') && (kind !== 'select' || a.id === 'palisade'))
      assert(action, kind)
      await store.move(m, view.side, action.key)
    }
    assert.equal(m.score!.runner - m.score!.corp, 4)
  })
}

test('Only a win on a qualifying branch grants a reward, privately to the winning seat.', { timeout: 30000 }, async t => {
  const { db, peer } = await localServer(t)
  const c = await peer('Corp'), r = await peer('Runner'), spectator = await peer('Viewer')
  await optOutOfReplaySharing(db, c, r)
  const store = matchStore(db)
  const seats = { corp: { ...peerSeat('Corp'), deck: corp }, runner: { ...peerSeat('Runner'), deck: runner } }
  const room = await c.send('room', { format: 'starter', side: 'corp', private: false, spectators: true })
  await r.send('join', { room, side: 'runner' })
  const { id: match } = await store.create(seats, 'Rewards', { room, seed: 'rewards', setup, spectators: true, listed: true })
  await store.saveRoom({ ...await store.get('rooms', room), match })
  const { watch, move, stamp } = session(match)
  await runnerLead(store, match)
  const original = await watch(c)
  const play = async () => move(c, (await watch(c)).view.actions.find(a => a.kind === 'play' && a.id === 'hedge_fund')!.key)
  async function rewind() {
    await c.send('rewind', { ...stamp(await watch(c)), to: original.step })
    const offer = await watch(r)
    if (offer.rewind) await r.send('answer', { ...stamp(offer), proposal: offer.rewind.proposal, agree: true })
  }
  await play()
  await play()
  assert.deepEqual((await watch(c)).pendingAchievements, ['bull_run'])
  assert.equal((await watch(r)).pendingAchievements, undefined)
  assert.equal((await spectator.send('spectate', { match })).pendingAchievements, undefined)
  assert.deepEqual(await playerRewards(db, seats.corp.owner), [])
  await rewind()
  assert.equal((await watch(c)).pendingAchievements, undefined)
  await play()
  assert.equal((await watch(c)).pendingAchievements, undefined)
  await move(r, 'concede')
  assert.deepEqual(await playerRewards(db, seats.corp.owner), [])
  await rewind()
  await play()
  await play()
  await move(c, 'concede')
  assert.deepEqual(await playerRewards(db, seats.corp.owner), [])
  await rewind()
  await play()
  await play()
  await assert.rejects(store.write(async () => {
    await store.move(await store.get('matches', match), 'runner', 'concede')
    assert.deepEqual(await playerRewards(db, seats.corp.owner), ['bull_run'])
    throw Error('Roll back the win')
  }), /Roll back the win/)
  assert.deepEqual(await playerRewards(db, seats.corp.owner), [])
  const before = await watch(c)
  const pushes = [c, r, spectator].map(p => nextRevision(p.ws, match, before.brief.revision + 1))
  await move(r, 'concede')
  const [own, opponent, publicBoard] = await Promise.all(pushes)
  assert.deepEqual(own.rewards, ['bull_run'])
  assert.equal(own.pendingAchievements, undefined)
  assert.equal(own.cardAnimations, undefined)
  assert(!JSON.stringify([opponent, publicBoard]).includes('bull_run'))
  assert.deepEqual(await playerRewards(db, seats.runner.owner), [])
  const tape = await c.send('replay', { match, perspective: 'corp' })
  assert(!JSON.stringify(tape).includes('bull_run'))
  await rewind()
  assert.deepEqual(await playerRewards(db, seats.corp.owner), ['bull_run'])
})

test('Rock bottom unlocks for the Corp only when Superdeep Borehole itself wins the game', async t => {
  const { db } = await testDB(t)
  await initializeDatabase(db, (await db.query('SELECT current_user AS role')).rows[0].role)
  const store = matchStore(db)
  const deck = { ...corp, cards: { ...corp.cards, superdeep_borehole: 1 } }
  const seats = { corp: { ...peerSeat('Corp'), deck }, runner: { ...peerSeat('Runner'), deck: runner } }
  const setup = { corp: { credits: 7 }, servers: [{ id: 'remote1', root: ['superdeep_borehole'] }] }
  const choice = { superdeep_borehole: 'Molten core' }
  for (const concede of [true, false]) {
    const m = await store.create(seats, 'Borehole', { seed: 'borehole', setup })
    await store.write(async () => {
      while (!m.winner) {
        const { frame } = await store.head(m)
        const view = frame[frame.corp.decision]
        assert(view.turn <= 7)
        if (concede && view.corp.badPub === 1) {
          await store.move(m, 'runner', 'concede')
          break
        }
        const action = view.actions.find(a => a.kind === 'rez' && a.id === 'superdeep_borehole')
          ?? view.actions.find(a => ['keep', 'end-turn', 'select', 'continue', 'credit'].includes(a.kind))
        assert(action, view.phase)
        await store.move(m, view.side, action.key)
      }
    })
    assert.equal(m.winner, 'corp')
    assert.equal(m.winCondition, concede ? 'concession' : 'superdeep_borehole')
    assert.deepEqual(m.rewards, concede ? undefined : { corp: ['rock_bottom'] })
    assert.deepEqual(await selectCardAnimations(db, seats.corp.owner, choice), concede ? undefined : choice)
    assert.equal(await selectCardAnimations(db, seats.runner.owner, choice), undefined)
  }
})

test('Burn after reading needs a failed draw on the sabotage branch, not an empty deck or a concession', async t => {
  const { db } = await testDB(t)
  await initializeDatabase(db, (await db.query('SELECT current_user AS role')).rows[0].role)
  const store = matchStore(db)
  // Leave four cards in R&D after the Corp's first draw.
  const seats = {
    corp: { ...peerSeat('Corp'), deck: { ...corp, cards: { hedge_fund: 10 } } },
    runner: { ...peerSeat('Runner'), deck: { ...runner, cards: { ...runner.cards, chastushka: 1 } } },
  }
  const m = await store.create(seats, 'Sabotage', { seed: 'Chastushka', setup: { runner: { hand: ['chastushka'] } } })
  const choice = { chastushka: 'Shattered glass' }
  const unlocked = () => selectCardAnimations(db, seats.runner.owner, choice)
  await store.write(async () => {
    async function act(...kinds: string[]) {
      for (const kind of kinds) {
        const { frame } = await store.head(m)
        const v = frame[frame.corp.decision]
        const action = v.actions.find(a => a.kind === kind && (kind !== 'play' || a.id === 'chastushka'))
        assert(action, kind)
        await store.move(m, v.side, action.key)
      }
    }
    await act('keep', 'keep', 'credit', 'credit', 'credit', 'end-turn', 'select', 'play', 'continue')
    const target = m.head
    await act('choice')
    assert.equal((await store.head(m)).frame.corp.corp.deck, 0)
    assert.equal(await unlocked(), undefined)
    await store.move(m, 'corp', 'concede')
    assert.equal(m.winner, 'runner')
    assert.equal(await unlocked(), undefined)
    await store.requestRewind(m, 'corp', target)
    assert(!m.rewardCandidates?.length)
    await act('choice', 'credit', 'credit', 'credit', 'end-turn')
    assert.equal(m.winCondition, 'exhaustion')
    assert.deepEqual(m.rewards, { runner: ['burn_after_reading'] })
  })
  assert.deepEqual(await unlocked(), choice)
  assert.equal(await selectCardAnimations(db, seats.corp.owner, choice), undefined)
})

test('No refunds requires resolved payment on the lethal branch and survives a cold reload', async t => {
  const { db } = await testDB(t)
  await initializeDatabase(db, (await db.query('SELECT current_user AS role')).rows[0].role)
  let store = matchStore(db)
  const id = 'measured_response'
  const seats = {
    corp: { ...peerSeat('Corp'), deck: { ...corp, cards: { ...corp.cards, [id]: 3 } } },
    runner: { ...peerSeat('Runner'), deck: runner },
  }
  const { id: match } = await store.create(seats, 'No refunds', {
    seed: 'response', setup: { corp: { ...setup.corp, hand: [id, id, id, 'palisade'], credits: 12 } },
  })
  await runnerLead(store, match)
  let m = await store.get('matches', match)
  const choice = { [id]: 'Blast radius' }
  const unlocked = () => selectCardAnimations(db, seats.corp.owner, choice)
  async function act(pay?: boolean) {
    const { frame } = await store.head(m)
    const v = frame[frame.corp.decision]
    const action = v.actions.find(a => pay === undefined ? a.kind === 'play' && a.id === id : a.answer === pay)
    assert(action, v.phase)
    await store.move(m, v.side, action.key)
  }
  await store.write(async () => {
    await act()
    const target = m.head
    await act(true)
    assert.equal((await store.head(m)).frame.runner.runner.credits, 0)
    await store.requestRewind(m, 'runner', target)
    await act(false)
    await act()
    await act(false)
    assert.equal(m.winCondition, 'flatline')
    assert.equal(await unlocked(), undefined)
    await store.requestRewind(m, 'runner', target)
    await act(true)
    assert.equal(await unlocked(), undefined)
  })
  store = matchStore(db)
  m = await store.get('matches', match)
  await store.write(async () => {
    await act()
    assert.equal((await store.head(m)).frame.runner.runner.hand.length, 1)
    const lastClick = m.head
    // Delay the lethal copy by one turn, with a new successful run.
    for (const kind of ['credit', 'end-turn', 'run', 'continue', 'credit', 'credit', 'credit', 'end-turn']) {
      const { frame } = await store.head(m)
      const v = frame[frame.corp.decision]
      const action = v.actions.find(a => a.kind === kind && (kind !== 'run' || a.server === 'archives'))
      assert(action, kind + ': ' + v.actions.map(a => a.kind).join(', '))
      await store.move(m, v.side, action.key)
    }
    await act()
    assert.equal(m.winCondition, 'flatline')
    assert.equal(await unlocked(), undefined)
    await store.requestRewind(m, 'corp', lastClick)
    await act()
    assert.equal(m.winCondition, 'flatline')
    assert.deepEqual(m.rewards, { corp: ['no_refunds'] })
  })
  assert.deepEqual(await unlocked(), choice)
  assert.equal(await selectCardAnimations(db, seats.runner.owner, choice), undefined)
})

test('Double dip counts steals by one Deep Dive across rewinds and a cold reload in the second access', async t => {
  const { db } = await testDB(t)
  await initializeDatabase(db, (await db.query('SELECT current_user AS role')).rows[0].role)
  let store = matchStore(db)
  const dive = 'deep_dive', office = 'offworld_office', message = 'send_a_message'
  // Four points in Archives and a two-pointer and a three-pointer left in
  // R&D. Running Hot supplies enough clicks for either another play or access.
  const seats = {
    corp: { ...peerSeat('Corp'), deck: { ...corp, format: 'standard',
      cards: { hedge_fund: 3, government_subsidy: 3, palisade: 2, [office]: 3, [message]: 1 } } },
    runner: { ...peerSeat('Runner'), deck: { ...runner, format: 'standard',
      cards: { ...runner.cards, running_hot: 1, [dive]: 3 } } },
  }
  let m = await store.create(seats, 'Double dip', { seed: 'dive', setup: {
    corp: { hand: [...Array(3).fill('hedge_fund'), ...Array(3).fill('government_subsidy'), 'palisade'], discard: [office, office] },
    runner: { hand: ['running_hot', dive, dive, dive] },
  } })
  async function act(...moves: string[]) {
    for (const move of moves) {
      const { frame } = await store.head(m)
      const v = frame[frame.corp.decision]
      const a = v.actions.find(a => [a.kind, a.id, a.server, a.access, a.mode].includes(move))
      assert(a, move)
      await store.move(m, v.side, a.key)
    }
  }
  const choice = { [dive]: 'Undertow' }
  const unlocked = () => selectCardAnimations(db, seats.runner.owner, choice)
  await store.write(async () => {
    await act('keep', 'keep', 'credit', 'credit', 'credit', 'end-turn', 'select', 'running_hot',
      'hq', 'continue', 'leave', 'rd', 'continue', 'leave', 'archives', 'continue', 'choice', 'steal', 'steal', dive)
    const target = m.head
    for (const moves of [
      [office, 'steal', 'decline', 'rd', 'continue'], // later breach
      ['palisade', 'leave', message], // two accesses, one steal
    ]) {
      await act(...moves, 'steal')
      assert.equal(m.winCondition, 'points')
      assert.equal(await unlocked(), undefined)
      await store.requestRewind(m, 'runner', target)
      assert(!m.diveSteals?.length)
    }
    await act(office, 'steal')
    const second = m.head
    await act('decline', dive, message, 'steal') // one steal per play
    assert.equal(m.winCondition, 'points')
    assert.equal(await unlocked(), undefined)
    // Returning to the same play must retain its first steal.
    await store.requestRewind(m, 'runner', second)
    await act(message)
    assert.equal(await unlocked(), undefined)
  })
  store = matchStore(db)
  m = await store.get('matches', m.id)
  assert.equal(m.diveSteals?.length, 1)
  const first = m.diveSteals![0]
  assert(first.key)
  assert.equal(first.playAt, undefined)
  await store.write(() => act('steal'))
  assert.deepEqual(m.diveSteals, [first])
  assert.deepEqual(m.rewards, { runner: ['double_dip'] })
  assert.deepEqual(await unlocked(), choice)
  assert.equal(await selectCardAnimations(db, seats.corp.owner, choice), undefined)
  for (const side of ['corp', 'runner'] as const) {
    const tape = restorePlayback(await store.playback(m, side, side))
    const last = tape.views.at(-1)!
    const play = last.resultAction
    assert(play?.kind === 'play' && play.id === dive && play.key === first.key)
    assert.equal(last.agendaWin?.previous, 6)
    assert.equal(last.agendaWin?.source, message)
    assert.deepEqual(last.events!.findLast(e => e.kind === 'steal' && e.id === message)!.action, play)
    assert.deepEqual(last.events!.findLast(e => e.kind === 'steal' && e.id === office)!.action, play)
    const result = { ...last, log: [], logMessages: undefined, logCount: undefined, events: undefined,
      agendaWin: { source: message, from: 'rd', previous: 6 } }
    assert(animationGoals.Undertow.qualifies(result, m))
    // A later play of the same copy cannot use the first play's steal.
    const resultAction = { ...play, key: 'other-play' }
    assert(!animationGoals.Undertow.qualifies({ ...result, resultAction }, m))
  }
})

test('A guest keeps rewards after expiry but can personalize new deals only after signup', async t => {
  const { a, b, db, left, right } = await accountNodes(t, { AI_DELAY: '60000' })
  const cookie = (await a('account')).guestCookie
  const guest = await left.browserGuest(cookie)
  const store = matchStore(db)
  const options = { side: 'corp', level: 0, deck: corp, enemy: runner, cardAnimations, cardBack: 'Koi',
    account: true, rewards: ['bull_run', 'all_in'] }
  const first = await guest.send('solo', options)
  assert.equal((await session(first).watch(guest)).cardAnimations, undefined)
  const { seats } = await store.get('matches', first)
  const m = await store.create(seats, 'Practice', { level: 0, seed: 'rewards', setup })
  const { watch, move } = session(m.id)
  await runnerLead(store, m.id)
  for (let i = 0; i < 2; i++)
    await move(guest, (await watch(guest)).view.actions.find(a => a.id === 'hedge_fund')!.key)
  await store.write(async () => store.move(await store.get('matches', m.id), 'runner', 'concede'))
  assert.deepEqual((await watch(guest)).rewards, ['bull_run'])
  const expired = await store.get('matches', m.id)
  expired.guestExpiresAt = Date.now() - 1
  await store.save(expired)
  await store.write(() => sweepReplays(db))
  await assert.rejects(watch(guest))
  const returning = await right.browserGuest(cookie)
  const next = await returning.send('solo', options)
  const owned = { hedge_fund: 'Bull market' } as const
  assert.deepEqual(returning.lobby().rewards, ['bull_run'])
  const fresh = await session(next).watch(returning)
  assert.equal(fresh.cardAnimations, undefined)
  assert.equal(fresh.cardBacks?.corp, 'Classic')

  // Simulate a guest game dealt before personalization required an account.
  // Neither omitted choices nor a client-supplied account flag permit reuse.
  const old = await store.get('matches', first)
  old.seats.corp.cardBack = 'Orbit'
  old.seats.corp.cardAnimations = owned
  await store.save(old)
  await session(first).move(returning, 'concede')
  for (const choices of [{}, options]) {
    const rematch = await returning.send('rematch', { match: first, ...choices })
    const deal = await session(rematch).watch(returning)
    assert.equal(deal.cardBacks?.corp, 'Classic')
    assert.equal(deal.cardAnimations, undefined)
  }
  const tape = await returning.send('replay', { match: first, perspective: 'corp' })
  assert.equal(tape.cardBacks.corp, 'Orbit')
  assert.deepEqual(tape.cardAnimations, { corp: owned })

  const user = 'NewPlayer'
  const signup = await b('register', { ...await verifiedSignup(db, user), password: 'Nights in New Angeles',
    data: { cardAnimations, rewards: options.rewards } }, cookie)
  assert.equal(signup.status, 200)
  assert.deepEqual(signup.value.data, { cardAnimations: owned })
  const player = await left.signed(user, signup.cookie)
  await session(next).watch(player)
  assert.deepEqual(player.lobby().rewards, ['bull_run'])
  const rematch = await player.send('rematch', { match: first, ...options })
  const personal = await session(rematch).watch(player)
  assert.equal(personal.cardBacks?.corp, 'Koi')
  assert.deepEqual(personal.cardAnimations, { corp: owned })
  const save = (data: object) => a('profile', { user, version: 1, data }, signup.cookie)
  assert.equal((await save({ cardAnimations, rewards: options.rewards })).status, 400)
  assert.equal((await save({ cardStyles: { unlocked: ['overdrive_probe'], equipped: [] } })).status, 400)
  assert.equal((await save({ cardAnimations: {} })).status, 200)
  assert.deepEqual(await playerRewards(db, seats.corp.owner), ['bull_run'])
})

test('Security IV Headquarters wins grant permanent Overdrive from live and retained results', async t => {
  const { db } = await testDB(t)
  const start = planHeist('docklands_pass', 4, 4)
  let heist = nextHeist({ ...start, bonus: true }, raid(start)!.loot)
  while (heist.job !== 'hq') heist = nextHeist(heist)
  const win = { heist, winner: 'runner' as const }
  const expected = overdriveRewards(win).sort()
  assert(expected.length > 0)
  await db.query(originalGameSchema)
  await db.query("INSERT INTO matches VALUES ('a','AI','old',$1),('b','AI','other',$2)",
    [JSON.stringify(win), JSON.stringify({ ...win, winner: 'corp' })])
  await initializeDatabase(db, (await db.query('SELECT current_user AS role')).rows[0].role)
  assert.deepEqual(await playerRewards(db, 'old'), expected)
  assert.deepEqual(await playerRewards(db, 'other'), [])

  const store = matchStore(db)
  const heistSeed = 'rewards'
  const { corp, runner, setup } = heistDeal(heist, heistSeed)
  const m = await store.create({
    corp: { owner: 'AI', name: 'Corp', ready: true, deck: corp },
    runner: { owner: 'new', name: 'Runner', ready: true, deck: runner },
  }, 'Heist', { heist, heistSeed, setup, level: 2 })
  await store.write(() => store.move(m, 'corp', 'concede'))
  assert.deepEqual(await playerRewards(db, 'new'), expected)
  assert.deepEqual(m.rewards?.runner?.sort(), expected)
  const again = await store.create(m.seats, 'Heist', { heist, heistSeed, setup, level: 2 })
  await store.write(() => store.move(again, 'corp', 'concede'))
  assert.equal(again.rewards, undefined)
})
