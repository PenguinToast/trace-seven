import * as L from '../../engine/logMessages.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { decks } from '../../catalog.ts'
import { collectLog, replayLogTail } from '../../logEvents.ts'

test('Large bursts and identical consecutive windows retain every event visible to the seat', () => {
  const g = new Match('logs', decks['starter-corp'], decks['starter-runner'])
  const tape = [g.frame()]
  const expected = tape[0].corp.log.slice()
  for (let i = 0; i < 65; i++) {
    g.log(L.event(L.msg('Public')))
    expected.push('Public')
    g.log(L.event(L.msg('Private')), 'runner')
  }
  g.apply('corp', 'hold')
  tape.push(g.frame())
  for (let i = 0; i < 3; i++) {
    g.log(L.event(L.msg('Public')))
    expected.push('Public')
    g.apply('corp', 'hold')
    tape.push(g.frame())
  }
  const f = g.frame()
  assert.equal(f.corp.log.length, 18)
  assert.equal(f.corp.logCount, expected.length)
  assert.equal(f.runner.logCount, expected.length + 65)
  assert.deepEqual(collectLog(tape.map((t) => t.corp)), expected)
  const privateLog = collectLog(tape.map((t) => t.runner))
  assert.equal(privateLog.filter((entry) => entry === 'Private').length, 65)
  assert.deepEqual(collectLog(tape.map((t) => t.omni!)), privateLog)
  for (const seat of ['corp', 'runner', 'omni'] as const) {
    const views = tape.map(frame => frame[seat]!)
    for (const view of views) assert.deepEqual(view.logMessages!.map(entry => entry.raw), view.log)
    const entries = collectLog(views, true)
    assert.deepEqual(entries.map(entry => entry.raw), seat === 'corp' ? expected : privateLog)
    assert.deepEqual(replayLogTail(views, views.length - 1, 1000, true).lines, entries)
    assert.ok(entries.every(entry => L.validLog(entry, entry.raw)))
  }
})

test('Older recordings merge the overlap in consecutive windows up to the replay position', () => {
  const views = [
    { log: ['Install', 'Advance'] },
    { log: ['Install', 'Advance', 'Advance'] },
    { log: ['Advance', 'Advance', 'Score'] },
    { log: ['Advance', 'Advance', 'Score'] },
  ]
  assert.deepEqual(collectLog(views.slice(0, 2)), ['Install', 'Advance', 'Advance'])
  assert.deepEqual(collectLog(views), ['Install', 'Advance', 'Advance', 'Score'])
  assert.deepEqual(replayLogTail(views, 1, 2), { lines: ['Install', 'Advance', 'Advance'], more: false })
})

test('Old windows preserve separate speakers and causes even when captions render identically', () => {
  const runner = L.runner(L.msg('Keep hand'))
  const corp = L.corp(L.msg('Keep hand'))
  const first = { ...corp, cause: { kind: 'rule', rule: 'opening' } as const }
  const second = { ...corp, cause: { kind: 'hidden' } as const }
  const window = (...rows: L.StructuredLog[]) => ({ log: rows.map(row => row.raw), logMessages: rows })
  const views = [window(runner), window(corp), window(first), window({ ...first, raw: 'keep hand' }, second)]
  assert.deepEqual(collectLog(views, true), [runner, corp, first, second])
  assert.deepEqual(collectLog(views), Array(4).fill('Keep hand'))
  assert.deepEqual(collectLog([{ log: ['Keep hand'] }, window(corp)]), ['Keep hand'])
})

test('Replay history spans rolling windows, keeps complete repeats and excludes later reveals on seek', () => {
  const lines = ['Install ice', ...Array(25).fill('Gain 1 credit'), 'Run on HQ', 'Rez Whitespace']
  const views = lines.map((_, i) => ({ logCount: i + 1, log: lines.slice(Math.max(0, i - 17), i + 1) }))
  views.splice(15, 0, views[14]) // A decision that added no visible event.
  const approach = views.length - 2
  assert.deepEqual(replayLogTail(views, approach + 1, 2), { lines: ['Run on HQ', 'Rez Whitespace'], more: true })
  assert.deepEqual(replayLogTail(views, approach, 2), { lines: lines.slice(1, -1), more: true })
  assert.deepEqual(replayLogTail(views, approach, 3), { lines: lines.slice(0, -1), more: false })
  assert.deepEqual(replayLogTail(views, 0, 3), { lines: ['Install ice'], more: false })
})
