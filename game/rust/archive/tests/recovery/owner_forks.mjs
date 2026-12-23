// Test-only reference data for the intermediate decisions absent from
// positions.br. Run node --experimental-strip-types archive/tests/recovery/owner_forks.mjs
// from game/rust. No board, save game or rendered message is exported.
import assert from 'node:assert/strict'
import { readFileSync, writeFileSync } from 'node:fs'
import { brotliDecompressSync } from 'node:zlib'
import { inputId, openBoundary, rejectInvalidChildren } from '../../../../tests/recovery/continuation.mjs'

const sample = file => readFileSync(new URL('../../../../tests/recovery/' + file, import.meta.url))
const cases = JSON.parse(sample('cases.json'))
const fixtures = JSON.parse(brotliDecompressSync(sample('positions.br')))
function boundary(game) {
  // Bind copies by physical identity within the current decision only.
  const pieces = [game.corp.identity, game.runner.identity]
  function piece(p) {
    if (!p) return
    if (!pieces.includes(p)) pieces.push(p)
    return pieces.indexOf(p)
  }
  const { active, choice, selection } = game.decisionState()
  const stack = active.map(({ owner, state, control }) => ({
    ...owner, source: piece(control?.source?.card), subject: piece(state.p),
    interrupt: state.interrupt
  }))
  const subject = piece(selection.p)
  const identities = pieces.map(p => piece(game[p.owner].identity))
  return { stack, choose: choice.choose, subject, identities,
    planned: game.hasBreakPlan || undefined }
}

const result = []
for (const [index, sample] of fixtures.entries()) {
  if (!sample.paths || sample.paths.every(path => path.length <= 1)) continue
  if (index >= 580 && index < 1718)
    sample.match.cardPoolVersion ??= index < 769 ? 2 : index < 1117 ? 3 : 4
  const expected = cases[index].expected.covered.filter(key => !key.includes('/'))
  assert.deepEqual(rejectInvalidChildren([sample]), [...new Set(expected)].sort())
  const forks = sample.paths.map(path => {
    if (path.length <= 1) return []
    const { game } = openBoundary(sample)
    return path.slice(0, -1).map(token => {
      const i = game.menu().findIndex((_, slot) => inputId(game, slot) === token)
      assert.ok(i >= 0)
      game.apply(game.actingSeat, game.wireKey(i))
      return { token, ...boundary(game) }
    })
  })
  result.push({ index, forks })
}
writeFileSync(new URL('owner_forks.json', import.meta.url), '[\n  ' + result.map(row => JSON.stringify(row)).join(',\n  ') + '\n]\n')
