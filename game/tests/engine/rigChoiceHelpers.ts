import assert from 'node:assert/strict'
import { choiceValue, type Decision, type Piece } from '../../engine/api.ts'
import { positionAt } from '../../engine/effects.ts'
import { pass } from '../rulings/legacyBoardHelpers.ts'

// Match a real question, including pickers focused on the target instead
// of their source. A skipped trigger is different from choosing to decline.
function decline(d: Decision) {
  const i = d.options.findIndex(o => o.answer === false || o.mode === 'decline')
  return i >= 0 ? i : pass(d)
}

function answerFor(p: Piece, decide: (d: Decision) => number = decline) {
  let count = 0
  return {
    choose(d: Decision) {
      const { choice, selection } = positionAt(d)
      if (choice.card !== p.id && d.focus !== p && (!('p' in selection) || selection.p !== p)) return pass(d)
      count++
      return decide(d)
    },
    check() { assert.ok(count > 0, p.id + ' should offer a choice') },
  }
}

const amount = (n: number) => (d: Decision) => {
  const i = d.options.findIndex(o => String(o.mode ?? o[choiceValue]) === String(n))
  assert.ok(i >= 0, d.options.map(o => o.label).join(', '))
  return i
}

export { decline, amount, answerFor }
