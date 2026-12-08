import test from 'node:test'
import assert from 'node:assert/strict'
import { decks } from '../../catalog.ts'
import type { Decision } from '../../engine/api.ts'
import { answerQuestion } from '../../engine/effects.ts'
import { createRun } from '../../engine/state.ts'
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
    return resolution
  }

  const access = resume(0)
  assert.equal(access.choice.choose, 'access-card')
  assert.ok(access.selection!.step.breach)
  assert.equal(access.selection!.step.breach.remaining, 0)
  assert.equal(game.project('runner').priorAccess?.summary, 'Left in R&D')
  const [declined, trashed] = game.corp.deck.map(p => p.uid)
  act('trash')
  const funding = resume(1)
  assert.equal(funding.choice.choose, 'funding-source')
  const method = funding.active!.at(-1)!
  assert.ok('mechanic' in method && method.mechanic === 'access')
  assert.equal(method.progress?.method, 'trash')
  assert.equal(method.progress?.paid, false)
  assert.deepEqual(method.progress?.subject, { $piece: trashed })
  assert.deepEqual(funding.active?.slice(0, -1), access.active)
  act(1)
  const waiting = resume(2)
  assert.deepEqual(waiting.selection!.assigned, [{ source: 'run', used: 1 }])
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

test('Tatu-Bola keeps its public credit source through a cold swap and a nested A Teia install', () => {
  const table: Match = {
    id: 'source', title: 'Swap', seed: 'test', version: 'test', at: 0,
    head: 0, revision: 0, branch: 0, shares: [], votes: [], memory: {},
    seats: {
      corp: { owner: 'c', name: 'Corp', ready: true, deck: {
        ...decks['starter-corp'], identity: 'a_teia_ip_recovery', cards: { tatu_bola: 20 },
      } },
      runner: { owner: 'r', name: 'Runner', ready: true, deck: decks['starter-runner'] },
    },
  }
  let game = deal(table)
  const ice = game.corp.hand[0]
  for (const flow of [game.install(ice, 'new', Infinity), game.rez(ice, Infinity)]) {
    let step = flow.next()
    while (!step.done) step = flow.next(step.value.options.findIndex(o => o.mode === 'decline'))
  }
  const publicUid = ice.uid
  game.active = 'runner'
  game.serial++
  game.flags = {}
  game.run = createRun(ice.server!, { ice, phase: 'approach-ice', position: 1 })
  let step = game.emit('passIce', ice).next()
  let base: ArchiveBase | undefined
  for (const [rev, source] of ['tatu_bola', 'a_teia_ip_recovery'].entries()) {
    assert.ok(!step.done)
    assert.equal(step.value.focus?.id, source)
    Reflect.set(game, 'current', step.value)
    game.transcript.endStep()
    const move = rev ? { kind: 'private' as const, actor: 'corp' as const } : { kind: 'opening' as const }
    const { bytes } = archiveStep({ frame: game.frame(false), menu: game.menu() }, move, rev, base, game)
    base = expandArchive(readStored(bytes), rev, base)
    if (!rev) assert.ok(!JSON.stringify(base.state.engine).includes('"slot":"' + publicUid + '"'))
    game = restorePosition(base, table)
    const current: Decision = Reflect.get(game, 'current')
    step = answerQuestion(current, 0)
  }
  assert.ok(step.done)
  assert.ok(game.corp.hand.every(p => p.uid !== publicUid))
  for (const viewer of ['runner', 'spectator'] as const) {
    const payout = game.resources.project(viewer)?.find(r => r.sourceId === 'tatu_bola' && r.amount === 4)
    assert.equal(payout?.sourceUid, publicUid)
  }
})
