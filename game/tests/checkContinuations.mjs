import assert from 'node:assert/strict'
import { compilePrograms } from '../engine/compile.mjs'

// A saved instruction pointer must refer to the same effect after an
// upgrade. Compile in memory so this check never replaces the live rules.
function frameId(body, helper = 'true') {
  const file = 'engine/example.ts'
  const source = `
    export function timingPreference() { return ${helper} }
    export function* encounter(game: Game) { ${body} }
  `
  const code = compilePrograms(file, () => source).get(file)
  const frame = code.match(/__generator\(this, \$bind\("([^"]+)"/)
  assert.ok(frame, 'Expected the compiler to bind an encounter frame')
  return frame[1]
}

const original = 'yield* game.pay(); yield* game.breakSub();'
assert.equal(frameId(original), frameId(original, 'false'), 'Unrelated timing changes must preserve the frame')
assert.notEqual(frameId(original), frameId('yield* game.breakSub(); yield* game.pay();'),
  'Swapping two effects must invalidate the frame even when the label count is unchanged')
assert.throws(() => frameId('yield game.pay()'), /Delegate with yield\*/)
