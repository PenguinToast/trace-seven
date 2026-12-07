import test from 'node:test'
import assert from 'node:assert/strict'
import { decks } from '../../catalog.ts'
import { archiveStep, expandArchive, readStored, type ArchiveBase } from '../../server/boardStorage.ts'
import type { Match } from '../../server/model.ts'
import { deal, restorePosition } from '../../server/recording.ts'

test('a private second access and a split trash payment resume with only the committed amounts', () => {
  const table: Match = {
    id: 'access', title: 'Split payment', seed: 'test', version: 'test', at: 0,
    head: 0, revision: 0, branch: 0, shares: [], votes: [], memory: {},
    seats: {
      corp: { owner: 'c', name: 'Corp', ready: true, deck: { ...decks['starter-corp'], cards: { nico_campaign: 20 } } },
      runner: { owner: 'r', name: 'Runner', ready: true, deck: { ...decks['starter-runner'], cards: { azimat: 20 } } },
    },
  }
  let game = deal(table)
  function act(command: string | number) {
    const side = game.actingSeat
    const action = game.project(side).actions.find(a =>
      a.mode === command || a.access === command || (a.kind === command && (!a.server || a.server === 'rd' || a.server === 'new')))
    assert.ok(action, String(command))
    game.apply(side, action.key)
  }
  for (const cmd of ['keep', 'keep', 'play', 'credit', 'credit', 'end-turn', 'play']) act(cmd)
  game.flags.nextMainAccess = 1
  game.corp.badPub = 1
  game.manualFunding.runner = true
  for (const cmd of ['run', 'continue', 'leave']) act(cmd)
  const pool = game.runner.credits
  let base: ArchiveBase | undefined
  function resume(rev: number) {
    const frame = game.frame(false)
    const move = rev ? { kind: 'private' as const, actor: 'runner' as const } : { kind: 'opening' as const }
    const { bytes } = archiveStep({ frame, menu: game.menu() }, move, rev, base, game)
    base = expandArchive(readStored(bytes), rev, base)
    const { resolution } = base.state.engine!
    assert.doesNotMatch(JSON.stringify(resolution), /summaryMessage|automaticHint|reasonMessage|accounts|available|owed/)
    game = restorePosition(base, table)
    assert.deepEqual(game.frame(false).runner.actions, frame.runner.actions)
    assert.equal(game.project('corp').priorAccess, undefined)
    assert.equal(game.project('corp').funding, undefined)
    return resolution.waiting
  }

  assert.equal(resume(0).rule, 'access:choose')
  assert.equal(game.project('runner').priorAccess?.summary, 'Left in R&D')
  const [declined, trashed] = game.corp.deck.map(p => p.uid)
  act('trash')
  assert.equal(resume(1).rule, 'payment:funding-source')
  act(1)
  const waiting = resume(2)
  assert.deepEqual(waiting.assigned, { $array: [{ source: 'run', used: 1 }] })
  assert.equal(game.project('runner').funding?.sources[0].assigned, 1)
  assert.equal(game.run?.credits, 1)
  assert.equal(game.rig[0].counters.credit, 2)
  act(1)
  assert.equal(game.rig[0].counters.credit, 1)
  assert.equal(game.runner.credits, pool)
  assert.equal(game.corp.deck[0].uid, declined)
  assert.ok(!game.corp.deck.some(p => p.uid === trashed))
  assert.deepEqual(game.corp.discard.map(p => p.id), ['nico_campaign'])
  assert.equal(game.run, undefined)
})
