import test from 'node:test'
import assert from 'node:assert/strict'
import { registry } from '../../registry.ts'
import { cardAbilities } from '../../engine/actions.ts'
import { usesNeeded } from '../../ai/specialBreakers.ts'
import { EncounterRow } from '../../engine/encounterSubs.ts'
import type { Decision } from '../../engine/api.ts'
import { canRez, rezFee } from '../../engine/rez.ts'
import { reopen } from './restore.ts'
import { start, step, add, activate, exercise, fixture, identity, install, live, pass, pick, run, use } from '../rulings/corpRulingsHelpers.ts'

function runner() {
  const g = fixture()
  g.serial = 7
  g.active = 'runner'
  g.runner.credits = g.corp.credits = 30
  g.runner.clicks = 4
  g.runner.hand = []
  g.corp.hand = []
  return g
}
const yes = (d: Decision) => d.options.some(o => o.answer) ? d.options.findIndex(o => o.answer) : pass(d)

test('Reboot Faust needs three grip cards to pump but still spends just one to break', () => {
  const g = runner(), f = install(g, 'reboot_faust'), wall = live(g, 'ice_wall', 'rd')
  const r = run(g)
  r.ice = wall
  r.subs = g.subs(wall).map(s => new EncounterRow(s))
  const menu = () => registry[f.id].abilities!(g, f, 'runner', r.phase)
  const pump = () => menu().find(o => o.dynamic === 'pump')
  const before = g.strength(f)
  const keep = add(g, 'corroder')
  add(g, 'sure_gamble')
  assert.equal(pump(), undefined)
  assert.equal(usesNeeded(f.id, 1, 2), 4)
  assert.equal(usesNeeded('faust', 1, 2), 2)
  add(g, 'sure_gamble')
  add(g, 'sure_gamble')
  exercise(pump()!.exec!(), d => d.options.findIndex(o => o.card !== keep.uid))
  assert.deepEqual(g.runner.hand, [keep])
  assert.equal(g.strength(f), before + 2)
  exercise(menu().find(o => o.breakCount)!.exec!())
  assert.equal(g.runner.hand.length, 0)
  assert.ok(r.subs[0].broken)
})

test('Blackmail permits exactly one ice rez in Reboot and leaves the original prohibition intact', () => {
  for (const reboot of [true, false]) {
    const g = runner()
    const inner = install(g, 'ice_wall', 'rd'), outer = install(g, 'ice_wall', 'rd')
    const event = add(g, reboot ? 'reboot_blackmail' : 'blackmail')
    assert.ok(!g.canPlay(event))
    exercise(g.badPublicity(1))
    let checked = false
    exercise(g.play(event), d => {
      if (g.run && !checked) {
        checked = true
        assert.equal(g.run.server, 'rd')
        assert.equal(canRez(g, outer), reboot)
        if (reboot) activate(g, outer)
        assert.equal(canRez(g, inner), false)
      }
      return d.options.some(o => o.mode === 'rd') ? d.options.findIndex(o => o.mode === 'rd') : pass(d)
    })
    assert.ok(checked)
    assert.ok(canRez(g, inner))
  }
})

test('Reboot Archives Interface can replace three accesses and resets on the next breach', () => {
  const g = runner()
  install(g, 'reboot_archives_interface')
  const targets = Array.from({ length: 5 }, () => add(g, 'hedge_fund', 'discard'))
  exercise(g.makeRun('archives'), yes)
  assert.equal(targets.filter(t => t.marks.removed).length, 3)
  exercise(g.makeRun('archives'), yes)
  assert.equal(targets.filter(t => t.marks.removed).length, 5)
})

test('Reboot Leela gives the Corp the choice after either score or steal', () => {
  for (const reboot of [true, false]) for (const event of ['score', 'steal'] as const) {
    const g = runner()
    identity(g, (reboot ? 'reboot_' : '') + 'leela_patel_trained_pragmatist')
    const first = install(g, 'ice_wall', 'rd'), other = install(g, 'pad_campaign', 'new')
    exercise(g.emit(event), d => {
      assert.equal(d.side, reboot ? 'corp' : 'runner')
      return pick(d, other)
    })
    assert.equal(other.zone, 'hand')
    assert.equal(first.zone, 'installed')
  }
})

