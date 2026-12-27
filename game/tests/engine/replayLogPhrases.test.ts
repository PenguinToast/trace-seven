import assert from 'node:assert/strict'
import test from 'node:test'
import { legacyLog } from '../../engine/legacyLog.ts'
import { compactLog, restoreLog, validLog } from '../../engine/logMessages.ts'
import { english, joinMessages, msg } from '../../engine/messages.ts'
import { mappedReplayMessage } from '../../engine/replayPhraseMap.ts'

test('historical logs distinguish public puzzle titles, scouting clues and win conditions', () => {
  for (const [raw, keys] of [
    ['Puzzle · Open Pit', ['Puzzle', 'Open Pit']],
    ['Puzzle · Third from the Top', ['Puzzle', 'Third from the Top']],
    ['Scouted HQ · Skunkworks', ['Scouted {server}', 'Skunkworks']],
    ['Scouted R&D · Main ice · sentry', ['Scouted {server}', 'Main ice', 'sentry']],
    ['runner wins · Mission complete', ['{0} wins', 'Mission complete']],
    ['corp wins · Agenda points', ['{0} wins', 'Agenda points']],
    ['corp wins · Project scored', ['{0} wins', 'Project scored']],
  ] as const) {
    const entry = legacyLog(raw)
    const message = mappedReplayMessage(entry.message, 'log')
    assert.deepEqual(Object.values(message.args!).filter(item => typeof item === 'object').map(item => item.key), keys)
    assert.ok(validLog({ ...entry, message }, raw))
    assert.equal(restoreLog(compactLog({ ...entry, message })).raw, english(message))
    assert.equal(mappedReplayMessage(message, 'log'), message)
  }
  const custom = msg('@legacy', 'Open Pit')
  assert.equal(mappedReplayMessage(custom, 'caption'), custom)
  for (const other of [joinMessages([msg('Unrelated heading'), custom]),
    joinMessages([msg('Puzzle'), msg('@legacy', 'Player supplied title')])]) {
    assert.equal(mappedReplayMessage(other, 'log'), other)
  }
  const hidden = mappedReplayMessage(legacyLog('Trashed a facedown card').message, 'log')
  assert.deepEqual(hidden, msg('Trashed {0}', msg('a facedown card')))
  const firing = (title: string) => mappedReplayMessage(legacyLog(title + ' · Bankhar · 1 net damage instead.').message, 'log')
  assert.deepEqual(firing('Palisade').args?.[1], msg('@card', 'Bankhar'))
  assert.deepEqual(firing('Hedge Fund').args?.[1], msg('@legacy', 'Bankhar'))
})

test('old gain receipts require a catalog source and keep the original singular spelling', () => {
  const raw = 'Pantograph · gain 1 credits'
  const entry = legacyLog(raw)
  assert.equal(entry.message.key, '@legacy')
  const message = mappedReplayMessage(entry.message, 'log')
  assert.deepEqual(message, joinMessages([msg('@card', 'Pantograph'), msg('gain 1 credits')]))
  const restored = restoreLog(compactLog({ ...entry, message }))
  assert.equal(restored.raw, raw)
  assert.equal(restored.side, entry.side)
  assert.equal(restored.kind, entry.kind)

  for (const context of ['log', 'caption'] as const) {
    const custom = msg('@legacy', 'Player supplied title · gain 1 credits')
    assert.equal(mappedReplayMessage(custom, context), custom)
  }
})
