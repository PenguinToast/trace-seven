import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { sample } from '../../puzzles/starters.ts'
import { puzzleDecks, puzzleSeed } from '../../puzzles/setup.ts'
import { changeOpening } from '../../puzzles/turnHistory.ts'
import { openingSerial, type Puzzle } from '../../puzzles/types.ts'
import { validateDraft } from '../../server/puzzleValidation.ts'
import { reopen } from '../engine/restore.ts'
import { exercise, step } from '../rulings/corpRulingsHelpers.ts'

function start(position: Puzzle) {
  const p = validateDraft(JSON.parse(JSON.stringify(position)))
  const { corp, runner } = puzzleDecks(p)
  return new Match(puzzleSeed(p), corp, runner, undefined, p)
}

test('Earlier puzzle actions limit first and repeated actions independently of remaining clicks', () => {
  const p = sample('corp', x => x)
  p.corp.hand = ['petty_cash']
  p.corp.discard = ['petty_cash']
  p.clicks = 2
  const legal = (g: Match) => g.project('corp').actions.some(a => a.id === 'petty_cash')
  assert(legal(start(p)))
  p.flags = { 'action:credit': 1, 'action:advance': 1, 'lastSuccess:hq': 1 }
  const game = start(p)
  for (const g of [game, reopen(game)]) {
    assert(!legal(g))
    assert.equal(g.flags.lastHQ, 1)
    assert.equal(g.flags.lastSuccess, 1)
    assert.equal(g.corp.clicks, 2)
    assert.equal(g.corp.credits, 5)
    step(g, 'credit')
    assert.equal(g.flags.actions, 3)
    assert.equal(g.flags.distinct, 2)
    assert.equal(g.flags.actionRepeat, 2)
  }
})

test('Wage Workers and MirrorMorph distinguish earlier actions on identical copies after reseeding or restore', () => {
  const p = sample('corp', x => x)
  p.corp.identity = 'mirrormorph_endless_iteration'
  p.servers = [
    { id: 'remote1', root: [{ id: 'regolith_mining_license', rezzed: true, counters: { credit: 9 } }] },
    { id: 'remote2', root: [{ id: 'regolith_mining_license', rezzed: true, counters: { credit: 9 } }] },
    { id: 'remote3', root: [{ id: 'wage_workers', rezzed: true }] },
  ]
  const copy = 'remote1.root.1'
  for (const split of [false, true]) {
    p.abilitiesUsed = split ? [{ copy, count: 1 }, { copy: 'remote2.root.1', count: 1 }] : [{ copy, count: 2 }]
    const opening = start(p)
    if (split) {
      const different = reopen(opening)
      step(different, 'credit')
      assert(different.project('corp').actions.some(a => a.mode === 'action'))
    }
    for (const g of [opening, reopen(start({ ...p, id: 'another-seed' }))]) {
      const license = g.servers.find(s => s.id === 'remote1')!.root[0]
      assert.equal(license.counters.credit, 9)
      assert.equal(g.corp.credits, 5)
      assert.equal(g.corp.clicks, 1)
      step(g, 'ability', license)
      assert.equal(g.corp.clicks, split ? 0 : 1)
      assert.equal(g.corp.credits, 8)
      assert.equal(license.counters.credit, 6)
      assert(!g.project('corp').actions.some(a => a.mode === 'action'))
    }
  }
})

test('MirrorMorph counts each Working Prototype mode separately and excludes only a used mode from its bonus', () => {
  const p = sample('corp', x => x)
  p.corp.identity = 'mirrormorph_endless_iteration'
  p.servers = [{ id: 'remote1', root: [{ id: 'working_prototype', rezzed: true, counters: { power: 6 } }] }]
  const gain = { copy: 'remote1.root.1', mode: 'gain', count: 1 }
  const bonus = (g: Match) => g.project('corp').actions.find(a => a.mode === 'action')
  const both = start({ ...p, abilitiesUsed: [gain, { ...gain, mode: 'return-resource' }] })
  step(both, 'credit')
  assert(bonus(both))

  const g = start({ ...p, flags: { 'action:credit': 1, acted: 1, actions: 2, distinct: 2 }, abilitiesUsed: [gain] })
  const repeat = reopen(g)
  repeat.apply('corp', repeat.project('corp').actions.find(a => a.abilityMode === 'gain')!.key)
  assert(!bonus(repeat))
  step(g, 'draw')
  g.apply('corp', bonus(g)!.key)
  const allowed = g.project('corp').actions.filter(a => a.id === 'working_prototype')
  assert.deepEqual(allowed.map(a => a.abilityMode), ['return-resource'])
})

