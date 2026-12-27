// Run in an isolated checkout via ./postgres run node --experimental-strip-types tests/audit/lessonSequences.mjs.
import assert from 'node:assert/strict'
import { localServer } from '../server/testServer.ts'
import { course } from '../../story/course.ts'
import { lessons } from '../../story/lessons.ts'
import { walkLesson } from './lessonMatch.mjs'
import { browser, tablePage } from './browserTable.mjs'

async function play(player, e, {p, press, sent, touch}) {
  const lesson = lessons[e.key]
  let partial = false
  await walkLesson(player, e, async (s, i, a) => {
    const step = lesson.steps[i]
    await p.evaluate(s => window.show(s.view, s.brief.id, s.step, s), s)
    if (!a) return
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
        partial = true
        return { ...moves[0], repeat: true }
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
    return moves[0]
  })
}

const cleanup = []
try {
  const server = await localServer({ after: f => cleanup.push(f) })
  await Promise.all([[1440, 900], [390, 844], [568, 320]].map(async ([w, h]) => {
    const page = await tablePage(w, h, !process.env.STILL)
    for (const e of course) {
      const player = await server.peer('guide' + w + e.key.toLowerCase())
      try { await play(player, e, page) } finally { player.ws.close() }
      console.log(w, e.key)
    }
    assert.deepEqual(page.errors, [])
    await page.p.close()
  }))
} finally {
  await browser.close()
  for (const f of cleanup.reverse()) await f()
}
