// Follow the server's guided moves on the real board. No accounts or saves.
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { course } from '../../story/course.ts'
import { lessons } from '../../story/lessons.ts'
import { snapshot } from '../../server/model.ts'
import { startSolo } from '../../server/solo.ts'
import { browser, tablePage } from './browserTable.mjs'

async function play(e, {p, press, sent}) {
  const lesson = lessons[e.key]
  const create = (seats, title, options) => ({
    ...options, seats, title, seed: lesson.seed, id: e.key, chat: [], votes: [], shares: [],
  })
  const {match} = await startSolo({create}, {start() {}}, {owner: 'learner'}, {
    side: e.side, runId: 'lessons', level: 0, lesson: e.key,
  })
  const g = new Match(match.seed, match.seats.corp.deck, match.seats.runner.deck, match.mission)
  for (const [i, step] of lesson.steps.entries()) {
    const side = g.actingSeat
    const a = step.pick(g.project(side))
    assert(a)
    if (side !== e.side) {
      g.record(side, a.key)
      continue
    }
    const s = snapshot({...match, lessonPos: i, revision: i}, side, {frame: g.frame(), rev: i})
    assert.equal(s.instruction?.key, a.key)
    await p.evaluate(s => window.show(s.view, s.brief.id, s.step, s), s)
    if (step.keep) {
      for (const name of ['Unity', 'Carmen'])
        await press(p.locator('.markDiscard[aria-label^="Discard ' + name + '"]').first())
    }
    if (process.env.SHOTS && lesson.openHands) {
      await p.waitForTimeout(650)
      await p.screenshot({path: process.env.SHOTS + '/' + e.key + '-' + p.viewportSize().width + '-' + i + '.png'})
    }
    for (let n = 0; n < 4 && !(await sent()).length; n++) {
      const target = p.locator('button[data-guide]:visible').first()
      await press(target).catch(err => { throw Error(e.key + ' · ' + step.title + ' · ' + err.message) })
    }
    const moves = await sent()
    assert.equal(moves.length, 1, e.key + ' · ' + step.title)
    assert.equal(moves[0].key, a.key)
    g.record(side, a.key, moves[0].plan)
  }
  assert.equal(g.winner, e.setup === 'starter' || e.key === 'runnerTerms' ? undefined : e.side)
}

try {
  await Promise.all([[1440, 900], [390, 844], [568, 320]].map(async ([w, h]) => {
    const page = await tablePage(w, h)
    for (const e of course) {
      await play(e, page)
      console.log(w, e.key)
    }
    assert.deepEqual(page.errors, [])
    await page.p.close()
  }))
} finally { await browser.close() }
