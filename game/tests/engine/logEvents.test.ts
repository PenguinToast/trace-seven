import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { decks } from '../../catalog.ts'
import { collectLog } from '../../logEvents.ts'

test('Large bursts and identical consecutive windows retain every event visible to the seat', () => {
  const g = new Match('logs', decks['starter-corp'], decks['starter-runner'])
  const tape = [g.frame()]
  const expected = tape[0].corp.log.slice()
  for (let i = 0; i < 65; i++) {
    g.log('Public')
    expected.push('Public')
    g.log('Private', 'runner')
  }
  g.apply('corp', 'hold')
  tape.push(g.frame())
  for (let i = 0; i < 3; i++) {
    g.log('Public')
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
})
