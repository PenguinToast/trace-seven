import { examples } from './examples.ts'
import { cards } from '../../catalog.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { cardMention, english } from '../../engine/messages.ts'
import { compactView, restoreView } from '../../engine/recordedMessages.ts'
import { projectStep } from '../../ui/table/logHistory.ts'
import { logReceipts } from '../../ui/table/logReceipts.ts'

const samples = examples('hostLog')

test('Hosted virus receipts keep the original position and what each viewer knew before swapping and rezzing ice', () => {
  const firstSlot = 'R&D · ice 2', secondSlot = 'HQ · ice 1'
  const before = samples.frame('hosted-virus-receipts-keep-the/before')
  const hidden = samples.frame('hosted-virus-receipts-keep-the/hidden')
  const moved = samples.frame('hosted-virus-receipts-keep-the/moved')
  const visible = samples.frame('hosted-virus-receipts-keep-the/visible')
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
      assert.equal(!!cardMention(message, cards.vertigo), disclosed)
      if (!disclosed) assert.doesNotMatch(JSON.stringify(receipt), /vertigo/i)
      assert.equal(english(message), 'Hosted on ' + (disclosed ? 'Vertigo · ' : '') + (i ? secondSlot : firstSlot))
    }
  }
})
