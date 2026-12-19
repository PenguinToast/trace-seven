import assert from 'node:assert/strict'
import test from 'node:test'
import { legacyMessage } from '../../engine/legacyMessages.ts'
import { cardAlias, creditMessage, english, joinMessages, msg } from '../../engine/messages.ts'
import { mappedReplayMessage } from '../../engine/replayPhraseMap.ts'

test('reviewed historical action owners recover exact labels, prices and catalog targets', () => {
  const fixed = [
    'Shuffle a card from HQ into R&D?', 'Shuffle a card from Archives into R&D?',
    'Prevent 1 net damage for 3 credits and a power counter?',
    'Both · gain then draw', 'Both · draw then gain',
  ]
  const cases = [
    ...fixed.map(text => [text, msg(text)] as const),
    ['Choose · Both · gain then draw', joinMessages([msg('Choose'), msg('Both · gain then draw')])],
    ['Access · Freedom of Information', msg('Access · {0}', cardAlias('Freedom of Information'))],
    ['Access · End of the Line', msg('Access · {0}', cardAlias('End of the Line'))],
    ['Draw a card before your mandatory draw?', msg('Draw {0} before your mandatory draw?', msg('a card'))],
    ['Pay 3 credits to trigger Cerebral Overwriter?', msg('Pay {0} to trigger {1}?', creditMessage(3), cardAlias('Cerebral Overwriter'))],
    ['Pay 4 credits to trigger Byte!?', msg('Pay {0} to trigger {1}?', creditMessage(4), cardAlias('Byte!'))],
    ['Resolve 2 net damage', msg('Resolve {0}', msg('{0} net damage', '2'))],
    ['Trash · 0 cr', joinMessages([msg('Trash'), msg('{0} cr', '0')])],
    ['Trash · 3 cr', joinMessages([msg('Trash'), msg('{0} cr', '3')])],
    ['Bypass Palisade? Spending the last counter removes Malandragem from the game.',
      msg('Bypass {0}?{1}', cardAlias('Palisade'), msg(' {0}', msg('Spending the last counter removes {0} from the game.', cardAlias('Malandragem'))))],
    ['Access · Manegarm Skunkworks · trash 2 cards from grip to trash this card',
      joinMessages([msg('Access'), cardAlias('Manegarm Skunkworks'), msg('trash 2 cards from grip to trash this card')])],
  ] as const
  for (const [text, expected] of cases) {
    const old = legacyMessage(text)
    const result = mappedReplayMessage(old, 'caption')
    assert.deepEqual(result, expected, text)
    assert.equal(english(result), text)
    assert.equal(mappedReplayMessage(result, 'caption'), result)
  }
})

test('private targets, unrelated clauses, wrong prices and literal slots retain their original messages', () => {
  for (const text of ['Access · Name of Player', 'Pay 4 credits to trigger Cerebral Overwriter?',
    'Pay 3 credits to trigger unknown target?', 'Resolve secret net damage', 'Both · custom ordering',
    'Shuffle a card from another private zone into R&D?']) {
    const old = legacyMessage(text)
    assert.equal(mappedReplayMessage(old, 'caption'), old, text)
  }
  const literal = msg('Prevent {0}', '1 net damage for 3 credits and a power counter?')
  assert.equal(mappedReplayMessage(literal, 'caption'), literal)
  const caption = legacyMessage('Access · Freedom of Information')
  assert.equal(mappedReplayMessage(caption, 'log'), caption)
})

test('older breaker prices and partially promoted prices resolve to the same complete caption', () => {
  const label = 'Break any number · 2 cr'
  const price = msg('{0} cr', '2')
  const partial = msg('Break {0} · {1}', msg('@legacy', 'any number'), price)
  const expected = joinMessages([msg('Break any number'), price])
  for (const old of [legacyMessage(label), partial]) {
    const result = mappedReplayMessage(old, 'caption')
    assert.deepEqual(result, expected)
    assert.equal(english(result), label)
    assert.equal(mappedReplayMessage(result, 'caption'), result)
  }
})