test('Reboot Progenitor checks printed MU; Uninstall returns both a chosen host and its program', () => {
  const g = runner(), h = install(g, 'reboot_progenitor')
  const p = add(g, 'reboot_clot'), larger = add(g, 'hivemind')
  const canHost = registry[h.id].programHost!
  assert.ok(canHost(g, h, p))
  assert.ok(!canHost(g, h, larger))
  exercise(g.install(p), d => pick(d, h))
  assert.equal(p.host, h)
  exercise(g.play(add(g, 'reboot_uninstall')), pass)
  assert.equal(p.host, h)
  exercise(g.play(add(g, 'reboot_uninstall')), d => pick(d, h, p))
  assert.equal(h.zone, 'hand')
  assert.equal(p.zone, 'hand')
  exercise(g.install(p))
  exercise(g.emit('purge'))
  assert.ok(p.marks.removed)
  assert.equal(g.mod('blockFastScore'), 0)
})

test('Reboot Express Delivery takes two of six and handles a short stack', () => {
  const g = runner()
  const [a, b, c] = g.runner.deck.slice(4, 7)
  exercise(g.play(add(g, 'reboot_express_delivery')), d => pick(d, c, a, b))
  assert.deepEqual(new Set(g.runner.hand), new Set([a, b]))
  g.runner.deck = [c]
  exercise(g.play(add(g, 'reboot_express_delivery')))
  assert.equal(c.zone, 'hand')
})

test('Reboot memory, hand size, and prevention modifiers use printed values and normal NSG timing', () => {
  const g = runner()
  identity(g, 'reboot_chaos_theory_wunderkind')
  install(g, 'reboot_desperado')
  assert.equal(g.maxMemory(), 6)
  install(g, 'reboot_borrowed_satellite')
  add(g, 'sure_gamble')
  install(g, 'reboot_brain_cage')
  assert.equal(g.mod('handSize'), 7)
  install(g, 'reboot_muresh_bodysuit')
  install(g, 'reboot_synthetic_blood')
  g.serial++
  g.flags.damageTaken = 0
  add(g, 'sure_gamble')
  exercise(g.damage(2, 'meat'))
  assert.equal(g.runner.hand.length, 1)
  exercise(g.damage(1, 'meat'))
  assert.equal(g.runner.hand.length, 2)
})

test('Reboot Satellite Uplink exposes three, Lemuria charges no credits, and Cortez persists after trash', () => {
  const g = runner(), walls = ['rd', 'hq', 'archives'].map(s => install(g, 'ice_wall', s))
  exercise(g.play(add(g, 'reboot_satellite_uplink')), d => pick(d, ...walls))
  assert.ok(walls.every(t => g.flags['exposedBy:' + t.uid] === g.serial))
  const p = install(g, 'reboot_lemuria_codecracker'), chip = install(g, 'reboot_cortez_chip')
  g.flags['success:hq'] = 1
  g.runner.credits = 0
  const fresh = install(g, 'ice_wall', 'new')
  use(g, p, d => pick(d, fresh))
  assert.equal(g.flags['exposedBy:' + fresh.uid], g.serial)
  const before = rezFee(g, walls[0])
  use(g, chip, d => pick(d, walls[0]))
  assert.equal(rezFee(g, walls[0]), before + 3)
  g.serial++
  assert.equal(rezFee(g, walls[0]), before)
})

test('Reboot event payouts include the flat credits even with no matching cards', () => {
  for (const [id, credits, draw] of [
    ['build_script', 2, 2], ['process_automation', 3, 1], ['exclusive_party', 1, 1],
    ['freelance_coding_contract', 2, 0], ['day_job', 11, 0],
  ] as const) {
    const g = runner(), p = add(g, 'reboot_' + id)
    const cost = g.playCost(p)
    exercise(g.play(p))
    assert.equal(g.runner.credits, 30 - cost + credits, id)
    assert.equal(g.runner.hand.length, draw, id)
  }
})

