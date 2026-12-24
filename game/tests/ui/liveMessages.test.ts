import assert from 'node:assert/strict'
import test from 'node:test'
import { compactLog, event } from '../../engine/logMessages.ts'
import { msg } from '../../engine/messages.ts'
import type { View } from '../../types.ts'
import { decodeLiveFrame, failedBoard } from '../../ui/liveMessages.ts'
import { language } from '../../ui/i18n/translator.ts'
import { decisionHint, decisionPrompt } from '../../ui/table/prompts.ts'
import { fixture, live } from '../rulings/corpRulingsHelpers.ts'

// The live protocol keeps action keys and direct card links even when it
// omits the same English strings as the on-disk replay format.
function wire(view: View) {
  const logMessages = view.logMessages!.map(compactLog)
  return JSON.parse(JSON.stringify({ ...view, log: undefined, logMessages }, function (key, value) {
    if ((key === 'label' && this.labelMessage) || key === 'prompt' || key === 'pickHint') return
    return value
  }))
}

test('live snapshots restore menu and ice text, transcript spelling and the original playable key', () => {
  const g = fixture(true)
  live(g, 'karuna', 'hq')
  const view = g.project('corp', true)
  const snapshot = { view: wire(view) }
  assert.equal(snapshot.view.actions[0].label, undefined)
  const { view: board } = decodeLiveFrame({ snapshot }).snapshot
  assert.deepEqual(board, JSON.parse(JSON.stringify(view)))
  g.apply('corp', board.actions[0].key)
})

test('preview and observer prompts use their structured translations with no cross-seat log reuse', () => {
  const g = fixture(true)
  g.log(event(msg('Keep hand')), 'corp')
  const own = g.project('corp', true)
  const other = g.project('runner', true)
  assert.notDeepEqual(own.log, other.log)
  own.pickHintMessage = msg('Select a card')
  const preview = wire(own)
  const fr = language('fr', { 'Select a card': 'Sélectionner une carte' })
  assert.deepEqual(decisionPrompt(preview), own.promptMessage)
  assert.equal(fr.translate(decisionHint(preview)!), 'Sélectionner une carte')
  const { value, adminBoard } = decodeLiveFrame({
    value: { view: preview, offer: { board: wire(other) } },
    adminBoard: { view: wire(own) },
  })
  assert.equal(adminBoard.view.pickHint, 'Select a card')
  assert.deepEqual(value.view, adminBoard.view)
  assert.deepEqual(value.offer.board, JSON.parse(JSON.stringify(other)))
})

test('an unreadable live board identifies only its delivery and does not relax log validation', () => {
  const id = 'owned_match_012345678901'
  const brief = { id, revision: 37, step: 35, owner: 'private' }
  const line = { ...compactLog(event(msg('Keep hand'))), cause: { kind: 'card', id: 'manegarm_skunkworks', playEvent: 1 } }
  for (const key of ['snapshot', 'adminBoard', 'value']) {
    const frame = { [key]: { brief, view: { ...wire(fixture(true).project('runner', true)), logMessages: [line] }, key: 'signed choice' } }
    assert.throws(() => decodeLiveFrame(frame), /Invalid recorded log/)
    assert.deepEqual(failedBoard(frame), { match: id, revision: 37 })
  }
  assert.equal(failedBoard({ value: { brief: { ...brief, revision: -1 } } }), undefined)
  assert.equal(failedBoard({ snapshot: { brief: { ...brief, id: 'invalid' } } }), undefined)
})
