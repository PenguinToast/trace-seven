// Compare the learner's signed offers with the independent course selectors.
// Count events again on the issued replay. Run from game/
// ./postgres run node --experimental-strip-types rust/checkLessons.mjs --debug
import assert from 'node:assert/strict'
import { resolve } from 'node:path'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { campaign } from './campaign.mjs'
import { openReplay } from '../ui/table/replayFile.ts'
import { matchStats } from '../ui/table/matchStats.ts'
import { library } from '../lists.ts'
import { rival } from '../protocol.ts'
import { course } from '../story/course.ts'
import { getChapter } from '../story/index.ts'
import { walkLesson } from '../tests/audit/lessonMatch.mjs'
import { localServer, testDB } from '../tests/server/testServer.ts'
import { soloSession } from './soloSession.mjs'

const game = fileURLToPath(new URL('../', import.meta.url))
const local = 'postgresql://nr_game@localhost:55431/netrunner?host=' +
  Buffer.from(game + '.postgres').toString('hex').replace(/../g, '%$&')
if (process.env.TEST_DATABASE_URL || process.env.DATABASE_URL !== local)
  throw Error('Run ./postgres run with DATABASE_URL and TEST_DATABASE_URL unset on this checkout.')
process.env.TRACE7_SERVER = resolve(process.env.CARGO_TARGET_DIR || resolve(game, 'rust/target'), process.argv[2] === '--debug' ? 'debug' : 'release', 'trace7-server')

test('native scripted lessons follow the course and publish accurate scorecards', { timeout: 90000 }, async t => {
  const db = await testDB(t)
  const server = await localServer(t, { PATH: '/usr/bin:/bin', DATABASE_URL: db.url }, db)
  for (const exercise of course) await t.test(exercise.key, async () => {
    const p = await server.peer(exercise.key.toLowerCase())
    try {
      const { brief } = await walkLesson(p, exercise)
      if (!brief.winner) return
      const match = brief.id
      const replay = await p.send('replay', { match, perspective: exercise.side, formatVersion: 3, stats: true })
      const { tape, opponentClicks } = await openReplay(replay)
      assert.equal(tape.views.at(-1).winner, exercise.side)
      const { agendas, ...expected } = matchStats(tape, opponentClicks)
      assert.equal(brief.totalsPending, undefined)
      assert.deepEqual(brief.totals, expected)
      const result = await p.send('matchTotals', { match, branch: brief.branch })
      assert.deepEqual(result, expected)
    } finally { p.ws.close() }
  })
})

test('campaign journal selects the trusted seat, decks and goal on each path', { timeout: 90000 }, async t => {
  const db = await testDB(t)
  const server = await localServer(t, { PATH: '/usr/bin:/bin', DATABASE_URL: db.url }, db)
  let player
  t.after(() => player?.ws.close())
  for (const [i, item] of campaign().entries()) await t.test(item.chapter + ' ' + item.corp + ' vs ' + item.runner, async () => {
    const { chapter, side, flags, mission, corp, runner, fullGame } = item
    if (i % 4 === 0) {
      player?.ws.close()
      player = await server.peer('journal' + i)
    }
    const match = await player.send('solo', {
      chapter, flags, level: 0, runId: 'campaign', side: rival(side), opponentSteps: true,
      mission: 'client-overrides-ignored', enemy: 'invalid',
    })
    const { brief, view, decklist } = await soloSession(match).watch(player)
    if (i === 0) {
      const attempt = { runId: 'campaign', chapter }
      assert.equal((await player.send('chapterAttempt', attempt)).id, match)
      assert.equal(await player.send('chapterAttempt', { ...attempt, runId: 'different' }), null)
      const rival = await server.peer('outsider')
      try {
        assert.equal(await rival.send('chapterAttempt', attempt), null)
      } finally {
        rival.ws.close()
      }
    }
    assert.equal(brief.side, side)
    assert.equal(brief.title, getChapter(chapter, flags).title)
    assert.equal(brief.mission, mission)
    assert.equal(!!brief.fullGame, fullGame)
    assert.equal(brief.campaign, 'second-shift')
    assert.deepEqual(brief.storyFlags, flags)
    assert.equal(view.mission?.id, fullGame ? undefined : mission)
    assert.deepEqual(decklist, library[item[side]].cards)
    assert.equal(view.corp.identity.id, library[corp].identity)
    assert.equal(view.runner.identity.id, library[runner].identity)
    assert.ok(view[rival(side)].hand.every(c => !c.id))
  })
})
