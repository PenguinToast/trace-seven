import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { english } from '../../engine/messages.ts'
import { packBoard } from '../../engine/playback.ts'
import { abilityKind } from '../../engine/abilityIdentity.ts'
import { matchesBoard } from '../../puzzles/conditions.ts'
import { puzzleIntelFacts } from '../../puzzles/intel.ts'
import { sample } from '../../puzzles/starters.ts'
import { puzzleDecks, puzzleSeed } from '../../puzzles/setup.ts'
import { changeOpening } from '../../puzzles/turnHistory.ts'
import { openingSerial, removedCopy, type Puzzle } from '../../puzzles/types.ts'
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

test('MirrorMorph remembers two different actions even after both sources leave the game', () => {
  const p = sample('corp', x => x)
  p.corp.identity = 'mirrormorph_endless_iteration'
  p.corp.discard = ['petty_cash']
  p.clicks = 3
  p.rig = ['rotary', 'buffer_drive', 'gachapon']
  p.runner.tags = 1
  p.runner.deck = ['sure_gamble', 'sure_gamble', 'overclock', 'overclock', 'overclock']
  const live = start({ ...p, timing: { runner: { stops: { response: 'always' } } } })
  const [rotary, drive, gachapon] = live.rig
  const liveRotary = rotary.uid
  const keep = live.runner.deck.filter(card => card.id === 'overclock')
  const passWindow = () => {
    while (live.project('corp').phase === 'response') step(live, 'continue')
  }
  passWindow()
  step(live, 'play', live.corp.discard[0])
  passWindow()
  step(live, 'ability', rotary)
  step(live, 'continue')
  step(live, 'ability', drive)
  step(live, 'ability', gachapon)
  for (const card of keep) step(live, 'select', card)
  passWindow()

  const opening = start({
    ...p, clicks: 2, rig: [],
    corp: { ...p.corp, discard: [], other: [removedCopy('petty_cash')] },
    runner: { ...p.runner, deck: keep.map(card => card.id), discard: ['gachapon'],
      other: ['buffer_drive', 'rotary', 'sure_gamble', 'sure_gamble'].map(removedCopy) },
    abilitiesUsed: [{ copy: 'corp.other.1', count: 1 }, { copy: 'runner.other.2', count: 1 }],
  })
  // Going into the stack replaces Rotary's public handle. The live action
  // keeps its original handle and the authored position assigns a fresh one.
  for (const original of [live, opening]) for (const g of [original, reopen(original)]) {
    const usedRotary = original === live ? liveRotary : g.runner.other[1].uid
    for (const uid of [g.corp.other[0].uid, usedRotary]) assert.equal(g.flags['action:' + abilityKind(uid)], 1)
    for (const side of ['corp', 'runner'] as const) {
      const v = g.project(side)
      const sources = [v.corp.other[0], v.runner.other[1]]
      assert.deepEqual(sources.map(c => c.id), ['petty_cash', 'rotary'])
      for (const source of sources) {
        assert.equal(source.otherZone, 'removed')
        assert(!v.actions.some(a => a.card === source.uid))
      }
      assert(matchesBoard(v, { zone: 'runnerRemoved', card: 'sure_gamble', equals: 2 }))
    }
    assert.equal(g.flags.distinct, 2)
    step(g, 'credit')
    assert(g.project('corp').actions.some(a => a.mode === 'action'))
  }
})

test('Removed cards remain separate from playable, hosted and resolving copies in both seats’ views', () => {
  const p = sample('corp', x => x)
  p.corp.other = [removedCopy('petty_cash'), removedCopy('predictive_planogram')]
  p.corp.hand = ['predictive_planogram']
  p.corp.discard = ['petty_cash']
  p.rig = [{ id: 'detente', hosted: ['petty_cash'] }]
  p.intel = [{ zone: 'corpRemoved', start: 2, count: 1 }]
  const [fact] = puzzleIntelFacts(validateDraft(p))
  assert(fact.kind === 'cards')
  assert.deepEqual(fact.ids, ['predictive_planogram'])
  const opening = start(p)
  assert.deepEqual(opening.project('corp').actions.filter(a => a.id === 'petty_cash').map(a => a.card),
    [opening.corp.discard[0].uid])
  step(opening, 'play', opening.corp.hand[0])
  for (const g of [opening, reopen(opening)]) for (const side of ['corp', 'runner'] as const) {
    const v = g.project(side)
    assert(v.corp.other.some(c => c.id === 'predictive_planogram' && c.otherZone === 'resolving'))
    assert(matchesBoard(v, { zone: 'corpRemoved', card: 'predictive_planogram', equals: 1 }))
    assert(matchesBoard(v, { zone: 'corpRemoved', card: 'petty_cash', equals: 1 }))
    assert(matchesBoard(v, { zone: 'rig', hosts: [{ id: 'detente' }], card: 'petty_cash', equals: 1 }))
  }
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

test('Juli needs power to refund a click and still refunds it when spending her last counter', () => {
  for (const power of [0, 1]) {
    const p = sample('runner', x => x)
    p.rig = ['smartware_distributor', { id: 'juli_moreira_lee', counters: { power } }]
    const g = start(p)
    const juli = g.rig[1]
    step(g, 'ability', g.rig[0])
    assert.equal(g.runner.clicks, p.clicks - 1 + power)
    if (power) assert.equal(juli.zone, 'discard')
    else assert.equal(juli.counters.power, 0)
  }
})

test('A restored server picker rebuilds restrictions and tolls without recording live controls', () => {
  const p = sample('runner', x => x)
  p.runner.hand = ['bahia_bands']
  p.clicks = 1
  p.servers!.push(
    { id: 'remote2', root: [{ id: 'front_company', rezzed: true }] },
    { id: 'rd', root: [{ id: 'cold_site_server', rezzed: true, counters: { power: 1 } }] },
  )
  const game = start(p)
  assert.deepEqual(game.project('runner').actions.find(o => o.id === 'bahia_bands')!.runTargets, ['hq', 'archives'])
  step(game, 'play', game.runner.hand[0])
  for (const g of [game, reopen(game)]) {
    const view = g.project('runner')
    assert.match(english(view.prohibitedRuns!.remote1), /first run.*remote server/)
    assert.equal(g.project('corp').prohibitedRuns, undefined)
    assert.equal(packBoard(view).prohibitedRuns, undefined)
    const sites = view.actions.filter(a => a.pickPurpose === 'run')
    assert.deepEqual(sites.map(a => a.mode), ['hq', 'rd', 'archives'])
    assert.equal(sites[0].playWarningMessage, undefined)
    assert.match(english(sites[1].playWarningMessage!), /1.*short.*R&D/)
    g.apply('runner', sites[0].key)
    assert.equal(g.flags['ran:hq'], 1)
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