test('Reboot Savoir-faire charges one, Exile draws two, and Capstone draws three for a matching program', () => {
  const g = runner()
  identity(g, 'reboot_exile_streethawk')
  const s = install(g, 'reboot_savoir_faire'), cap = install(g, 'reboot_capstone')
  const b = add(g, 'corroder')
  g.runner.credits = 3
  use(g, s, d => pick(d, b))
  assert.equal(g.runner.credits, 0)
  assert.equal(b.zone, 'installed')
  const other = add(g, b.id)
  use(g, cap, d => pick(d, other))
  assert.equal(g.runner.hand.length, 3)
  exercise(g.install(other, undefined, Infinity))
  assert.equal(g.runner.hand.length, 5)
})

test('Reboot Angel Arena doubles X and Armitage loads sixteen credits', () => {
  const g = runner(), arena = add(g, 'reboot_angel_arena')
  exercise(g.install(arena), d => pick(d, '3₡'))
  assert.equal(arena.counters.power, 6)
  assert.equal(g.runner.credits, 27)
  const job = install(g, 'reboot_armitage_codebusting')
  use(g, job)
  assert.equal(job.counters.credit, 14)
})

test('Reboot break and pump quotes match the credits spent and strength gained', () => {
  for (const [id, target, price, gain] of [
    ['aurora', 'eli_1_0', 2, 3], ['ninja', 'hunter', 2, 5], ['pipeline', 'hunter', 2, 2],
    ['leviathan', 'enigma', 1, 5], ['gingerbread', 'hunter', 1, 3],
  ] as const) {
    const g = runner(), p = install(g, 'reboot_' + id), wall = live(g, target, 'rd'), r = run(g)
    r.ice = wall
    r.subs = g.subs(wall).map(s => new EncounterRow(s))
    const menu = () => cardAbilities(g, 'runner', { phase: r.phase }).filter(o => o.card === p.uid)
    const before = g.strength(p)
    exercise(menu().find(o => o.dynamic === 'pump')!.exec!())
    assert.equal(g.strength(p), before + gain, id)
    assert.equal(g.runner.credits, 30 - price, id)
    if (id === 'aurora') {
      exercise(menu().find(o => o.breakCount === 2)!.exec!())
      assert.ok(r.subs.every(s => s.broken))
    }
  }
})

test('Bishop retains its movement restriction and reduces host strength by three in Reboot', () => {
  const g = runner()
  const hq = live(g, 'eli_1_0', 'hq'), rd = live(g, 'eli_1_0', 'rd'), remote = live(g, 'eli_1_0', 'new')
  const b = install(g, 'reboot_bishop')
  use(g, b, d => pick(d, hq))
  assert.equal(g.strength(hq), 1)
  use(g, b, d => pick(d, rd, remote))
  assert.equal(b.host, remote)
  assert.equal(g.strength(hq), 4)
})

test('Reboot Darwin and Deep Thought use the new thresholds, including shared counters', () => {
  const g = runner(), p = install(g, 'reboot_darwin'), deep = install(g, 'reboot_deep_thought')
  install(g, 'hivemind')
  assert.equal(g.strength(p), 2)
  assert.ok(!registry[deep.id].when!.turnStart!(g, deep))
  deep.counters.virus = 1
  assert.ok(registry[deep.id].when!.turnStart!(g, deep))
})

test('Reboot Bug and Collective Consciousness reward Corp draw and ice rez at their printed rates', () => {
  const g = runner()
  g.flags['success:hq'] = 1
  install(g, 'reboot_bug')
  g.runner.credits = 1
  exercise(g.draw('corp', 1), yes)
  assert.equal(g.runner.credits, 0)
  install(g, 'reboot_collective_consciousness')
  live(g, 'ice_wall', 'rd')
  assert.equal(g.runner.hand.length, 2)
})

