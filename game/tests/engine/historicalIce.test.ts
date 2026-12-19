import assert from 'node:assert/strict'
import test from 'node:test'
import { registry } from '../../registry.ts'
import { EncounterRow } from '../../engine/encounterSubs.ts'
import { interfaceReason } from '../../engine/breakRequirements.ts'
import { add, fixture, exercise, install, live, pass, pick, run, scored, start, step, use } from '../rulings/corpRulingsHelpers.ts'
import { reopen } from './restore.ts'

test('Gordian Blade keeps its pump through subsequent encounters, but not the next run', () => {
  const g = fixture()
  const blade = install(g, 'gordian_blade')
  const ice = live(g, 'enigma', 'rd')
  run(g).ice = ice
  g.boost(blade, 2)
  exercise(g.encounterIce(ice), pass)
  assert.equal(g.strength(blade), 4)
  run(g)
  assert.equal(g.strength(blade), 2)
})

test('Chum lasts through the next encounter after losing its source, and expires at encounter end', () => {
  const g = fixture()
  start(g)
  const ice = live(g, 'hourglass', 'rd'), chum = live(g, 'chum', 'rd')
  run(g)
  exercise(g.encounterIce(chum), pass)
  exercise(g.trash(chum), pass)
  const hand = g.runner.hand.length
  exercise(g.encounterIce(ice), pass)
  assert.equal(g.runner.hand.length, hand - 3)
  assert.equal(g.strength(ice), ice.card.strength)
  exercise(g.encounterIce(ice), pass)
  assert.equal(g.runner.hand.length, hand - 3)
})

test('Archer forfeits a scored agenda for a paid rez but ignores it for a free rez', () => {
  const g = fixture()
  const archer = install(g, 'archer', 'rd')
  assert.ok(registry.archer.rezRestriction!(g, archer, 0))
  scored(g, 'offworld_office')
  exercise(g.rez(archer))
  assert.equal(archer.rezzed, true)
  assert.equal(g.corp.scored.length, 0)
  assert.equal(live(g, 'archer', 'rd').rezzed, true)
})

test('Position and strength restrictions track current ice positions and advancement', () => {
  const g = fixture()
  const first = live(g, 'ice_wall', 'rd'), second = live(g, 'ice_wall', 'rd')
  const alpha = install(g, 'alpha'), wyrm = install(g, 'wyrm')
  const reason = (p: typeof alpha, q: typeof first) => interfaceReason(g, p, q, registry[p.id].breaker!)
  assert.ok(reason(alpha, first))
  assert.equal(reason(alpha, second), undefined)
  exercise(g.trash(second))
  assert.equal(reason(alpha, first), undefined)
  run(g).ice = first
  g.boost(first, -1)
  assert.equal(reason(wyrm, first), undefined)
  g.placeAdvancement(first, 1, first)
  assert.ok(reason(wyrm, first))
})

test('Hunter trace survives both bid prompts and a tie avoids the tag', () => {
  let g = fixture()
  g.active = 'runner'
  start(g)
  live(g, 'hunter', 'rd')
  step(g, 'credit')
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  for (let i = 0; !g.project(g.actingSeat).traceBid && i < 10; i++) step(g, 'continue')
  assert.ok(g.project('corp').traceBid)
  g = reopen(g)
  g.apply('corp', g.project('corp').actions[0].key)
  g = reopen(g)
  g.apply('runner', g.project('runner').actions[3].key)
  assert.equal(g.runner.tags, 0)
})

test('Femme pays for every subroutine on her chosen ice, including Sensei’s extra line', () => {
  const g = fixture()
  const ice = live(g, 'tollbooth', 'rd')
  install(g, 'femme_fatale')
  const sensei = live(g, 'sensei', 'rd')
  const r = run(g)
  r.phase = 'approach-ice'
  r.ice = ice
  exercise(g.fireSub(sensei, g.subs(sensei)[0]))
  g.active = 'runner'
  const credits = g.runner.credits
  exercise(g.encounterIce(ice), d => /bypass/i.test(d.prompt ?? '') ? 0 : pass(d))
  assert.equal(r.flags.bypass, 1)
  assert.equal(g.runner.credits, credits - 2)
  assert.equal(r.ended, false)
})

