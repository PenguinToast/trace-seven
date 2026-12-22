import assert from 'node:assert/strict'
import test from 'node:test'
import { cardPrintings } from '../../poolPrintings.ts'
import { campaignId, matchPageSize, type Brief, type MatchHistoryPage } from '../../protocol.ts'
import { matchStore } from '../../server/matchStore.ts'
import { localServer, peerSeat, session, type Peer } from './testServer.ts'

const page = (p: Peer, query = '', status = 0, page = 0): Promise<MatchHistoryPage> =>
  p.send('matchHistory', { query, status, page })

test('history keeps expired totals seat-specific and resolves current public links without disclosing private pins', async t => {
  const { db, peer } = await localServer(t)
  const left = await peer('SeatedCorp'), right = await peer('SeatedRunner')
  const corp = peerSeat(left.token), runner = peerSeat(right.token)
  const identity = 'jinteki_personal_evolution', code = cardPrintings[identity]![0].code
  const m = {
    id: 'expired', title: 'Saved result', at: 1, room: 'gone', winner: 'runner', seats: { corp, runner },
    branch: 2, revision: 12, replayExpired: true, votes: ['runner'], shares: ['corp'], grantedView: 'corp',
    identities: { corp: identity, runner: 'other' }, printings: { [identity]: code, abagnale: 'private-pin' },
    scorecards: { branch: 2, corp: { corp: { draws: 8 }, runner: {} }, runner: { corp: {}, runner: { spent: 7 } } },
    seed: 'private-seed', messages: [{ text: 'private-message' }],
  }
  await db.query('INSERT INTO matches(id,c,r,data) VALUES ($1,$2,$3,$4)', [m.id, corp.owner, runner.owner, m])
  await db.query('INSERT INTO player_cards(owner,privacy,revision,link_key) VALUES ($1,$2,1,$3)',
    [runner.owner, { audience: 'public' }, 'current-link'])
  for (const [p, side] of [[left, 'corp'], [right, 'runner']] as const) {
    const game = (await page(p)).games[0]
    assert.equal(game.replayExpired, true)
    assert.equal(game.grantedView, undefined)
    assert.equal(game.opponent?.rematch, false)
    assert.equal(game.opponent?.profileKey, p === left ? 'current-link' : undefined)
    assert.deepEqual(game.totals, m.scorecards[side])
    assert.deepEqual(game.identityPrintings, { [identity]: code })
    assert.doesNotMatch(JSON.stringify(game), /private-|scorecards|seats/)
  }
  await db.query('UPDATE player_cards SET privacy=$1 WHERE owner=$2', [{ audience: 'link' }, runner.owner])
  assert.equal((await page(left)).games[0].opponent?.profileKey, undefined)
  await db.query('UPDATE matches SET data=$1 WHERE id=$2', [{ ...m, branch: 3 }, m.id])
  assert.equal((await page(right)).games[0].totals, undefined)
})

test('history pages cover the whole archive, search seat-visible fields and refresh across connections', async t => {
  const { peer, db } = await localServer(t)
  const player = await peer('a'), rival = await peer('Renee')
  const room = await player.send('room', { format: 'starter', side: 'corp' })
  await rival.send('join', { room, side: 'runner' })
  for (const p of [player, rival]) await p.send('ready', { room, ready: true })
  const { match } = await player.send('inspect', { room })
  await session(match).move(player, 'concede')

  const store = matchStore(db)
  const old = await store.get('matches', match)
  old.at = 1
  old.seats.runner.name = 'Renée' // Older seats allowed accented names.
  await store.save(old)
  const active = await player.send('solo', { side: 'corp', runId: 'lessons', lesson: 'corpIntro', level: 0 })
  await player.send('solo', { puzzle: 'pocket-change' })
  // Expired chapter results need neither decks nor steps. Identical start
  // times straddle the page boundary and require a stable tie-breaker.
  const archived = Array.from({ length: matchPageSize }, (_, i) => 'chapter-' + String(i).padStart(3, '0'))
  const { corp } = old.seats
  for (const id of archived) {
    await store.save({
      id, title: 'Chapter', at: 2, revision: 1, branch: 0, winner: 'runner', replayExpired: true,
      campaign: campaignId, chapter: 4, runId: 'older-run', reason: 'Agenda points',
      seats: { corp: { ...corp, deck: undefined }, runner: { owner: 'AI', name: 'AI', ready: false } },
      head: -1, seed: '', version: old.version, memory: {}, shares: [], votes: [],
    })
  }
  const owner = await peer('a'), stranger = await peer('c')
  const first = await page(owner)
  assert.ok(!owner.lobby().games.some((g: Brief) => g.id === match))
  assert.deepEqual(first.counts, [matchPageSize + 2, 1, matchPageSize + 1, 0])
  assert.equal(first.games.length, matchPageSize)
  const last = await page(owner, '', 0, 20)
  assert.equal(last.page, 1)
  assert.deepEqual([...first.games, ...last.games].map(g => g.id), [active, ...archived.toReversed(), match])
  assert.deepEqual((await page(owner, '', 1)).games.map(g => g.id), [active])
  const found = await page(owner, 'renee syndicate defeat', 2)
  assert.deepEqual(found.counts, [1, 0, 1, 0])
  assert.equal(found.games[0].id, match)
  assert.equal(found.games[0].opponent?.name, 'Renée')
  assert.equal(found.games[0].side, 'corp')
  assert.ok(!JSON.stringify(found).includes(old.seed))
  assert.ok(!JSON.stringify(found).includes('offworld_office'))
  assert.equal((await page(owner, 'offworld')).counts[0], 0)
  assert.equal((await page(rival, 'victory')).games[0].side, 'runner')
  assert.deepEqual((await page(stranger)).counts, [0, 0, 0, 0])

  const attempt = { runId: 'older-run', chapter: 4 }
  assert.equal((await owner.send('chapterAttempt', attempt)).id, archived.at(-1))
  assert.equal(await rival.send('chapterAttempt', attempt), null)

  // A rematch vote can change the visible summary without a new board
  // revision or a notification from this server.
  old.votes.push('runner')
  await store.save(old)
  assert.equal((await page(owner, 'renee')).games[0].opponent?.rematch, true)

  // A second device starts a game between page requests. Traversing the
  // original list still yields every game once, including tied timestamps.
  const newer = await player.send('solo', { side: 'corp', runId: 'lessons', level: 0 })
  const next = await owner.send('matchHistory', { query: '', status: 0, page: 1, asOf: first.asOf })
  assert.deepEqual(next.counts, first.counts)
  assert.deepEqual(next.games.map((g: Brief) => g.id), last.games.map(g => g.id))
  assert.equal((await page(owner)).games[0].id, newer)
  await assert.rejects(owner.send('matchHistory', { query: '', status: 0, page: 1, asOf: -1 }))
})
