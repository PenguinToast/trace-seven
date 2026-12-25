import assert from 'node:assert/strict'
import test from 'node:test'
import { type Brief, reopenWindow, rewindBlock } from '../../protocol.ts'

test('Rewind closes at the exact deadline, even if the recording is still available', () => {
  const end = 1_000 + reopenWindow
  const result: Brief = {
    id: 'result', title: 'Table', room: 'room', at: 0, revision: 4, branch: 0, side: 'runner',
    winner: 'runner', shared: false, share: false, rematch: false, reopenExpiresAt: end, replayExpiresAt: end + 1,
  }
  assert.equal(rewindBlock(result, end - 1), undefined)
  assert.match(rewindBlock(result, end)!, /30 minutes/)
  assert.match(rewindBlock(result, end + 1)!, /recording expired/)
})
