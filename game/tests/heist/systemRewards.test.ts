import assert from 'node:assert/strict'
import test from 'node:test'
import { cards, decks } from '../../catalog.ts'
import { compactLog, restoreLog, source } from '../../engine/logMessages.ts'
import { cardMention, cardName, validMessageData } from '../../engine/messages.ts'
import { Match } from '../../engine.ts'
import { planHeist, type Heist } from '../../heist/model.ts'
import { heistDeal } from '../../heist/setup.ts'
import { slipstreamCredits, slipstreamPayout, workbenchCredits, type System } from '../../heist/systems.ts'
import { reopen } from '../engine/restore.ts'
import { add, exercise, install, pass, pick, start, step } from '../rulings/corpRulingsHelpers.ts'

const systems = (g: Match) => g.project('runner').heist!.systems!

function nextTurn(g: Match) {
  const side = g.active
  while (!g.winner && g.active === side) {
    const v = g.project(g.actingSeat)
    const action = v.actions.find(a => a.kind === 'end-turn' || a.kind === 'continue') ?? v.actions[0]
    g.apply(v.side, action.key)
  }
}

function finale(result: 'stolen' | 'lost', system: System = 'slipstream') {
  const first = planHeist('swift', 1, 1)
  const heist: Heist = {
    ...first, job: 'hq', stage: 4, sites: [
      { ...first.sites![0], system, result },
      { ...first.sites![1], system: 'workbench', result },
    ],
  }
  // Use the actual scenario pieces but keep central accesses deterministic.
  const { systemCards } = heistDeal(heist, 'rewards').setup
  const corp = { ...decks['starter-corp'], cards: { palisade: 40 } }
  const runner = { ...decks['starter-runner'], cards: { sure_gamble: 30 } }
  const g = new Match('rewards', corp, runner, { heist, setup: { systemCards } })
  start(g)
  nextTurn(g)
  return g
}

test('Crosslink spends the first run click for Pichação, which returns to grip on the next gain', () => {
  const g = finale('stolen', 'crosslink')
  install(g, 'palisade', 'hq')
  const graffiti = install(g, 'pichacao')
  const status = () => {
    const v = g.project('runner')
    const hardware = v.rig.find(f => f.id === 'heist_hardware_crosslink')
    const hosted = v.servers.find(s => s.id === 'hq')!.ice[0].hosted![0]
    return [hardware, hosted].map(f => f?.turnLimits?.[0].used)
  }
  const before = g.runner.clicks
  assert.deepEqual(status(), [false, false])
  exercise(g.makeRun('archives'), pass)
  assert.equal(g.runner.clicks, before + 1)
  assert.deepEqual(systems(g).used, ['crosslink', 'workbench'])
  assert.deepEqual(status(), [true, true])
  exercise(g.makeRun('hq'), d => d.focus === graffiti ? pick(d, 'Yes') : pass(d))
  assert.equal(g.runner.clicks, before + 2)
  assert.equal(graffiti.zone, 'hand')
})

test('Tailwind pays after starting a run event, once per turn, even when ice stops the run', () => {
  const g = finale('stolen')
  exercise(g.makeRun('archives'), pass)
  assert.deepEqual(systems(g).used, [])
  exercise(g.rez(install(g, 'palisade', 'hq'), Infinity))
  g.runner.credits = 0
  const tread = add(g, 'tread_lightly')
  assert.equal(g.canPlay(tread), false)
  g.runner.credits = 1
  exercise(g.play(tread), d => d.options.some(a => a.label === 'HQ') ? pick(d, 'HQ') : pass(d))
  assert.equal(g.flags['success:hq'], undefined)
  assert.equal(g.runner.credits, slipstreamCredits)
  assert.deepEqual(systems(g).used, ['slipstream'])
  exercise(g.play(add(g, 'tread_lightly')), pass)
  assert.equal(g.runner.credits, slipstreamCredits - 1)
  nextTurn(g)
  nextTurn(g)
  assert.deepEqual(systems(g).used, [])
  const balance = g.runner.credits
  exercise(g.play(add(g, 'jailbreak')), pass)
  assert.equal(g.runner.credits, balance + slipstreamCredits)
})