test('Data Hound takes only the trace margin and restores while ordering the private stack', () => {
  let g = fixture()
  g.active = 'runner'
  start(g)
  live(g, 'data_hound', 'rd')
  step(g, 'credit')
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  for (let i = 0; !g.project(g.actingSeat).traceBid && i < 10; i++) step(g, 'continue')
  const first = g.runner.deck.slice(0, 4).map(p => p.id)
  const answer = (index: number) => g.apply(g.actingSeat, g.project(g.actingSeat).actions[index].key)
  answer(2)
  answer(1)
  g = reopen(g)
  assert.equal(g.project('corp').actions.length, 3)
  assert.equal(g.project('runner').actions.length, 0)
  answer(0)
  g = reopen(g)
  answer(1)
  assert.deepEqual(g.runner.deck.slice(0, 3).map(p => p.id), [first[2], first[1], first[3]])
})

test('TMI derezzes on a tie and Chimera gains only the subtype from its latest rez', () => {
  const g = fixture()
  const tmi = install(g, 'tmi', 'rd')
  exercise(g.rez(tmi), d => d.side === 'runner' ? 2 : 0)
  assert.equal(tmi.rezzed, false)
  const ice = live(g, 'chimera', 'rd')
  assert.ok(g.subtype(ice, 'sentry'))
  exercise(g.emit('turnEnd'), pass)
  assert.equal(ice.rezzed, false)
  exercise(g.rez(ice, Infinity), () => 2)
  assert.ok(g.subtype(ice, 'barrier'))
  assert.equal(g.subtype(ice, 'sentry'), false)
})

test('Atman and Draco buy strength when entering play. Darwin must pay again each turn', () => {
  const g = fixture()
  const atman = add(g, 'atman')
  exercise(g.install(atman, undefined, Infinity), d => d.options.length > 2 ? 2 : 0)
  const draco = install(g, 'draco', 'rd')
  exercise(g.rez(draco, Infinity), () => 2)
  assert.equal(g.strength(atman), g.strength(draco))
  const darwin = install(g, 'darwin')
  g.active = 'runner'
  exercise(g.emit('turnStart'))
  assert.equal(darwin.counters.virus, 1)
  exercise(g.emit('turnStart'), pass)
  assert.equal(darwin.counters.virus, 1)
})

test('Bullfrog can lead the Runner to the outermost position of another server', () => {
  const g = fixture()
  live(g, 'ice_wall', 'hq')
  const frog = live(g, 'bullfrog', 'rd')
  const r = run(g)
  r.ice = frog
  exercise(g.fireSub(frog, g.subs(frog)[0]), d => d.side === 'runner' ? 1 : pick(d, 'HQ'))
  assert.equal(frog.server, 'hq')
  assert.equal(r.server, 'hq')
  assert.equal(r.position, 2)
})

test('Swordsman can trash AI only. Burke lets the Runner choose and Owl returns the survivor to the stack', () => {
  const g = fixture()
  const ai = install(g, 'crypsis'), wyrm = install(g, 'wyrm'), corroder = install(g, 'corroder')
  const sword = live(g, 'swordsman', 'rd')
  exercise(g.fireSub(sword, g.subs(sword)[0]), d => {
    assert.ok(!d.options.some(o => o.card === corroder.uid))
    return pick(d, wyrm)
  })
  assert.equal(wyrm.zone, 'discard')
  const burke = live(g, 'burke_bugs', 'rd')
  exercise(g.fireSub(burke, g.subs(burke)[0]), d => d.side === 'corp' ? 2 : pick(d, ai))
  assert.equal(ai.zone, 'discard')
  install(g, 'crypsis')
  const owl = live(g, 'owl', 'rd')
  exercise(g.fireSub(owl, g.subs(owl)[0]), d => pick(d, corroder))
  assert.equal(g.runner.deck[0], corroder)
})

test('Cell Portal always derezzes, whether the Runner jacks out or goes back outside', () => {
  for (const leave of [false,true]) {
    const g = fixture()
    const ice = live(g, 'cell_portal', 'rd')
    live(g, 'ice_wall', 'rd')
    const r = run(g)
    r.ice = ice
    exercise(g.fireSub(ice, g.subs(ice)[0]), leave ? () => 0 : pass)
    assert.equal(ice.rezzed, false)
    assert.equal(r.ended, leave)
    if (!leave) assert.equal(r.position, 2)
  }
})

