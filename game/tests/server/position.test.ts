import test from 'node:test'
import assert from 'node:assert/strict'
import { decks } from '../../catalog.ts'
import { archiveStep, expandArchive, readStored } from '../../server/boardStorage.ts'
import { deal, restorePosition } from '../../server/recording.ts'
import type { Match } from '../../server/model.ts'
import { validateProgress, validateSelection } from '../../server/progressSchema.ts'
import { PositionLinks } from '../../server/positionLinks.ts'
import { currentAction, turnFlags } from '../../server/positionActions.ts'

const match: Match = {
  id: 'ownership', title: 'Ownership', seed: 'ownership', version: 'test', at: 0,
  head: 0, revision: 0, branch: 0, shares: [], votes: [], memory: {},
  seats: {
    corp: { owner: 'c', name: 'Corp', ready: true, deck: { ...decks['starter-corp'], cards: { konjin: 20 } } },
    runner: { owner: 'r', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  },
}

test('a restored encounter keeps its own declarations and distinguishes earlier installations of the same piece', () => {
  const game = deal(match)
  for (const kind of ['keep', 'keep', 'play', 'credit', 'credit', 'end-turn', 'run', 'rez']) {
    const side = game.actingSeat
    const action = game.project(side).actions.find(a => a.kind === kind && (!a.server || a.server === 'hq'))
    assert.ok(action, kind)
    game.apply(side, action.key)
  }
  const run = game.run!
  const ice = run.ice!
  // A lingering effect can retain a card as it was, including the previous
  // installation, even after that card has returned with the same handle.
  run.persistent = [{ ...ice, marks: {} }]
  run.lastEncountered = ice.marks
  run.declarations = [{
    choice: { rule: 'noEnd', card: ice.uid, source: ice.uid, id: ice.id },
    installation: ice.marks, applies: { encounter: run.boosts },
  }]
  Object.assign(game, { transientCache: { menu: game.menu() } })
  const { bytes } = archiveStep({ frame: game.frame(false), menu: game.menu() }, { kind: 'opening' }, 0, undefined, game)
  const base = expandArchive(readStored(bytes), 0)
  const image = base.state.engine!
  assert.ok(!Object.hasOwn(image.root, 'transientCache'))
  const restored = restorePosition(base, match)
  const live = restored.run!, prior = live.persistent![0]
  assert.equal(live.ice, restored.servers.find(s => s.id === 'hq')!.ice[0])
  assert.equal(prior.uid, live.ice!.uid)
  assert.notEqual(prior, live.ice)
  assert.equal(prior.counters, live.ice!.counters)
  assert.notEqual(prior.marks, live.ice!.marks)
  assert.equal(live.lastEncountered, live.ice!.marks)
  const { installation, applies } = live.declarations![0]
  assert.equal(installation, live.ice!.marks)
  assert.ok(applies && 'encounter' in applies)
  assert.equal(applies.encounter, live.boosts)
  const fork = restorePosition(base, match)
  assert.notEqual(fork.run!.ice!.marks, live.ice!.marks)
  assert.deepEqual(fork.menu(), game.menu())
  image.root.run!.lastEncountered = { $installation: 'unknown' }
  assert.throws(() => restorePosition(base, match), /missing card/)
  delete image.root.run!.lastEncountered
  Reflect.deleteProperty(image.root, 'randomIndex')
  assert.throws(() => restorePosition(base, match), /randomIndex/)
})

test('Devil Charm and the encounter still refer to one installation after Arruaceiras Crew trashes the ice', () => {
  const table: Match = {
    ...match,
    seats: {
      corp: { ...match.seats.corp, deck: { ...decks['starter-corp'], cards: { ping: 20 } } },
      runner: { ...match.seats.runner, deck: {
        ...decks['starter-runner'], cards: { devil_charm: 10, arruaceiras_crew: 10 },
      } },
    },
  }
  const game = deal(table)
  for (const cmd of ['keep', 'keep', 'play', 'credit', 'credit', 'end-turn', 'play/devil_charm',
    'play/arruaceiras_crew', 'run', 'rez', 'choice', 'ability']) {
    const [kind, id] = cmd.split('/')
    const side = game.actingSeat
    const action = game.project(side).actions.find(a => a.kind === kind && (!id || a.id === id) &&
      (!a.server || a.server === 'hq') && (kind !== 'choice' || a.answer) && (kind !== 'ability' || a.abilityMode === 'trash'))
    assert.ok(action, cmd)
    game.apply(side, action.key)
  }
  const { bytes } = archiveStep({ frame: game.frame(), menu: game.menu() }, { kind: 'opening' }, 0, undefined, game)
  const restored = restorePosition(expandArchive(readStored(bytes), 0), table)
  const run = restored.run!
  assert.equal(run.ice!.zone, 'discard')
  assert.equal(run.lastEncountered, run.declarations![0].installation)
  assert.notEqual(run.lastEncountered, run.ice!.marks)
  restored.copyLegacyAnswers(game)
  assert.equal(restored.recoveryDigest(), game.recoveryDigest())
})

test('the contracts reject missing and inconsistent progress before a later parent ability can run', () => {
  const g = deal(match)
  const p = g.corp.hand[0]
  const owner = { card: 'humanoid_resources' }
  validateProgress(owner, { g, p, installations: 1 })
  assert.throws(() => validateProgress(owner, { g, p }), /progress/)
  assert.throws(() => validateProgress(owner, { g, p, installations: 3 }), /progress/)
  assert.throws(() => validateProgress({ card: 'mitosis' }, { g, p, targets: [] }), /progress/)
  assert.throws(() => validateProgress({ mechanic: 'draw' }, { g, drawing: 'individual', side: 'runner' }), /progress/)
  assert.throws(() => validateSelection({ card: 'mitosis', choose: 'install-card' }, { g, targets: [p.uid] }), /progress/)
  const bid = { choose: 'bid', contest: 'psi' } as const
  validateSelection(bid, { g, p, corp: 0 })
  assert.throws(() => validateSelection(bid, { g, p, corp: 3 }), /progress/)
  assert.throws(() => validateProgress({ mechanic: 'psi' },
    { g, p, corp: 1, runner: 3, payer: 'corp' }), /progress/)
})

test('distinct actions keep the original copy and mode even when the source returns to a private zone', () => {
  const card = deal(match).corp.hand[0]
  const original = card.uid
  const kind = 'ability:' + JSON.stringify([original, 0])
  const action = { kind, source: { card, slot: original }, target: card }
  const before = currentAction(new PositionLinks()).write(action)
  assert.deepEqual(before, { kind: 'ability', mode: 0, target: original, source: { slot: true } })
  card.uid = 'private'
  const writer = new PositionLinks(), saved = currentAction(writer).write(action)
  assert.deepEqual(saved, { kind: 'ability', mode: 0, target: 'private', source: { slot: original } })
  const reader = new PositionLinks()
  reader.loadCards(writer.saveCards())
  const restored = currentAction(reader).read(saved)
  assert.equal(restored.kind, kind)
  assert.equal(restored.source.card, restored.target)
  assert.equal(restored.source.slot, original)
  const history = turnFlags.write({ ['action:' + kind]: 2 })
  assert.deepEqual(history.abilitiesUsed, [{ copy: original, mode: 0, count: 2 }])
  assert.equal(turnFlags.read(history)['action:' + kind], 2)
  assert.throws(() => currentAction(reader).read({ kind: 'ability', mode: 0 }), /copy/)
  assert.throws(() => reader.read({ $piece: card.uid, amount: 9 }), /reference/)
  assert.throws(() => reader.read({ $map: [[1]] }), /map entry/)
})