test('A recorded resource action spends Juli Moreira Lee’s first-action refund without taking another counter', () => {
  const p = sample('runner', x => x)
  p.rig = ['smartware_distributor', { id: 'juli_moreira_lee', counters: { power: 3 } }]
  p.abilitiesUsed = [{ copy: 'rig.1', count: 1 }]
  for (const flags of [undefined, { resourceActions: 1, acted: 1, actions: 1, distinct: 1 }]) {
    const g = start({ ...p, flags })
    step(g, 'ability', g.rig[0])
    assert.equal(g.runner.clicks, p.clicks - 1)
    assert.equal(g.rig[1].counters.power, 3)
    assert.equal(g.flags.resourceActions, 2)
    assert.equal(g.flags.actions, 2)
    assert.equal(g.flags.distinct, 1)
  }
})

test('Installed payments and companion bonuses stay spent across puzzle restore', () => {
  const p = sample('runner', x => x)
  p.runner.hand = ['buzzsaw']
  p.runner.credits = 1
  p.rig = [{ id: 'the_twinning', counters: { power: 2 } }, 'keiko', { id: 'paladin_poemu', counters: { credit: 3 } }]
  for (const spent of [false, true]) {
    p.flags = spent ? { spendInstalled: 1, companion: 1 } : undefined
    const game = start(p)
    for (const g of [game, reopen(game)]) {
      step(g, 'play', g.runner.hand[0])
      assert.equal(g.rig.find(p => p.id === 'the_twinning')!.counters.power, spent ? 2 : 3)
      assert.equal(g.runner.credits, spent ? 0 : 1)
    }
  }
})

test('Opening stamps stay on the selected hosted copy and expire on the next turn', () => {
  const p = sample('runner', x => x)
  const serial = openingSerial(p)
  p.rig = [{ id: 'muse', hosted: [{ id: 'stargate', installed: serial, marks: { used: serial } }] }, 'stargate']
  p.flags = { 'success:hq': 1, 'mark:hq': 1 }
  const game = start(p)
  for (const g of [game, reopen(game)]) {
    const actions = g.project('runner').actions
    const copies = g.rig.filter(p => p.id === 'stargate')
    assert.equal(copies.length, 2)
    for (const copy of copies) {
      assert.equal(actions.some(a => a.card === copy.uid), !copy.host)
      assert.equal(copy.installed === g.serial, !!copy.host)
    }
    assert.equal(g.flags['install:program'], 1)
    assert.equal(g.flags.markSuccess, 1)
    assert.equal(g.flags.runs, 1)
  }
  const flipped = start(changeOpening(p, { ...p, active: 'corp', clicks: 0 }))
  assert.equal(flipped.rig.find(c => c.host)?.marks.used, flipped.serial)
  step(flipped, 'end-turn')
  assert.equal(flipped.active, 'runner')
  assert.equal(flipped.flags['install:program'], undefined)
  assert.equal(flipped.project('runner').actions.filter(a => a.id === 'stargate').length, 2)
})

test('A later trash cannot share the batch that spent an opening bonus', () => {
  const p = sample('runner', x => x)
  p.servers!.push({ id: 'remote2', root: [{ id: 'hostile_architecture', rezzed: true }] })
  for (const spent of [false, true]) {
    p.flags = spent ? { firstInstalledCorpTrash: 1 } : undefined
    const game = reopen(start(p))
    const [target] = game.servers.find(s => s.id === 'remote2')!.root
    exercise(game.trashMany([target], 'runner'))
    assert.equal(game.runner.hand.length, spent ? 3 : 1)
  }
})