test('Workbench ignores non-programs and pays after the first program is installed', () => {
  const g = finale('stolen')
  install(g, 'daily_casts')
  assert.deepEqual(systems(g).used, [])
  const hand = g.runner.hand.length
  const makler = add(g, 'makler')
  g.runner.credits = makler.card.cost!
  exercise(g.install(makler), pass)
  assert.equal(makler.zone, 'installed')
  assert.equal(g.runner.credits, workbenchCredits)
  assert.equal(g.runner.hand.length, hand + 1)
  assert.deepEqual(systems(g).used, ['workbench'])
  install(g, 'unity')
  assert.equal(g.runner.credits, workbenchCredits)
  assert.equal(g.runner.hand.length, hand + 1)
})

test('Defending against Backup preserves the source of the hit across a restore', () => {
  const game = finale('lost', 'backup')
  install(game, 'airbladex_jsrf_ed')
  add(game, 'offworld_office', 'deck')
  game.apply('runner', game.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  step(game, 'continue')
  game.apply('runner', game.project('runner').actions.find(a => a.label === 'Next card from R&D')!.key)
  step(game, 'choice')
  for (const g of [game, reopen(game)]) {
    g.apply('runner', g.project('runner').actions.find(a => a.label === 'Prevent 1')!.key)
    for (const side of ['corp', 'runner'] as const) {
      const { servers, logMessages, logCount } = g.project(side)
      const backup = servers.flatMap(s => s.root).find(f => f.id === 'heist_upgrade_backup')!
      const hit = logMessages!.findLast(line => line.raw === 'Runner suffers 0 net damage')!
      assert.ok(hit.cause?.kind === 'entry')
      assert.deepEqual(logMessages!.at(hit.cause.at - logCount! - 1)!.cause,
        { kind: 'card', id: backup.id, uid: backup.uid })
    }
  }
})

test('Workbench owns its delayed draw across a private Class Act selection and a restore', () => {
  const game = finale('stolen')
  install(game, 'the_class_act')
  game.move(add(game, 'jailbreak'), 'deck')
  const program = add(game, 'makler')
  game.runner.credits = program.card.cost!
  step(game, 'credit')
  step(game, 'play', program)
  for (const g of [game, reopen(game)]) {
    const pending = g.frame()
    step(g, 'select')
    for (const side of ['corp', 'runner'] as const) {
      const { resources, rig, logMessages, logCount } = pending[side]
      const workbench = rig.find(f => f.id === 'heist_hardware_workbench')!
      const reward = resources!.find(d => d.activation === 'system')!
      assert.equal(reward.amount, workbenchCredits)
      assert.ok(typeof reward.owner === 'number')
      assert.deepEqual(logMessages!.at(reward.owner - logCount! - 1)!.cause,
        { kind: 'card', id: workbench.id, uid: workbench.uid })
      const view = g.project(side)
      assert.equal(view.log.at(-1), 'runner draws 1 card')
      assert.deepEqual(view.logMessages!.at(-1)!.cause, { kind: 'entry', at: reward.owner })
      assert.equal(view.log.some(line => line.includes('Jailbreak')), side === 'runner')
    }
  }
})

test('Corp Workbench charges on any Runner install, while a successful run cancels Tailwind’s end payment', () => {
  const g = finale('lost')
  const used = () => g.project('runner').servers.flatMap(s => s.root)
    .find(f => f.id === 'heist_upgrade_workbench')!.turnLimits?.[0].used
  const before = g.corp.credits
  install(g, 'palisade', 'hq')
  assert.deepEqual(systems(g).used, [])
  assert.equal(used(), false)
  install(g, 'daily_casts')
  install(g, 'makler')
  assert.deepEqual(systems(g).used, ['workbench'])
  assert.equal(used(), true)
  assert.equal(g.corp.credits, before + workbenchCredits)
  assert.equal(systems(g).endCredits?.slipstream, slipstreamPayout)
  nextTurn(g)
  assert.equal(used(), false)
  assert.equal(g.corp.credits, before + workbenchCredits + slipstreamPayout)
  nextTurn(g)
  const balance = g.corp.credits
  const bench = g.servers.flatMap(s => s.root).find(p => p.id === 'heist_upgrade_workbench')!
  exercise(g.trashMany([bench], 'runner', 'faceup'))
  install(g, 'unity')
  exercise(g.makeRun('archives'), pass)
  assert.equal(systems(g).endCredits?.slipstream, 0)
  nextTurn(g)
  assert.equal(g.corp.credits, balance)
})

test('Reinstalling hardware cannot reclaim a missed first program or first central breach', () => {
  for (const [key, server] of [['switchboard', 'hq'], ['index', 'rd']] as const) {
    const g = finale('stolen', key)
    const hardware = g.rig.filter(p => p.card.type === 'hardware')
    assert.equal(g.heistEffects!.extraAccess(g, server), 1)
    for (const p of hardware) g.move(p, 'hand')
    install(g, 'makler')
    exercise(g.breach(server), pass)
    assert.deepEqual(systems(g).used, [])
    for (const p of hardware) exercise(g.install(p, undefined, Infinity), pass)
    assert.deepEqual(systems(g).used, [key, 'workbench'])
    assert.equal(g.heistEffects!.extraAccess(g, server), 0)
    const credits = g.runner.credits, size = g.runner.hand.length
    install(g, 'unity')
    let accesses = 0
    exercise(g.breach(server), d => {
      if (d.phase === 'access') accesses++
      return pass(d)
    })
    assert.equal(accesses, 1)
    assert.equal(g.runner.credits, credits)
    assert.equal(g.runner.hand.length, size)
    const card = g.project('runner').rig.find(p => p.id === 'heist_hardware_' + key)
    assert.equal(card?.turnLimits?.[0].used, true)
  }
})

test('Runner Echo Loop can still take its one repeat on R&D after missing the second HQ breach', () => {
  const g = finale('stolen', 'afterimage')
  const card = g.rig.find(p => p.id === 'heist_hardware_afterimage')!
  g.move(card, 'hand')
  exercise(g.breach('hq'), pass)
  exercise(g.breach('hq'), pass)
  exercise(g.install(card, undefined, Infinity), pass)
  exercise(g.breach('rd'), pass)
  assert.deepEqual(systems(g).repeatTargets, ['rd'])
  const before = g.runner.credits
  exercise(g.breach('rd'), pass)
  assert.equal(g.runner.credits, before + 2)
  assert.deepEqual(systems(g).used, ['afterimage'])
})

test('Rezzing Ghost Probe and Workbench after the first qualifying events cannot recover those refunds', () => {
  const g = finale('lost', 'probe')
  const upgrades = g.servers.flatMap(s => s.root).filter(p => p.card.type === 'upgrade')
  for (const p of upgrades) p.rezzed = false
  const run = (server: string) => {
    const ice = install(g, 'palisade', server)
    exercise(g.makeRun(server), d => {
      const i = d.options.findIndex(a => a.kind === 'rez' && a.card === ice.uid)
      return i >= 0 ? i : pass(d)
    })
    assert.ok(ice.rezzed)
  }
  g.corp.credits = 20
  install(g, 'daily_casts')
  run('archives')
  assert.deepEqual(systems(g).used, [])
  for (const p of upgrades) exercise(g.rez(p, Infinity))
  assert.deepEqual(systems(g).used, ['probe', 'workbench'])
  const before = g.corp.credits
  install(g, 'makler')
  run('rd')
  assert.equal(g.corp.credits, before - 3)
})

test('The Corp’s Echo Loop stays distinct from the Runner program in public logs and recordings', () => {
  const g = finale('lost', 'afterimage')
  exercise(g.makeRun('archives'), pass)
  exercise(g.makeRun('archives'), pass)
  const program = source(cards.afterimage)
  assert.equal(program.side, 'runner')
  for (const seat of ['runner', 'corp'] as const) {
    const entry = g.project(seat).logMessages!.find(row => row.raw === 'Echo Loop · Corp gains 3 credits')!
    assert.equal(entry.side, 'corp')
    assert.deepEqual(restoreLog(compactLog(entry)), entry)
    const upgrade = entry.message.args![0]
    assert.deepEqual(upgrade, cardName(cards.heist_upgrade_afterimage))
    assert.notDeepEqual(upgrade, program.message)
  }
  for (const ref of [{ id: 'hedge_fund' }, { id: 'afterimage', face: 1 }, { id: 'afterimage', uid: 'copy' }])
    assert.equal(validMessageData({ key: '@card', args: { 0: 'Afterimage', ...ref } }), false)
})

test('Eye for an Eye identifies the same public upgrade during access and payment', () => {
  const g = finale('lost', 'afterimage')
  let prompts = 0
  exercise(g.play(add(g, 'eye_for_an_eye')), d => {
    if (d.prompt?.includes('Echo Loop')) {
      prompts++
      const upgrade = cards.heist_upgrade_afterimage
      assert.deepEqual(cardMention(d.promptMessage, upgrade), cardName(upgrade))
      assert.equal(cardMention(d.promptMessage, cards.afterimage), undefined)
    }
    const choice = d.options.findIndex(o => o.label.includes('Echo Loop') || o.label.includes('Trash a card from'))
    return choice >= 0 ? choice : pass(d)
  })
  assert.equal(prompts, 2)
})
