import assert from 'node:assert/strict'
import test from 'node:test'
import { Match } from '../../engine.ts'
import { decks } from '../../catalog.ts'
import { registry } from '../../registry.ts'
import { EncounterRow } from '../../engine/encounterSubs.ts'
import {
  add,
  board,
  exercise,
  idx,
  install,
  live,
  pass,
  pick,
  run,
  scored,
  step,
  use,
  yes,
} from './legacyBoardHelpers.ts'

const opening = (id: string) => new Match('setup', decks['starter-corp'], { ...decks['starter-runner'], identity: id })

test('NRDB 93 · Both identities are known when Adam chooses his three directives', () => {
  const g = opening('adam_compulsive_hacker')
  const v = g.project('runner')
  assert.equal(v.decision, 'runner')
  assert.equal(v.corp.identity.id, g.corp.identity.id)
  assert.equal(g.runner.hand.length, 0)
  const omitted = v.actions.find(a => a.label.includes('Find the Truth'))!
  g.apply('runner', omitted.key)
  step(g, 'keep')
  step(g, 'keep')
  assert.deepEqual(g.rig.map(t => t.id).sort(), ['always_be_running', 'neutralize_all_threats', 'safety_first'])
})

test('NRDB 1275 · Andromeda takes nine again after a mulligan', () => {
  const g = opening('andromeda_dispossessed_ristie')
  step(g, 'keep')
  assert.equal(g.runner.hand.length, 9)
  step(g, 'mulligan')
  assert.equal(g.runner.hand.length, 9)
})

test('NRDB 568 · Endless Hunger cannot use cards set aside by Ayla', () => {
  const g = opening('ayla_bios_rahim_simulant_specialist')
  for (let i = 0; i < 2; i++) g.apply('runner', g.project('runner').actions[0].key)
  step(g, 'keep')
  step(g, 'keep')
  g.active = 'runner'
  const b = install(g, 'endless_hunger'),
    res = install(g, 'daily_casts')
  const ice = live(g, 'ice_wall', 'rd'),
    r = run(g)
  r.ice = ice
  r.subs = g.subs(ice).map(s => new EncounterRow(s))
  const aside = g.hosted(g.runner.identity)
  exercise(registry[b.id].abilities!(g, b, 'runner', 'encounter-ice')[0].exec!(), d => {
    for (const p of aside) assert.equal(idx(d, p), -1)
    return pick(d, res)
  })
  assert.equal(res.zone, 'discard')
  assert.ok(r.subs[0].broken)
  assert.deepEqual(g.hosted(g.runner.identity), aside)
})

