import assert from 'node:assert/strict'
import test from 'node:test'
import { campaignId, type Brief } from '../../protocol.ts'
import { homeActivity } from '../../ui/homeActivity.ts'
import type { Save } from '../../ui/campaign/save.ts'

const save: Save = { id: 'current', number: 1, flags: {}, line: 0, phase: 'opening' }
function game(id: string, at: number, extra: Partial<Brief> = {}): Brief {
  return { id, title: id, at, revision: 1, branch: 0, side: 'runner', shared: false, share: false, rematch: false, ...extra }
}

test('guided lessons stay outside the mode strip, including lessons played on campaign boards', () => {
  const theft = game('theft', 1, { runId: 'lessons', lesson: 'firstRun', winner: 'runner' })
  const protect = game('protect', 2, { runId: 'lessons', lesson: 'corpIntro', side: 'corp', chapter: 4, campaign: campaignId })
  const tutorial = homeActivity([theft, protect], save, 0)
  assert.equal(tutorial.lastMode, undefined)
  assert.equal(tutorial.learning, protect)
  assert.equal(tutorial.completed, 1)
  assert.equal(tutorial.resume, undefined)
  assert.equal(tutorial.skirmish, undefined)
  assert.equal(homeActivity([protect, game('p', 1, { puzzle: 'cover-charge' })], save, 0).lastMode, 'puzzles')
  assert.equal(homeActivity([], { ...save, line: 1 }, 0).lastMode, 'camp')
  assert.equal(homeActivity([], save, 1).lastMode, 'heist')
})

test('a live opponent stays accessible while another mode is more recent', () => {
  const multiplayer = game('online', 1, { room: 'lobby' })
  const campaign = game('current', 2, { runId: 'current', campaign: campaignId, chapter: 1 })
  const practice = game('practice', 3, { runId: 'practice', campaign: campaignId, chapter: 1 })
  const heist = game('raid', 4, { heist: { attempt: 1 } as Brief['heist'] })
  const active = homeActivity([multiplayer, heist, campaign, practice], { ...save, phase: 'brief' }, 0, heist)
  assert.equal(active.lastMode, 'heist')
  assert.equal(active.resume, multiplayer)
  assert.equal(active.online, multiplayer)
  assert.equal(active.campaign, campaign)
  assert.equal(active.skirmish, undefined)
  assert.equal(homeActivity([heist], save, 1).resume, undefined)
})

test('rematch follows the latest playable Skirmish and leaves older open games resumable', () => {
  const older = game('paused', 1)
  const latest = game('last', 2, { winner: 'corp' })
  const games = [older, latest, game('expired', 3, { winner: 'corp', replayExpired: true }),
    game('old story', 4, { chapter: 2 }), game('guest', 5, { room: 'gone', guestExpiresAt: 1 })]
  const active = homeActivity(games, save, 0)
  assert.equal(active.skirmish, latest)
  assert.equal(active.resume, older)
  assert.equal(active.lastMode, 'practice')
  assert.equal(homeActivity(games.slice(2), save, 0).skirmish, undefined)
})
