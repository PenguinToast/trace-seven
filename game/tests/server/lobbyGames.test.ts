import assert from 'node:assert/strict'
import test from 'node:test'
import { campaignId, matchPageSize, type Brief } from '../../protocol.ts'
import { lobbyGames } from '../../server/lobbyGames.ts'
import { courseProgress } from '../../story/course.ts'

test('a large archive preserves play, rematch offers and progression in the initial lobby', () => {
  let at = Date.now()
  function game(id: string, extra: Partial<Brief> = {}): Brief {
    return {
      id, title: id, at: at--, revision: 10, branch: 0, side: 'corp', winner: 'runner',
      shared: false, share: false, rematch: false, ...extra,
    }
  }
  const recent = Array.from({ length: matchPageSize }, (_, i) => game(String(i)))
  const offer = { room: 'table', opponent: { name: 'Guest', share: false, rematch: true } }
  const lesson = { runId: 'lessons', lesson: 'corpGame', reason: 'Agenda points' } as const
  const games = [
    ...recent,
    game('active', { winner: undefined }),
    game('offer', offer),
    game('closedOffer', { ...offer, replayExpiresAt: 1 }),
    game('retry', { puzzle: 'puzzle' }),
    game('solved', { puzzle: 'puzzle', solved: true, replayExpired: true }),
    game('practice', { campaign: campaignId, chapter: 4, runId: 'practice' }),
    game('story', { campaign: campaignId, chapter: 4, runId: 'current' }),
    game('olderStory', { campaign: campaignId, chapter: 4, runId: 'previous' }),
    game('latestLesson', lesson),
    game('priorLesson', lesson),
    game('firstLesson', lesson),
    game('corpWin', { winner: 'corp', replayExpired: true }),
    game('runnerWin', { side: 'runner', runId: 'lessons', lesson: 'runnerIntro', replayExpired: true }),
    ...Array.from({ length: 2000 }, (_, i) => game('archived' + i, { winner: 'corp', replayExpired: true })),
  ]
  const lobby = lobbyGames(games)
  assert.deepEqual(lobby.slice(0, recent.length), recent)
  assert.deepEqual(lobby.slice(recent.length).map(g => g.id), [
    'active', 'offer', 'retry', 'solved', 'story', 'latestLesson', 'corpWin', 'runnerWin',
  ])
  // A normal starter defeat completes the lesson. Reopening the most
  // recent such game still leaves evidence of the previous finish.
  lobby.find(g => g.id === 'latestLesson')!.winner = undefined
  assert.deepEqual(courseProgress(lobbyGames(games)), courseProgress(games))
})

test('keep only the last replayable Skirmish beyond the first page for a home rematch', () => {
  const result: Brief = {
    id: 'last', title: 'Skirmish', at: 2, revision: 5, branch: 0, side: 'runner', winner: 'corp',
    shared: false, share: false, rematch: false,
  }
  const recent = Array.from({ length: matchPageSize }, (_, i) => ({
    ...result, id: 'table-' + i, room: 'club', at: 1000 - i,
  }))
  const games = [...recent, { ...result, id: 'expired', replayExpired: true, at: 3 }, result, { ...result, id: 'older', at: 1 }]
  assert.deepEqual(lobbyGames(games).slice(matchPageSize), [result])
})