test('NRDB 78 · Passing a vacant position after Chisel trashes ice does not trigger Khan', () => {
  const g = board('khan_savvy_skiptracer')
  const ice = live(g, 'ice_wall', 'rd')
  const chisel = add(g, 'chisel')
  exercise(g.install(chisel), d => pick(d, ice))
  chisel.counters.virus = 1
  const b = add(g, 'mimic')
  exercise(g.makeRun('rd'), d => (idx(d, b) >= 0 ? pick(d, b) : pass(d)))
  assert.equal(ice.zone, 'discard')
  assert.equal(b.zone, 'hand')
  assert.equal(g.flags.success, 1)
})
test('NRDB 200 561 · A Jailbreak still in play cannot supply Steve’s second heap card', () => {
  const g = board('steve_cambridge_master_grifter')
  const t = add(g, 'sure_gamble', 'discard'),
    event = add(g, 'jailbreak')
  exercise(g.play(event), d => {
    assert.notEqual(d.focus, g.runner.identity)
    return idx(d, 'HQ') >= 0 ? pick(d, 'HQ') : pass(d)
  })
  assert.equal(g.flags['success:hq'], 1)
  assert.equal(t.zone, 'discard')
  assert.equal(event.zone, 'discard')
})
test('NRDB 562 · The Runner may use Find the Truth before claiming Steve’s HQ success', () => {
  const g = board('steve_cambridge_master_grifter')
  const f = install(g, 'find_the_truth'),
    a = add(g, 'sure_gamble', 'discard'),
    b = add(g, 'corroder', 'discard')
  let looked = false
  exercise(g.makeRun('hq'), d => {
    if (d.focus === f) {
      looked = true
      return yes(d)
    }
    if (d.focus === g.runner.identity) assert.ok(looked)
    return pick(d, f, b, a)
  })
  assert.ok(looked)
  assert.equal(a.zone, 'hand')
})
test('NRDB 234 · Alice puts the HQ agenda into Archives before the breach', () => {
  const g = board('alice_merchant_clan_agitator'),
    t = add(g, 'hostile_takeover')
  exercise(g.makeRun('archives'), pass)
  assert.ok(g.runner.scored.includes(t))
})
test('NRDB 280 · Wu loses a Scavenged program and lets the Runner order both Chameleon triggers', () => {
  for (const first of ['scavenge', 'wu', 'chameleon']) {
    const g = board('kabonesa_wu_netspace_thrillseeker')
    const w = g.runner.identity,
      p = add(g, first === 'scavenge' ? 'corroder' : 'chameleon', 'deck')
    use(g, w, d => pick(d, p))
    if (first === 'scavenge') exercise(g.play(add(g, 'scavenge')), d => pick(d, p))
    assert.equal(p.zone, 'installed')
    exercise(g.emit('turnEnd'), d => pick(d, first === 'wu' ? w : p))
    if (first === 'wu') assert.ok(p.marks.removed)
    else assert.equal(p.zone, first === 'scavenge' ? 'installed' : 'hand')
  }
})
test('NRDB 296 1103 · 419 asks the Runner, then the Corp, before Building Blocks rezzes the barrier', () => {
  for (const demand of [true, false]) {
    const g = board('419_amoral_scammer')
    g.active = 'corp'
    const wall = add(g, 'ice_wall'),
      ask: string[] = []
    exercise(g.play(add(g, 'building_blocks')), d => {
      if (d.focus === wall && d.options.some(o => o.answer)) {
        assert.ok(!wall.rezzed)
        ask.push(d.side)
        return demand ? yes(d) : pass(d)
      }
      return pick(d, wall, 'HQ')
    })
    assert.ok(wall.rezzed)
    assert.deepEqual(ask, demand ? ['runner', 'corp'] : ['runner'])
  }
})
test('NRDB 304 · Freedom can trash a zero-cost operation with an empty rig but cannot trash agendas', () => {
  const g = board('freedom_khumalo_crypto_anarchist'),
    id = g.runner.identity
  const a = add(g, 'hostile_takeover'),
    op = add(g, 'active_policing')
  assert.equal(registry[id.id].accessAbilities!(g, id, a).length, 0)
  assert.equal(op.card.cost, 0)
  exercise(g.access(op), d => pick(d, /Trash/))
  assert.equal(op.zone, 'discard')
})
test('NRDB 333 · Avoiding Liza’s tag does not stop the two draws', () => {
  const g = board('liza_talking_thunder_prominent_legislator')
  install(g, 'new_angeles_city_hall')
  exercise(g.makeRun('rd'), d => (idx(d, /Prevent 1/) >= 0 ? pick(d, /Prevent 1/) : pass(d)))
  assert.equal(g.runner.tags, 0)
  assert.equal(g.runner.credits, 28)
  assert.equal(g.runner.hand.length, 2)
})
test('NRDB 535 · Mandatory tag prevention makes the Funhouse nested cost unpayable', () => {
  const g = board('jesminder_sareen_girl_behind_the_curtain')
  const ice = live(g, 'funhouse', 'rd')
  const r = run(g)
  exercise(registry[ice.id].encounter!(g, ice), () => assert.fail('cost should not be offered'))
  assert.ok(r.ended)
  assert.ok(!r.flags.sareen)
})
test('NRDB 1268 · New Angeles City Hall avoiding the first Data Raven still consumes Jesminder’s opportunity', () => {
  const g = board('jesminder_sareen_girl_behind_the_curtain')
  const hall = install(g, 'new_angeles_city_hall')
  const r = run(g)
  for (let i = 0; i < 2; i++) {
    const raven = live(g, 'data_raven', 'rd')
    exercise(registry[raven.id].encounter!(g, raven), d => pick(d, /Take 1 tag/, hall, i ? 'Decline' : /Prevent 1/))
    assert.equal(g.runner.tags, i)
    assert.ok(!r.ended)
  }
  assert.equal(g.runner.credits, 28)
})
test('NRDB 1268 · John Masanori’s first failure occurs before the run ends. Crisium is not a failure', () => {
  for (const protect of [true, false]) {
    const g = board(protect ? 'jesminder_sareen_girl_behind_the_curtain' : undefined)
    install(g, 'john_masanori')
    live(g, 'crisium_grid', 'hq')
    exercise(g.makeRun('hq'), pass)
    assert.equal(g.runner.tags, 0)
    live(g, 'ice_wall', 'rd')
    exercise(g.makeRun('rd'), pass)
    assert.equal(g.runner.tags, protect ? 0 : 1)
  }
})
test('NRDB 558 · Tithonium’s forfeit alternative ignores Reina’s rez cost increase', () => {
  const g = board('reina_roja_freedom_fighter')
  const t = install(g, 'tithonium', 'rd')
  scored(g, 'hostile_takeover')
  g.corp.credits = 0
  exercise(g.rez(t))
  assert.equal(g.corp.scored.length, 0)
  assert.ok(t.rezzed)
})
test('NRDB 1113 · A card Leela adds to HQ joins the random candidates for Docklands Pass', () => {
  const g = board('leela_patel_trained_pragmatist')
  install(g, 'docklands_pass')
  const hidden = install(g, 'hostile_takeover', 'new')
  const a = add(g, 'project_atlas')
  exercise(g.makeRun('hq'), d => (idx(d, hidden) >= 0 ? pick(d, hidden) : pass(d)))
  assert.deepEqual(g.runner.scored, [a, hidden])
})
test('NRDB 1117 · Nasir keeps the separate bad publicity fund and gains modified rez cost excluding surcharges', () => {
  for (const ev of ['bribery', 'tread_lightly']) {
    const g = board('nasir_meidan_cyber_explorer')
    const t = install(g, 'tithe', 'hq')
    g.corp.badPub = 2
    const r = run(g)
    r.source = add(g, ev)
    g.move(r.source, 'other')
    r.source.marks.resolving = 1
    r.server = 'hq'
    r.phase = 'approach-ice'
    r.ice = t
    r.credits = 2
    if (ev === 'bribery') r.flags['bribe:' + t.uid] = 3
    exercise(g.rez(t))
    assert.equal(g.corp.credits, 26)
    r.phase = 'encounter-ice'
    exercise(g.emit('encounter', t))
    assert.equal(g.runner.credits, ev === 'bribery' ? 1 : 4)
    assert.equal(r.credits, 2)
  }
})
test('NRDB 1402 · Noise mills R&D facedown', () => {
  const g = board('noise_hacker_extraordinaire'),
    top = g.corp.deck[0]
  install(g, 'datasucker')
  assert.equal(top.zone, 'discard')
  assert.ok(!top.faceup)
})
