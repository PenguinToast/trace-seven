import assert from 'node:assert/strict'
import test from 'node:test'
import { compactAction, compactView, restoreAction, restoreView } from '../../engine/recordedMessages.ts'
import { promoteView } from '../../engine/promoteReplay.ts'
import { cardAlias, english, msg } from '../../engine/messages.ts'
import { compactLog, concede, event, restoreLog, turn } from '../../engine/logMessages.ts'
import { fixture, live } from '../rulings/corpRulingsHelpers.ts'

test('stored positions drop captions without changing live views or exposing another seat’s log', () => {
  const g = fixture(true)
  live(g, 'karuna', 'hq')
  const frame = g.frame()
  const corp = frame.corp
  corp.focus = corp.servers[0].ice[0]
  corp.promptMessage = msg('Access {0}', cardAlias('Karunā'))
  corp.prompt = english(corp.promptMessage)
  corp.log.push('Retired private Corp wording')
  delete corp.logMessages
  assert.ok(promoteView(corp, true))
  const before = JSON.stringify(frame)
  const stored = JSON.parse(JSON.stringify({
    corp: compactView(corp), runner: compactView(frame.runner),
    omni: compactView(frame.omni!), spectator: compactView(frame.spectator!),
  }))
  assert.equal(JSON.stringify(frame), before)
  assert.equal(stored.corp.prompt, undefined)
  assert.deepEqual(stored.corp.promptMessage, corp.promptMessage)
  assert.equal(stored.corp.actions[0].label, undefined)
  assert.equal(stored.corp.focus.subs[0].label, undefined)
  assert.equal(stored.corp.servers[0].ice[0].subs[0].label, undefined)
  assert.equal(stored.corp.servers[0].label, 'HQ')
  for (const view of [stored.corp, stored.runner, stored.omni, stored.spectator]) {
    assert.equal(view.log, undefined)
    assert.ok(view.logMessages.every((line: object) => !('raw' in line)))
    if (view !== stored.corp) assert.ok(!JSON.stringify(view).includes('Retired private Corp wording'))
  }
  assert.equal(stored.corp.logMessages.at(-1).message.key, '@legacy')
  for (const side of ['corp', 'runner', 'omni', 'spectator'] as const)
    assert.deepEqual(restoreView(stored[side]), JSON.parse(before)[side])
})

test('compact logs reproduce historical spelling and reject invalid or competing text', () => {
  const known = [
    turn(8, 'runner'), concede('corp'),
    { ...event(msg('Runner loses {0} tags', 2)), raw: 'Runner removes 2 tags' },
    { ...event(msg('Spent {0} credits from {1}', 2, cardAlias('Cezve'))), raw: 'Spent 2 from Cezve' },
    { ...event(msg('Corp places {0} advancement counters on {1}', 2, cardAlias('Ice Wall'))), raw: 'Corp places 2 advancement on Ice Wall' },
  ]
  for (const line of known) {
    const saved = compactLog(line)
    assert.ok(!('raw' in saved))
    assert.deepEqual(restoreLog(saved), line)
    assert.throws(() => restoreLog({ ...saved, raw: line.raw }))
    assert.throws(() => restoreLog({ ...saved, variant: 'unknown' }))
  }
  assert.throws(() => restoreLog({ ...compactLog(known[0]), turn: 9 }))
  assert.throws(() => restoreLog({ ...compactLog(known[0]), message: { key: '{missing}' } }))
})

test('queued choices keep their identity and price while regenerating display text on read', () => {
  const action = fixture().frame().corp.actions[0]
  action.breakQuote = {
    ice: 'ice', eligible: [1], max: 1, boost: 0, price: 1, per: 1,
    otherCost: 'Trash a card', otherCostMessage: msg('Trash a card'),
  }
  const saved = JSON.parse(JSON.stringify(compactAction(action)))
  assert.equal(saved.breakQuote.otherCost, undefined)
  assert.throws(() => restoreAction({ ...saved, label: 'Different action' }))
  assert.throws(() => restoreAction({ ...saved, labelMessage: undefined }))
  assert.deepEqual(restoreAction(saved), action)
  assert.throws(() => compactAction({ ...action, label: 'Different action' }))
})
