import assert from 'node:assert/strict'
import test from 'node:test'
import { swapIce } from '../../engine/cards/shared/ice.ts'
import { cardMention, english } from '../../engine/messages.ts'
import { compactView, restoreView } from '../../engine/recordedMessages.ts'
import { projectStep } from '../../ui/table/logHistory.ts'
import { logReceipts } from '../../ui/table/logReceipts.ts'
import { add, exercise, fixture, install, pick } from '../rulings/corpRulingsHelpers.ts'

test('Hosted virus receipts keep the original position and what each viewer knew before swapping and rezzing ice', () => {
  const g = fixture(true)
  install(g, 'whitespace', 'rd')
  const host = install(g, 'vertigo', 'rd')
  const other = install(g, 'palisade', 'hq')
  const firstSlot = english(g.hiddenMessage(host))
  assert.equal(firstSlot, 'R&D · ice 2')
  const before = g.frame()
  const attach = () => exercise(g.install(add(g, 'botulus')), d => pick(d, host))
  attach()
  const hidden = g.frame()
  swapIce(g, host, other, 'runner')
  exercise(g.rez(host))
  const secondSlot = english(g.hiddenMessage(host))
  assert.equal(secondSlot, 'HQ · ice 1')
  const moved = g.frame()
  attach()
  const visible = g.frame()
  for (const seat of ['corp', 'runner', 'spectator'] as const) {
    const views = [before, hidden, moved, visible].map(f => restoreView(JSON.parse(JSON.stringify(compactView(f[seat]!)))))
    const steps = views.slice(1).map((v, i) => projectStep(views[i], v, i + 1, 'history'))
    const lines = steps.flatMap(step => step.lines)
    const details = logReceipts(lines, views.at(-1)!.logCount, steps.map(step => step.batch).reverse())
    const installs = lines.flatMap((line, i) => line.raw === 'Runner installs Botulus' ? [details.get(i + 1)![0]] : [])
    assert.equal(installs.length, 2)
    for (const [i, receipt] of installs.entries()) {
      const row = receipt.rows.find(r => r.label.includes('Hosted on'))!
      const message = row.inlineMessage ?? row.labelMessage!
      const disclosed = i > 0 || seat === 'corp'
      assert.equal(!!cardMention(message, host.card), disclosed)
      if (!disclosed) assert.doesNotMatch(JSON.stringify(receipt), /vertigo/i)
      assert.equal(english(message), 'Hosted on ' + (disclosed ? 'Vertigo · ' : '') + (i ? secondSlot : firstSlot))
    }
  }
})
