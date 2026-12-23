// In addition to frozen isolated questions, this set includes two full
// multi-input paths. Each chosen card has a separate authenticated head.
import assert from 'node:assert/strict'
import { answerQuestion } from '../../../../../engine/effects.ts'
import { decision as open } from '../../../../../tests/recovery/continuation.mjs'

const keys = ['gain', 'draw', 'gain-click', 'corp-lose', 'trash-access']

function restore(index, { visibility, continuation, fixtures, capture }) {
  visibility.add(index)
  const row = index === 1794 ? capture(index) : continuation(index)
  const game = open(fixtures[index])
  const { selection: { p, t, n } } = game.decisionState()
  const source = p.uid
  const trigger = (Trigger, parent) => row.stage = { source, instruction: { Trigger }, parent }
  if (!row.paths) row.manual = true
  switch (index) {
    case 1741:
      row.stage = { source, instruction: 'Play', finish: true }
      break
    case 1744: row.second = 'pump'; break
    case 1749:
      trigger('OpeningStack')
      row.second = 'opening'
      // Every opening hand is identical. The private reverse declaration
      // on the identity is what must differ between these branches.
      for (const a of row.answers) {
        const next = open(fixtures[index])
        answerQuestion(next.current, a.pick)
        const design = next.corp.identity.marks.genesis
        assert.equal(design, a.pick)
        a.second = 'reverse'
        a.front = p.id
        a.back = row.actions[design].id
      }
      break
    case 1759:
      trigger('AccessedUninstalled', 'Access')
      row.second = 'off-run'
      row.secondMigrate = { directAccess: row.route.run }
      for (const a of row.answers) a.second = 'direct'
      break
    case 1763:
      assert.ok(game.flags.lastRuns)
      row.stage = { source, instruction: 'Play', finish: true }
      row.second = 'prior-run'
      break
    case 1774:
      row.second = 'revealed'
      break
    case 1776:
      trigger('FirstHqOrRdSuccess', 'Run')
      for (const action of row.actions) {
        action.value = keys[action.value - 1]
        assert.ok(action.value)
      }
      break
    case 1785:
      trigger('RdBreach', 'Run')
      row.second = 'additional'
      break
    case 1789:
      assert.equal(n, 1)
      row.second = 'pass-toll'
      for (const a of row.answers) {
        if (row.actions[a.pick].mode === 'pay') a.second = 'displaced'
        else {
          assert.equal(row.actions[a.pick].mode, 'resolve')
          a.delta.run = null
        }
      }
      break
    case 1790:
      trigger('RunStarted')
      assert.equal(p.marks['server:' + game.run.server], 1)
      row.second = 'marked'
      for (const a of row.actions) {
        assert.ok(['click', 'lose'].includes(a.value))
        a.value = a.value === 'click'
      }
      break
    case 1793:
      trigger('LeftRdCard', 'Run')
      row.stage.subject = t.uid
      row.route.access = t.uid
      break
    case 1794:
      row.second = 'grip-steal'
      row.route = { run: [game.run.server, game.run.position, game.run.credits], phase: game.run.phase, rows: [] }
      break
  }
  return row
}

export function reboot(context) {
  return ['second-reboot', [1741, 1744, 1749, 1759, 1763, 1774, 1776, 1785, 1789, 1790, 1793, 1794].map(index => restore(index, context))]
}