test('Cyber-Cypher and Knight lock to different targets. Crypsis pays only after breaking', () => {
  const g = fixture()
  const ice = live(g, 'enigma', 'rd'), second = live(g, 'enigma', 'hq')
  const cypher = install(g, 'cyber_cypher'), knight = install(g, 'knight'), crypsis = install(g, 'crypsis')
  g.active = 'runner'
  g.runner.clicks = 4
  use(g, knight, d => pick(d, ice))
  assert.equal(knight.host, ice)
  assert.equal(interfaceReason(g, knight, ice, registry.knight.breaker!), undefined)
  assert.ok(interfaceReason(g, knight, second, registry.knight.breaker!))
  assert.ok(registry.cyber_cypher.choice!(g,cypher))
  const r = run(g)
  r.ice = ice
  r.subs = g.subs(ice).map(s => new EncounterRow(s))
  crypsis.counters.virus = 1
  exercise(g.emit('encounterEnd', ice))
  assert.equal(crypsis.counters.virus, 1)
  exercise(g.breakSubs(crypsis,1))
  exercise(g.emit('encounterEnd', ice))
  assert.equal(crypsis.counters.virus, 0)
  assert.equal(crypsis.zone, 'installed')
})

test('Data Raven can demand a tag on encounter. Matrix Analyzer can advance Ice Wall immediately', () => {
  const g = fixture()
  const raven = live(g, 'data_raven', 'rd'), wall = live(g, 'ice_wall', 'rd')
  const matrix = live(g, 'matrix_analyzer', 'rd')
  const r = run(g)
  r.ice = raven
  exercise(registry.data_raven.encounter!(g,raven), d => pick(d,/tag/))
  assert.equal(g.runner.tags, 1)
  r.ice = matrix
  exercise(registry.matrix_analyzer.encounter!(g,matrix), d => pick(d,wall,'Decline'))
  assert.equal(wall.counters.advancement, 1)
})

test('Howler installs a rezzed bioroid inside, while Minelayer installs unrezzed ice outside', () => {
  const g = fixture()
  const howler = live(g, 'howler', 'rd'), layer = live(g, 'minelayer', 'rd')
  const viktor = add(g, 'viktor_1_0','discard'), wall = add(g,'ice_wall')
  const r = run(g)
  r.ice = howler
  exercise(g.fireSub(howler,g.subs(howler)[0]), d => pick(d,viktor,'Decline'))
  assert.ok(viktor.rezzed)
  r.ice = layer
  exercise(g.fireSub(layer,g.subs(layer)[0]), d => pick(d,wall,'Decline'))
  assert.ok(!wall.rezzed)
  assert.deepEqual(g.servers.find(s=>s.id==='rd')!.ice, [viktor,howler,layer,wall])
  exercise(registry.howler.on!.runEnd(g,r.deferred![0]))
  assert.equal(howler.zone, 'discard')
  assert.ok(!viktor.rezzed)
})

test('Paying Pup, Pop-up Window and Swarm avoids damage, ending the run, and program loss', () => {
  const g = fixture()
  const program = install(g,'corroder')
  const r = run(g)
  g.runner.credits = 10
  for (const id of ['pup','pop_up_window','swarm']) {
    const ice = live(g,id,'rd')
    r.ice = ice
    if (id === 'swarm') g.placeAdvancement(ice,1,ice)
    for (const sub of g.subs(ice)) exercise(g.fireSub(ice,sub), d=>pick(d,/Pay/))
  }
  assert.equal(g.runner.credits,4)
  assert.ok(!r.ended)
  assert.equal(program.zone,'installed')
})

test('Each Wotan subroutine has a different price to continue', () => {
  const g = fixture()
  start(g)
  const ice = live(g,'wotan','rd')
  const program = install(g,'corroder')
  const r = run(g)
  r.ice = ice
  g.runner.clicks = 3
  g.runner.credits = 10
  const hand = g.runner.hand.length
  for (const sub of g.subs(ice)) exercise(g.fireSub(ice,sub), d=>pick(d,program,/Spend|Pay|Take 1/))
  assert.ok(!r.ended)
  assert.equal(g.runner.clicks,1)
  assert.equal(g.runner.credits,7)
  assert.equal(program.zone,'discard')
  assert.equal(g.runner.hand.length,hand-1)
})

