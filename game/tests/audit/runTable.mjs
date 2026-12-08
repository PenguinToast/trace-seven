import assert from 'node:assert/strict'
import { privateBoard } from '../../server/model.ts'
import { tablePage } from './browserTable.mjs'
export { browser } from './browserTable.mjs'

// Keep both seats mounted across a handoff. Never render the acting seat's
// private options on the waiting player's table.
export async function runTable(g, width = 1440, height = width === 1440 ? 900 : width === 568 ? 320 : 844) {
  const id = crypto.randomUUID()
  let revision = 0
  const seats = {}
  for (const side of ['runner', 'corp']) {
    const {p, press, sent, errors} = await tablePage(width, height)
    const view = () => privateBoard(g.project(side), side)
    const control = target => typeof target === 'string' ? p.locator(target) : target
    seats[side] = {
      p, view, errors, sent, press: target => press(control(target)),
      async openLog() {
        await this.press(p.locator('.desk .compactLog:visible, .desk .logLink:visible').first())
        const log = p.locator('.matchEvents')
        await log.waitFor()
        return log
      },
      async receipts() {
        const log = await this.openLog()
        const details = log.locator('.eventDetailMode')
        if (await details.getAttribute('aria-pressed') === 'false') await this.press(details)
        const receipts = await log.locator('.eventReceipt').allInnerTexts()
        await p.keyboard.press('Escape')
        await log.waitFor({ state: 'hidden' })
        return receipts
      },
      async show() {
        await p.evaluate(s => window.show(s.view, s.id, s.revision), {view: view(), id, revision})
      },
      async update() {
        const moves = await sent()
        assert.equal(moves.length, 1)
        g.apply(side, moves[0].key, moves[0].plan)
        await show()
      },
      async click(target) {
        await this.press(target)
        await this.update()
      },
      async pick(test) {
        const action = view().actions.find(test)
        assert(action, side + ' ' + JSON.stringify(view().actions))
        const find = () => p.locator('[data-action="' + action.key + '"]:visible').last()
        if (!(await find().count()) && action.card)
          await this.press(p.locator('[data-uid="' + action.card + '"].face').first())
        if (!(await sent()).length) await this.press(find())
        // A burst of taps as an install picker closes can land on a
        // breaker below it. Review the break in the panel in that case.
        if (!(await sent()).length && action.dynamic === 'auto-pump-and-break')
          await this.press(p.locator('.task [data-action="' + action.key + '"]'))
        await this.update()
      },
    }
  }
  async function show() {
    revision++
    await Promise.all(Object.values(seats).map(seat => seat.show()))
  }
  await show()
  return { ...seats, show, acting: () => seats[g.actingSeat], async close() {
    await Promise.all(Object.values(seats).map(seat => seat.p.close()))
    for (const seat of Object.values(seats)) assert.deepEqual(seat.errors, [])
  }}
}
