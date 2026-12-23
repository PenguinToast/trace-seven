// Walk each guided lesson against the independent TypeScript rules and
// lesson selectors. Only test fixtures import JavaScript. Run from game/
// ./postgres run node --experimental-strip-types rust/checkLessons.mjs --debug
import assert from 'node:assert/strict'
import { resolve } from 'node:path'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { campaign } from './campaign.mjs'
import { advanceTotals, finishTotals } from '../engine/matchStats.ts'
import { playedMove } from '../engine/playbackMove.ts'
import { library } from '../lists.ts'
import { rival } from '../protocol.ts'
import { lessonStep } from '../server/model.ts'
import { deal } from '../server/recording.ts'
import { course } from '../story/course.ts'
import { getChapter } from '../story/index.ts'
import { lessons } from '../story/lessons.ts'
import { localServer, testDB } from '../tests/server/testServer.ts'
import { soloSession } from './soloSession.mjs'

const game = fileURLToPath(new URL('../', import.meta.url))
const local = 'postgresql://nr_game@localhost:55431/netrunner?host=' +
  Buffer.from(game + '.postgres').toString('hex').replace(/../g, '%$&')
if (process.env.TEST_DATABASE_URL || process.env.DATABASE_URL !== local)
  throw Error('Run ./postgres run with DATABASE_URL and TEST_DATABASE_URL unset on this checkout.')
process.env.TRACE7_SERVER = resolve(game, 'rust/target', process.argv[2] === '--debug' ? 'debug' : 'release', 'trace7-server')

function reference({ key, side, setup, chapter }) {
  const lesson = lessons[key]
  setup ??= getChapter(chapter)
  const other = rival(side)
  const deck = library[setup === 'starter' ? 'starter-' + side : setup.deck]
  const base = library[setup === 'starter' ? 'starter-' + other : setup.enemyDeck]
  const opponent = lesson.opponent?.(base) ?? base
  return {
    id: 'reference', branch: 0, revision: 0, level: 0, runId: 'lessons', lesson: key,
    chapter, campaign: chapter ? 'second-shift' : undefined, setup: lesson.setup,
    mission: setup !== 'starter' && !lesson.decksOnly ? setup.mission : undefined,
    seed: lesson.seed, seats: { [side]: { owner: 'student', deck }, [other]: { owner: 'AI', deck: opponent } },
  }
}

// Capabilities and physical piece handles are independently allocated.
function instruction(cue, view) {
  if (!cue) return
  const describe = key => {
    const { kind, id, server, mode, answer } = view.actions.find(a => a.key === key)
    return { kind, id, server, mode, answer }
  }
  return JSON.parse(JSON.stringify({ ...cue, key: describe(cue.key), alternatives: cue.alternatives?.map(describe) }))
}
function plan(keep, view) {
  if (!keep) return {}
  const hand = view[view.side].hand
  return { discards: keep.map(id => hand.find(c => c.id === id).uid) }
}

test('native scripted lessons match the TypeScript course', { timeout: 90000 }, async t => {
  const db = await testDB(t)
  const server = await localServer(t, { PATH: '/usr/bin:/bin', DATABASE_URL: db.url }, db)
  for (const exercise of course) await t.test(exercise.key, async () => {
    const { key, side } = exercise
    const lesson = lessons[key]
    const table = reference(exercise)
    const original = deal(table)
    let stats = advanceTotals(undefined, original.project(side), { kind: 'opening' })
    const p = await server.peer(key.toLowerCase())
    try {
      const match = await p.send('solo', { runId: 'lessons', lesson: key, side, level: 0, opponentSteps: true })
      const { watch, stamp } = soloSession(match)
      let s = await watch(p)
      assert.equal(s.brief.lesson, key)
      for (const [pos, cue] of lesson.steps.entries()) {
        table.lessonPos = pos
        const acting = original.actingSeat
        const v = original.project(acting)
        const action = cue.pick(v)
        assert.ok(action, key + ' reference step ' + pos)
        if (s.step === pos) {
          assert.equal(s.view.decision, acting)
          assert.equal(s.independent, false)
          const other = rival(side)
          if (lesson.openHands) {
            assert.equal(s.openHands, true)
            assert.deepEqual(s.view[other].hand.map(c => c.id), original.project(other)[other].hand.map(c => c.id))
            assert.deepEqual(s.lessonBoard, lesson.steps.slice(0, pos + 1).flatMap(step => step.reveal ?? []))
          } else {
            // Access and other card effects can reveal a card in HQ.
            const known = view => view[other].hand.map(c => c.id).filter(Boolean).sort()
            assert.deepEqual(known(s.view), known(original.project(side)), key + ' known cards at ' + pos)
          }
          if (acting === side) {
            assert.deepEqual(instruction(s.instruction, s.view), instruction(lessonStep(table, v), v))
            const { key, keep } = s.instruction
            await p.send('move', { ...stamp(s), key: keep ? 'discard/' + key : key, ...plan(keep, s.view) })
          } else await p.send('opponentNext', stamp(s))
          s = await watch(p)
        } else assert.ok(s.step > pos && (cue.prelude || acting !== side))
        const choice = plan(cue.keep, v)
        const move = playedMove(v, action.key, choice)
        original.apply(acting, action.key, choice)
        stats = advanceTotals(stats, original.project(side), move)
      }
      assert.equal(s.brief.winner, original.winner)
      if (s.brief.winner) {
        // The finish transaction publishes the scorecard for this branch.
        const expected = finishTotals(stats)
        assert.equal(s.brief.totalsPending, undefined)
        assert.deepEqual(s.brief.totals, expected)
        const result = await p.send('matchTotals', { match, branch: s.brief.branch })
        assert.deepEqual(result, expected)
      }
      assert.ok(!s.openHands && !s.instruction)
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