test('Snoop trashes the chosen grip card. Yagura can move the top card of R&D to the bottom', () => {
  const g = fixture()
  start(g)
  const snoop = live(g,'snoop','rd')
  snoop.counters.power = 1
  const chosen = g.runner.hand[1]
  use(g,snoop,()=>1)
  assert.equal(chosen.zone,'discard')
  const yagura = live(g,'yagura','rd'), top = g.corp.deck[0]
  exercise(g.fireSub(yagura,g.subs(yagura)[0]))
  assert.equal(g.corp.deck.at(-1),top)
})

test('Tsurugi can pay to continue but Deus X prevents a net damage instance', () => {
  const g = fixture()
  start(g)
  const ice = live(g,'tsurugi','rd')
  const deus = install(g,'deus_x')
  const r = run(g)
  r.ice = ice
  const credits = g.corp.credits, hand = g.runner.hand.length
  exercise(g.fireSub(ice,g.subs(ice)[0]))
  assert.equal(g.corp.credits,credits-1)
  assert.ok(!r.ended)
  exercise(g.fireSub(ice,g.subs(ice)[1]), d => pick(d,/Prevent/))
  assert.equal(deus.zone,'discard')
  assert.equal(g.runner.hand.length,hand)
})

test('Wyrm must reach the ice strength before weakening it. Himitsu-Bako can escape to HQ', () => {
  const g = fixture()
  const ice = live(g, 'himitsu_bako', 'rd')
  const wyrm = install(g,'wyrm')
  const r = run(g)
  r.ice = ice
  const weaken = () => registry.wyrm.abilities!(g,wyrm,'runner',r.phase)
  assert.equal(weaken().length,0)
  g.boost(wyrm,2)
  exercise(weaken()[0].exec!())
  assert.equal(g.strength(ice),1)
  exercise(registry.himitsu_bako.abilities!(g,ice,'corp',r.phase)[0].exec!())
  assert.equal(ice.zone,'hand')
})

test('Compound subroutines apply damage before ending the run, tagging, or trashing the ice', () => {
  for (const [id, index, damage] of [
    ['data_mine',0,1], ['ichi_1_0',2,1], ['ichi_2_0',2,1],
    ['heimdall_2_0',1,1], ['shinobi',2,3], ['flare',0,2],
  ] as const) {
    const g = fixture()
    start(g)
    const ice = live(g,id,'rd')
    const r = run(g)
    r.ice = ice
    const hand = g.runner.hand.length
    exercise(g.fireSub(ice,g.subs(ice)[index]))
    assert.equal(g.runner.hand.length,hand-damage,id)
    if (id.startsWith('ichi')) assert.equal(g.runner.tags,1)
    else if (id==='data_mine') assert.equal(ice.zone,'discard')
    else assert.ok(r.ended,id)
  }
})

test('Howler restores during the install and derezzes the borrowed bioroid when the run ends', () => {
  let g = fixture()
  g.active = 'runner'
  start(g)
  const howler = live(g, 'howler', 'rd')
  const eli = add(g, 'eli_1_0', 'discard')
  step(g, 'credit')
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  for (let i = 0; !g.project('corp').actions.some(a => a.card === eli.uid) && i < 10; i++) step(g, 'continue')
  g.apply('corp', g.project('corp').actions.find(a => a.card === eli.uid)!.key)
  g = reopen(g)
  const cancel = g.project('corp').actions.find(a => a.label === 'Decline')
  assert.ok(cancel)
  g.apply('corp', cancel.key)
  const row = g.servers.find(s => s.id === 'rd')!.ice
  assert.deepEqual(row.map(p => p.id), [eli.id, howler.id])
  assert.ok(row[0].rezzed)
  for (let i = 0; g.run && i < 12; i++) step(g, 'continue')
  assert.ok(!g.run)
  assert.deepEqual(row.map(p => p.id), [eli.id])
  assert.ok(!row[0].rezzed)
})
