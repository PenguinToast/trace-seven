// Follow the server's guided moves on the real board. No accounts or saves.
import assert from 'node:assert/strict'
import { deal } from '../../server/recording.ts'
import { course } from '../../story/course.ts'
import { lessons } from '../../story/lessons.ts'
import { snapshot } from '../../server/model.ts'
import { startSolo } from '../../server/solo.ts'
import { browser, tablePage } from './browserTable.mjs'

async function play(e, {p, press, sent, touch}) {
  const lesson = lessons[e.key]
  const create = (seats, title, options) => ({
    ...options, seats, title, seed: lesson.seed, setup: lesson.setup, id: e.key, branch: 0, chat: [], votes: [], shares: [],
  })
  const {match} = await startSolo({create}, {start() {}}, {owner: 'learner'}, {
    side: e.side, runId: 'lessons', level: 0, lesson: e.key,
  })
  const g = deal(match)
  let partial = false
  for (let i = 0, revision = 0; i < lesson.steps.length; i++, revision++) {
    const step = lesson.steps[i]
    const side = g.actingSeat
    const a = step.pick(g.project(side))
    assert(a)
    if (step.prelude) {
      g.apply(side, a.key)
      continue
    }
    const s = snapshot({...match, lessonPos: i, revision}, e.side, {frame: g.frame(), rev: revision})
    await p.evaluate(s => window.show(s.view, s.brief.id, s.step, s), s)
    if (side !== e.side) {
      g.apply(side, a.key)
      continue
    }
    assert.equal(s.instruction?.key, a.key)
    if (step.practice) {
      assert.equal(await p.locator('button[data-guide]:visible').count(), 0, step.title)
      // Try a partial break on the phone. Return to the same practice
      // step for the remaining line and use the hint to finish it.
      if (a.id === 'carmen' && p.viewportSize().width === 390 && !partial) {
        assert.equal(await p.locator('.breakPicker button.subRow').count(), 2)
        await press(p.locator('.breakPicker button[data-sub="0"]'))
        await press(p.locator('.breakPicker .breakConfirm'))
        const moves = await sent()
        assert.equal(moves.length, 1)
        assert.deepEqual(moves[0].plan.breakPlan.subs, [0])
        assert.ok(s.instruction.alternatives.includes(moves[0].key))
        g.apply(side, moves[0].key, moves[0].plan)
        partial = true
        i--
        continue
      }
      await press(p.locator('.task .hintTool'))
    }
    if (['credit', 'draw', 'remove-tag', 'purge'].includes(a.kind) && !a.emptyPurge) {
      const offered = p.locator('.basicActions button:enabled')
      assert.equal(await offered.count(), 1, step.title)
      assert.equal(await offered.getAttribute('data-action'), a.key)
      assert.ok(await offered.getAttribute('data-guide'))
    }
    if (step.keep) {
      for (const name of ['Unity', 'Carmen'])
        await press(p.locator('.markDiscard[aria-label^="Discard ' + name + '"]').first())
    }
    if (process.env.SHOTS && lesson.openHands) {
      await p.waitForTimeout(650)
      await p.screenshot({path: process.env.SHOTS + '/' + e.key + '-' + p.viewportSize().width + '-' + i + '.png'})
    }
    // Take the first run while HQ appears. Waiting for a stable target
    // here would hide a moving hand intercepting the learner's tap.
    if (e.key === 'firstRun' && a.kind === 'run') {
      const r = await p.locator('button[data-guide]:visible').first().boundingBox()
      const x = r.x + r.width / 2, y = r.y + r.height / 2
      if (touch) await p.touchscreen.tap(x, y)
      else await p.mouse.click(x, y)
      assert.equal((await sent())[0]?.key, a.key, 'Run HQ during reveal')
    }
    for (let n = 0; n < 4 && !(await sent()).length; n++) {
      const target = p.locator('button[data-guide]:visible').first()
      await press(target).catch(err => { throw Error(e.key + ' · ' + step.title + ' · ' + err.message) })
    }
    const moves = await sent()
    assert.equal(moves.length, 1, e.key + ' · ' + step.title)
    assert.equal(moves[0].key, a.key)
    g.apply(side, a.key, moves[0].plan)
  }
  assert.equal(g.winner, e.setup === 'starter' || e.key === 'runnerTerms' ? undefined : e.side)
}

try {
  await Promise.all([[1440, 900], [390, 844], [568, 320]].map(async ([w, h]) => {
    const page = await tablePage(w, h, !process.env.STILL)
    for (const e of course) {
      await play(e, page)
      console.log(w, e.key)
    }
    assert.deepEqual(page.errors, [])
    await page.p.close()
  }))
} finally { await browser.close() }
