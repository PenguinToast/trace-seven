// Authored recovery samples for set-aside, shuffle, pile and replacement choices.
import { applyUninterrupted, openBoundary } from '../../../../tests/recovery/continuation.mjs'
import { reprojectDecision } from '../../../../engine/effects.ts'
import assert from 'node:assert/strict'

export function transfers(inputs) {
  const { visibility, continuation } = inputs
  const interrupted = [335, 1140, 1147, 1148].map(index => {
    visibility.add(index)
    const record = continuation(index)

    if (index === 335) {
      const [install, use] = record.paths[0]
      install.transferSettle = 'install'
      use.transferSettle = 'end'
    }
    if (index === 1147) {
      // With the paid trash ability gone the archived paid window
      // combines movement and passing. Declining retains both windows.
      record.paths[0][1].transferSettle = 'combined'
      for (const path of record.paths) {
        for (const fork of path) if (['movement', 'approach-server'].includes(fork.next[1])) fork.transferSettle = 'paid'
      }
    }
    return { ...record, transfers: 'interrupted', manual: true }
  })
  return [['transfer-runs', interrupted], ['archives-effects', [1117, 1138, 1439, 1498].map(index => {
    visibility.add(index)
    const record = { ...continuation(index), manual: true, transfers: true }
    if (index === 1138) {
      // The archived question predates ordered access. Its first path
      // put the whole hand in one pile. The second put no cards there.
      const [all, none] = record.paths
      assert.equal(all[6].pick, 0)
      assert.equal(none[0].pick, 7)
      record.retiredDivision = true
      record.ordered = [[6, false], [1, false], [6, true]].map(
        ([size, shuffled]) => orderedPath(inputs, index, size, shuffled)
      )
    }
    return record
  })]]
}

function orderedPath({ fixtures, material, menu, changes, copies, information }, index, size, shuffled) {
  const { game } = openBoundary(fixtures[index])
  const position = game.decisionState()
  assert.equal(position.selection.ordered, undefined)
  position.selection.ordered = true
  game.current = reprojectDecision(position)
  const anchor = copies(game), actions = menu(game.current), steps = []
  assert.equal(actions.length, 7)
  const act = pick => {
    assert.ok(pick >= 0 && pick < game.menu().length)
    const before = material(game)
    const offsets = ['corp', 'runner'].map(side => game.transcript.project(side).events?.at(-1)?.at ?? -1)
    applyUninterrupted(game, game.wireKey(pick))
    steps.push(anchor({ pick, ...changes(before, game, game.current), information: information(game, offsets) }))
  }
  for (let i=0; i<size; ++i) act(0)
  if (size < 6) act(menu(game.current).findIndex(a => a.mode === 'decline'))
  assert.equal(game.current.side, 'runner')
  // Bind the two pile numbers and the optional shuffle to the native
  // choice code. The offered order and counts are checked before conversion.
  const options = steps.at(-1).next[2]
  assert.deepEqual(options.map(({kind,value}) => ({kind,value})), [{ kind: 'choice', value: 0 }, { kind: 'choice', value: 1 },
    { kind: 'choice', value: size > 1 ? 'shuffle:0' : 'shuffle:1' }])
  options[2].value = size > 1 ? 2 : 3
  act(shuffled ? 2 : 0)
  for(let i=0; i<size; ++i) act(0)
  assert.equal(game.current.phase,'action')
  return { actions, steps }
}