test('Reboot Security Chip doubles the link bonus on each chosen Cloud breaker', () => {
  const g = runner()
  identity(g, 'sunny_lebeau_security_specialist')
  const chip = install(g, 'reboot_security_chip'), a = install(g, 'gs_shrike_m2'), b = install(g, 'gs_sherman_m3')
  run(g)
  const before = [g.strength(a), g.strength(b)]
  use(g, chip, d => pick(d, a, b))
  assert.deepEqual([g.strength(a), g.strength(b)], before.map(n => n + 4))
})

test('Reboot draw resources resolve their larger payouts even after they leave play', () => {
  const g = runner()
  add(g, 'sure_gamble')
  const cell = install(g, 'reboot_respirocytes')
  assert.equal(cell.counters.power, 1)
  assert.equal(g.runner.hand.length, 2)
  const gang = install(g, 'reboot_muertos_gang_member')
  use(g, gang)
  assert.equal(g.runner.hand.length, 4)
  const tallie = install(g, 'reboot_tallie_perrault')
  exercise(g.badPublicity(2))
  use(g, tallie)
  assert.equal(g.runner.hand.length, 8)
})

test('Reboot Power to the People pays nine once across two agenda accesses', () => {
  const g = runner()
  exercise(g.play(add(g, 'reboot_power_to_the_people')))
  const before = g.runner.credits
  add(g, 'project_atlas')
  exercise(g.makeRun('hq'), pass)
  add(g, 'hostile_takeover')
  exercise(g.makeRun('hq'), pass)
  assert.equal(g.runner.credits, before + 9)
})

test('Reboot Code Siphon offers the larger install discount while still replacing the breach and giving a tag', () => {
  const g = runner()
  install(g, 'ice_wall', 'rd')
  const target = add(g, 'magnum_opus', 'deck'), event = add(g, 'reboot_code_siphon')
  g.runner.credits = g.playCost(event)
  exercise(g.play(event), d => d.options.some(o => o.card === target.uid) ? pick(d, target) : yes(d))
  assert.equal(target.zone, 'installed')
  assert.equal(g.runner.credits, 0)
  assert.equal(g.runner.tags, 1)
  assert.ok(!g.flags['breach:rd'])
})

test('Faust retains its identity across both the Reboot pump payment and the inherited break payment', () => {
  let g = fixture()
  g.active = 'runner'
  start(g)
  const f = install(g, 'reboot_faust')
  live(g, 'ice_wall', 'rd')
  step(g, 'credit')
  const menu = () => g.project('runner').actions
  g.apply('runner', menu().find(a => a.kind === 'run' && a.server === 'rd')!.key)
  for (let i = 0; i < 6 && !menu().some(o => o.breakCount); i++) step(g, 'continue')
  g.apply('runner', menu().find(o => o.card === f.uid && o.dynamic === 'pump')!.key)
  for (let i = 0; i < 3; i++) {
    g = reopen(g)
    g.apply('runner', menu()[0].key)
  }
  assert.equal(g.runner.hand.length, 2)
  g.apply('runner', menu().find(o => o.card === f.uid && o.breakCount)!.key)
  g = reopen(g)
  g.apply('runner', menu()[0].key)
  g = reopen(g)
  assert.equal(g.run!.subs[0].by?.id, f.id)
})

test('Reboot Uninstall resumes the second return after losing MU forces a program trash', () => {
  let g = fixture()
  g.active = 'runner'
  start(g)
  const mu = install(g, 'akamatsu_mem_chip')
  const hardware = install(g, 'hq_interface')
  const opus = install(g, 'magnum_opus')
  for (const id of ['corroder', 'gordian_blade', 'mimic']) install(g, id)
  const event = add(g, 'reboot_uninstall')
  step(g, 'credit')
  step(g, 'play', event)
  for (const t of [mu, hardware])
    g.apply('runner', g.project('runner').actions.find(a => a.card === t.uid)!.key)
  assert.equal(mu.zone, 'hand')
  assert.equal(hardware.zone, 'installed')
  g = reopen(g)
  g.apply('runner', g.project('runner').actions.find(a => a.card === opus.uid)!.key)
  assert.ok(g.runner.discard.some(t => t.uid === opus.uid))
  assert.ok(g.runner.hand.some(t => t.id === hardware.id))
})
