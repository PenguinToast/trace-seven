import { cardAbilities } from '../../engine/actions.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { priorityStep, runIce } from '../../decisionLabels.ts'
import { registry } from '../../registry.ts'
import { EncounterRow } from '../../engine/encounterSubs.ts'
import { InvalidBreak } from '../../engine/errors.ts'
import { playedMove } from '../../engine/playbackMove.ts'
import { interfaceReason, printedBreak } from '../../engine/breakRequirements.ts'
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
  const zero = g.project('corp').actions[0].key
  g['current'].options.reverse()
  g.apply('corp', zero)
  assert.equal(g.project('runner').traceBid?.corp, 0)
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

test('NRDB 11 1112 · Gemini deals its bonus damage even when the Runner matches the trace', () => {
  const g = fixture()
  start(g)
  const ice = live(g, 'gemini', 'rd')
  g.corp.credits = 20
  g.runner.credits = 20
  const hand = g.runner.hand.length
  exercise(g.fireSub(ice, g.subs(ice)[0]), d => d.side === 'corp' ? 3 : 5)
  assert.equal(g.runner.hand.length, hand - 1)
  exercise(g.fireSub(ice, g.subs(ice)[0]), d => d.side === 'corp' ? 3 : 0)
  assert.equal(g.runner.hand.length, hand - 3)
})

test('Mother Goddess tracks odd advancements, rezzed ice, and the loss of a borrowed subtype', () => {
  const g = fixture()
  const ice = live(g, 'mother_goddess', 'rd')
  const wolf = live(g, 'lycan', 'rd')
  assert.ok(g.subtype(ice, 'sentry'))
  g.placeAdvancement(wolf, 1, wolf)
  assert.ok(!g.subtype(ice, 'sentry'))
  assert.ok(g.subtype(ice, 'code gate'))
  exercise(g.trash(wolf))
  assert.ok(!g.subtype(ice, 'code gate'))
})

test('BlacKat breaks one normally or three when the credit came from a stealth card', () => {
  for (const stealth of [false, true]) {
    const g = fixture()
    const ice = live(g, 'hive', 'rd')
    const cat = install(g, 'blackat')
    if (stealth) install(g, 'mantle')
    g.runner.credits = stealth ? 0 : 1
    const r = run(g)
    r.ice = ice
    r.subs = g.subs(ice).map(s => new EncounterRow(s))
    g.boost(cat, 10)
    const stop = registry.blackat.abilities!(g, cat, 'runner', r.phase).find(o => o.breakCount)!
    exercise(stop.exec!())
    assert.equal(r.subs.filter(s => s.broken).length, stealth ? 3 : 1)
    assert.equal(g.runner.credits, 0)
  }
})

test('Grail ice reveals any two matching cards and gains their subroutines in the chosen order', () => {
  for (const id of ['galahad', 'merlin', 'lancelot']) {
    const g = fixture()
    const ice = live(g, id, 'rd'), first = add(g, 'merlin'), second = add(g, 'lancelot')
    const r = run(g)
    r.ice = ice
    exercise(registry[id].encounter!(g, ice), d => pick(d, first, second))
    const subs = g.subs(ice)
    assert.equal(subs.length, 3)
    assert.equal(subs[1].effect.subEffect?.damage, 2)
    assert.ok(subs[2].effect.subEffect?.trash)
    assert.equal(first.zone, 'hand')
    run(g)
    assert.equal(g.subs(ice).length, 1)
  }
})

test('Architect cannot be trashed while active. Its first subroutine installs from a private five-card preview', () => {
  const g = fixture()
  const architect = live(g, 'architect', 'rd')
  exercise(g.trashMany([architect], 'runner'))
  assert.equal(architect.zone, 'installed')
  const first = add(g, 'ice_wall', 'deck')
  exercise(g.fireSub(architect, g.subs(architect)[0]), d => pick(d, first, 'HQ', 'Decline'))
  assert.equal(first.zone, 'installed')
  assert.ok(!first.rezzed)
})

test('Wendigo blocks the selected program. Markus allows the Runner to trash a different card', () => {
  const g = fixture()
  const wendigo = live(g, 'wendigo', 'rd'), markus = live(g, 'markus_1_0', 'rd')
  const a = install(g, 'corroder'), b = install(g, 'crypsis')
  const r = run(g)
  r.ice = wendigo
  exercise(g.fireSub(wendigo, g.subs(wendigo)[0]), d => pick(d, a))
  assert.ok(r.flags['noUse:' + a.uid])
  r.ice = markus
  exercise(g.fireSub(markus, g.subs(markus)[0]), d => pick(d, b))
  assert.equal(b.zone, 'discard')
  assert.equal(a.zone, 'installed')
})

test('The Corp can alternate Errand Boy’s credit and draw modes. Winning Troll’s trace costs a click to continue', () => {
  const g = fixture()
  const errand = live(g, 'errand_boy', 'rd'), troll = live(g, 'troll', 'rd')
  const credits = g.corp.credits, hand = g.corp.hand.length
  exercise(g.fireSub(errand, g.subs(errand)[0]))
  exercise(g.fireSub(errand, g.subs(errand)[1]), () => 1)
  assert.equal(g.corp.credits, credits + 1)
  assert.equal(g.corp.hand.length, hand + 1)
  const r = run(g)
  r.ice = troll
  g.runner.clicks = 2
  exercise(registry.troll.encounter!(g, troll))
  assert.equal(g.runner.clicks, 1)
  assert.ok(!r.ended)
})

test('Builder can advance either eligible ice. Wormhole can resolve the resulting Searchlight trace', () => {
  const g = fixture()
  const builder = live(g, 'builder', 'rd'), light = live(g, 'searchlight', 'rd'), worm = live(g, 'wormhole', 'rd')
  exercise(g.fireSub(builder, g.subs(builder)[0]), d => pick(d, light))
  assert.equal(light.counters.advancement, 1)
  exercise(g.fireSub(worm, g.subs(worm)[0]), d => pick(d, light))
  assert.equal(g.runner.tags, 1)
  g.active = 'corp'
  g.corp.clicks = 2
  use(g, builder, d => pick(d, 'HQ'))
  assert.equal(builder.server, 'hq')
})

test('Crick installs from Archives. NEXT Gold counts rezzed NEXT ice when trashing programs', () => {
  const g = fixture()
  const crick = live(g, 'crick', 'archives')
  const silver = add(g, 'next_silver', 'discard')
  add(g, 'ice_wall', 'discard')
  exercise(g.fireSub(crick, g.subs(crick)[0]), d => pick(d, silver, 'HQ', 'Decline'))
  exercise(g.rez(silver, Infinity))
  const gold = live(g, 'next_gold', 'rd')
  const a = install(g, 'corroder'), b = install(g, 'mimic'), c = install(g, 'yog_0')
  exercise(g.fireSub(gold, g.subs(gold)[1]), d => pick(d, c, b))
  assert.equal(b.zone, 'discard')
  assert.equal(c.zone, 'discard')
  assert.equal(a.zone, 'installed')
})

test('Turing can consume three clicks to continue. Clairvoyant Monitor advances and ends the run on a mismatch', () => {
  const g = fixture()
  const turing = live(g, 'turing', 'rd'), monitor = live(g, 'clairvoyant_monitor', 'rd')
  const r = run(g)
  r.ice = turing
  g.runner.clicks = 3
  exercise(g.fireSub(turing, g.subs(turing)[0]))
  assert.equal(g.runner.clicks, 0)
  assert.ok(!r.ended)
  r.ice = monitor
  exercise(g.fireSub(monitor, g.subs(monitor)[0]), d => d.side === 'runner' ? 1 : pick(d, turing))
  assert.equal(turing.counters.advancement, 1)
  assert.ok(r.ended)
})

test('Lab Dog and It’s a Trap both consume themselves, even after the chosen card is trashed', () => {
  const g = fixture()
  start(g)
  const dog = live(g, 'lab_dog', 'rd')
  const trap = install(g, 'its_a_trap', 'rd')
  const hand = g.runner.hand.length
  exercise(g.emit('expose', trap))
  assert.equal(g.runner.hand.length, hand - 2)
  exercise(g.rez(trap, Infinity))
  const hardware = install(g, 'desperado'), program = install(g, 'mimic')
  install(g, 'mantle')
  exercise(g.fireSub(dog, g.subs(dog)[0]), d => pick(d, hardware))
  exercise(g.fireSub(trap, g.subs(trap)[0]), d => pick(d, program))
  for (const p of [dog, trap, hardware, program]) assert.equal(p.zone, 'discard')
})

test('Enforcer forfeits the chosen agenda and targets only consoles with its third subroutine', () => {
  const g = fixture()
  const ice = install(g, 'enforcer_1_0', 'rd')
  const console = install(g, 'desperado'), hardware = install(g, 'mantle')
  const first = scored(g, 'offworld_office')
  scored(g, 'offworld_office')
  g.corp.credits = 20
  exercise(g.rez(ice), d => pick(d, first))
  assert.ok(!g.corp.scored.includes(first))
  exercise(g.fireSub(ice, g.subs(ice)[2]), d => pick(d, console))
  assert.equal(console.zone, 'discard')
  assert.equal(hardware.zone, 'installed')
})

test('Chameleon returns after discard. Study Guide buys lasting strength while Faust discards for a single encounter', () => {
  const g = fixture()
  start(g)
  g.active = 'runner'
  const chameleon = install(g, 'chameleon')
  exercise(g.emit('turnEnd'), pass)
  assert.equal(chameleon.zone, 'hand')
  const guide = install(g, 'study_guide'), faust = install(g, 'faust'), ice = live(g, 'ice_wall', 'rd')
  const r = run(g)
  r.ice = ice
  r.subs = g.subs(ice).map(s => new EncounterRow(s))
  exercise(registry.study_guide.abilities!(g, guide, 'runner', r.phase)[0].exec!())
  const hand = g.runner.hand.length, strength = g.strength(faust)
  const menu = () => registry.faust.abilities!(g, faust, 'runner', r.phase)
  exercise(menu().find(o => o.dynamic === 'pump')!.exec!())
  exercise(menu().find(o => o.breakCount)!.exec!())
  assert.equal(g.strength(faust), strength + 2)
  assert.equal(g.runner.hand.length, hand - 2)
  assert.ok(r.subs[0].broken)
  run(g)
  assert.equal(g.strength(guide), 1)
  assert.equal(g.strength(faust), strength)
})

test('Archangel springs from R&D and resumes its trace inside the interrupted access', () => {
  let g = fixture(true)
  g.active = 'runner'
  start(g)
  install(g, 'corroder')
  const ice = add(g, 'archangel', 'deck')
  g.corp.credits = 4
  step(g, 'credit')
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  for (let i = 0; i < 15 && !g.project('corp').traceBid; i++) {
    const side = g.actingSeat, view = g.project(side)
    g.apply(side, (view.actions.find(a => a.label === 'Yes') ?? view.actions.find(a => a.kind === 'continue') ?? view.actions[0]).key)
  }
  const encounter = g.project('corp').run?.ice
  assert.ok(encounter && encounter !== ice.uid)
  const viewers = ['corp', 'runner', 'spectator'] as const
  for (const viewer of viewers) assert.equal(g.project(viewer).traceBid?.uid, encounter)
  g = reopen(g)
  for (const viewer of viewers) {
    const v = g.project(viewer)
    assert.equal(v.run?.ice, encounter)
    assert.equal(v.traceBid?.uid, encounter)
    assert.ok(!JSON.stringify(v).includes(ice.uid))
  }
  for (let i = 0; i < 15 && g.run; i++) {
    const side = g.actingSeat, view = g.project(side)
    g.apply(side, (view.actions.find(a => a.label === 'Yes') ?? view.actions.find(a => a.kind === 'continue') ?? view.actions[0]).key)
  }
  assert.equal(g.corp.deck[0].uid, ice.uid)
  for (const side of viewers) {
    const result = g.project(side).events?.find(e => e.kind === 'trace')
    assert.equal(result?.id, ice.id)
    assert.equal(result?.uid, encounter)
    assert.equal(result?.action?.uid, encounter)
  }
  assert.ok(g.runner.hand.some(p => p.id === 'corroder'))
  assert.ok(!g.run)
})

test('a hosted bioroid exposes its live subroutines after rez and warns before they fire', () => {
  let g = fixture(true)
  g.active = 'runner'
  start(g)
  const host = live(g, 'awakening_center', 'rd')
  const ice = install(g, 'viktor_1_0', 'host/' + host.uid)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  assert.equal(runIce(g.project('runner'), ice.uid), undefined)
  step(g, 'select', ice)
  const v = g.project('runner')
  assert.equal(priorityStep(v)?.label, 'Let 2 subroutines fire')
  const offer = v.actions.find(a => a.breakQuote)!
  const plan = { breakPlan: { ice: ice.uid, subs: [0] } }
  const move = playedMove(v, offer.key, plan)
  assert.ok(move.kind === 'break')
  assert.deepEqual(move.ice, { id: ice.id, uid: ice.uid })
  g.apply('runner', offer.key, plan)
  g = reopen(g)
  for (const viewer of ['runner', 'corp', 'spectator'] as const) {
    const after = g.project(viewer)
    assert.equal(after.runner.clicks, v.runner.clicks - 1)
    assert.deepEqual(runIce(after)?.subs?.map(s => s.broken), [true, false])
  }
  assert.equal(priorityStep(g.project('runner'))?.fires, true)
  step(g, 'continue')
  assert.equal(g.runner.core, 0)
  assert.ok(!g.run)
})

test('a selective break on accessed ice targets only this encounter and survives recovery', () => {
  let g = fixture(true)
  g.active = 'runner'
  start(g)
  install(g, 'gordian_blade')
  const hidden = add(g, 'herald', 'deck').uid
  let previous = hidden
  for (let access = 0; access < 2; access++) {
    g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
    step(g, 'continue')
    const v = g.project('runner')
    const ice = v.run!.temporaryIce!
    const offer = v.actions.find(a => a.breakQuote)!
    assert.equal(priorityStep(v)?.fires, true)
    assert.equal(offer.breakQuote!.ice, ice.uid)
    assert.equal(ice.id, 'herald')
    assert.notEqual(ice.uid, hidden)
    assert.notEqual(ice.uid, previous)
    assert.throws(() => g.apply('runner', offer.key, { breakPlan: { ice: previous, subs: [0] } }), InvalidBreak)
    const plan = { breakPlan: { ice: ice.uid, subs: [0] } }
    const move = playedMove(v, offer.key, plan)
    assert.ok(move.kind === 'break')
    assert.deepEqual(move.ice, { id: 'herald', uid: ice.uid })
    g.apply('runner', offer.key, plan)
    g = reopen(g)
    for (const viewer of ['runner', 'corp', 'spectator'] as const) {
      const after = g.project(viewer)
      assert.ok(!JSON.stringify(after).includes(hidden))
      assert.equal(after.runner.credits, v.runner.credits - 1)
      assert.deepEqual(after.run!.temporaryIce!.subs!.map(s => s.broken), [true, false])
      const receipt = after.events!.findLast(e => e.kind === 'run' && e.break)
      assert.ok(receipt?.kind === 'run')
      assert.equal(receipt.break!.ice.uid, ice.uid)
      assert.deepEqual(receipt.break!.indices, [0])
    }
    step(g, 'continue')
    g.apply('runner', g.project('runner').actions.find(a => a.access === 'leave')!.key)
    assert.equal(g.corp.deck[0].uid, hidden)
    previous = ice.uid
  }
})

test('Harvester discards excess cards and a Deva swap changes the applicable interface condition', () => {
  const g = fixture()
  start(g)
  const ice = live(g, 'harvester', 'rd')
  exercise(g.fireSub(ice, g.subs(ice)[0]))
  assert.equal(g.runner.hand.length, g.handSize('runner'))
  const a = install(g, 'sadyojata'), b = add(g, 'vamadeva')
  add(g, 'aghora')
  use(g, a, d => pick(d, b))
  assert.equal(a.zone, 'hand')
  assert.equal(b.zone, 'installed')
  assert.ok(interfaceReason(g, b, ice, registry.vamadeva.breaker!))
  const wall = live(g, 'ice_wall', 'rd')
  assert.equal(interfaceReason(g, b, wall, registry.vamadeva.breaker!), undefined)
})

test('Endless Hunger stops only the end-the-run line. Interrupt taxes it and an ordinary interface', () => {
  const g = fixture()
  const interrupt = live(g, 'interrupt_0', 'rd'), ice = live(g, 'enigma', 'rd')
  const hunger = install(g, 'endless_hunger'), burner = install(g, 'desperado')
  const r = run(g)
  r.ice = interrupt
  exercise(g.fireSub(interrupt, g.subs(interrupt)[0]))
  r.ice = ice
  r.subs = g.subs(ice).map(s => new EncounterRow(s))
  g.boost(hunger, 5)
  g.runner.credits = 10
  const menu = () => cardAbilities(g, 'runner', { phase: 'encounter-ice' })
  const stop = menu().find(a => a.card === hunger.uid && a.breakCount)!
  assert.equal(stop.creditCost, 1)
  exercise(stop.exec!(), d => pick(d, burner))
  assert.ok(r.subs[1].broken && !r.subs[0].broken)
  assert.equal(burner.zone, 'discard')
  exercise(g.trash(hunger))
  const blade = install(g, 'gordian_blade')
  assert.equal(menu().find(a => a.card === blade.uid && a.breakCount)!.creditCost, 2)
})

test('Magnet can blank Knight on a new host. Brahman can return itself after a break', () => {
  const g = fixture()
  const first = live(g, 'ice_wall', 'rd'), second = live(g, 'ice_wall', 'rd')
  const a = install(g, 'knight'), b = install(g, 'knight')
  g.rehost(first, a)
  g.rehost(second, b)
  const magnet = install(g, 'magnet', 'rd')
  exercise(g.rez(magnet, Infinity), d => pick(d, b))
  assert.equal(b.host, magnet)
  const r = run(g)
  r.ice = magnet
  r.subs = g.subs(magnet).map(s => new EncounterRow(s))
  assert.ok(!cardAbilities(g, 'runner', { phase: r.phase }).some(o => o.card === b.uid))
  const brahman = install(g, 'brahman')
  exercise(g.breakSubs(brahman, 1))
  exercise(g.emit('encounterEnd', magnet), d => pick(d, brahman))
  assert.equal(g.runner.deck[0].id, 'brahman')
})

test('Fairchild’s versions let the Runner choose sliding prices, including trashing instead of paying', () => {
  const g = fixture()
  start(g)
  const a = install(g, 'mimic'), b = install(g, 'corroder')
  const three = live(g, 'fairchild_3_0', 'rd'), base = live(g, 'fairchild', 'rd')
  g.runner.credits = 16
  const r = run(g)
  r.ice = three
  exercise(g.fireSub(three, g.subs(three)[0]))
  exercise(g.fireSub(three, g.subs(three)[1]), d => pick(d, a, /Trash/))
  assert.equal(a.zone, 'discard')
  assert.equal(g.runner.credits, 13)
  r.ice = base
  for (const s of g.subs(base)) exercise(g.fireSub(base, s), d => pick(d, b, /Pay|core/))
  assert.ok(!r.ended)
  assert.equal(b.zone, 'discard')
  assert.equal(g.runner.credits, 5)
})

test('Data Ward can be paid on encounter. DNA Tracker drains after damage, and advanced Mausolus ends after tagging', () => {
  const g = fixture()
  start(g)
  const ward = live(g, 'data_ward', 'rd'), dna = live(g, 'dna_tracker', 'rd'), mausolus = live(g, 'mausolus', 'rd')
  g.runner.credits = 7
  const r = run(g)
  r.ice = ward
  exercise(registry.data_ward.encounter!(g, ward))
  assert.equal(g.runner.tags, 0)
  const hand = g.runner.hand.length
  exercise(g.fireSub(dna, g.subs(dna)[1]))
  assert.equal(g.runner.hand.length, hand - 1)
  assert.equal(g.runner.credits, 2)
  g.placeAdvancement(mausolus, 3, mausolus)
  exercise(g.fireSub(mausolus, g.subs(mausolus)[2]))
  assert.ok(r.ended)
  assert.equal(g.runner.tags, 1)
})

test('Sherlock and Mind Game send the selected programs to the bottom of the stack', () => {
  const g = fixture()
  const first = install(g, 'mimic'), second = install(g, 'corroder'), third = install(g, 'yog_0')
  const sherlock = live(g, 'sherlock_2_0', 'rd'), mind = live(g, 'mind_game', 'rd')
  const r = run(g)
  r.ice = sherlock
  exercise(g.fireSub(sherlock, g.subs(sherlock)[0]), d => pick(d, first))
  assert.equal(g.runner.deck.at(-1), first)
  r.ice = mind
  exercise(g.fireSub(mind, g.subs(mind)[0]), d => d.side === 'runner' && d.options.length === 3 ? 1 : pick(d, second, 'Yes', 'HQ'))
  assert.ok(r.ended)
  assert.equal(r.server, 'hq')
  assert.equal(g.runner.deck.at(-1), second)
  assert.equal(third.zone, 'installed')
})

test('Herald can pay to advance and Macrophage and Bulwark trash chosen programs', () => {
  const g = fixture()
  const target = install(g, 'ice_wall', 'hq'), herald = live(g, 'herald', 'rd')
  exercise(g.fireSub(herald, g.subs(herald)[1]), d => d.options.length === 3 ? 2 : pick(d, target))
  assert.equal(target.counters.advancement, 2)
  const virus = install(g, 'crypsis'), b = install(g, 'crypsis'), c = install(g, 'corroder')
  const macrophage = live(g, 'macrophage', 'rd'), bulwark = live(g, 'bulwark', 'rd')
  exercise(g.fireSub(macrophage, g.subs(macrophage)[1]), d => pick(d, virus))
  assert.equal(virus.zone, 'discard')
  exercise(g.fireSub(bulwark, g.subs(bulwark)[0]), d => pick(d, c))
  assert.equal(c.zone, 'discard')
  assert.equal(b.zone, 'installed')
})

test('Paperclip installs itself from the heap and its chosen boost also bounds the break count', () => {
  const g = fixture(), ice = live(g, 'hive', 'rd')
  const clip = add(g, 'paperclip', 'discard')
  g.runner.credits = 10
  const r = run(g)
  r.ice = ice
  r.subs = g.subs(ice).map(s => new EncounterRow(s))
  exercise(g.emit('encounter', ice))
  assert.equal(clip.zone, 'installed')
  const action = registry.paperclip.abilities!(g, clip, 'runner', r.phase)[0]
  let choosing = true
  exercise(action.exec!(), () => choosing ? (choosing = false, 2) : 0)
  assert.equal(r.subs.filter(s => s.broken).length, 3)
})

test('Fawkes splits a variable payment, while Dai V requires two stealth credits for the whole ice', () => {
  const g = fixture(), ice = live(g, 'ice_wall', 'rd')
  const fawkes = install(g, 'fawkes'), mantle = install(g, 'mantle'), dai = install(g, 'dai_v')
  const r = run(g)
  r.ice = ice
  r.subs = g.subs(ice).map(s => new EncounterRow(s))
  const strength = g.strength(fawkes)
  exercise(registry.fawkes.abilities!(g, fawkes, 'runner', r.phase)[0].exec!(), () => 1)
  assert.equal(g.strength(fawkes), strength + 2)
  assert.equal(mantle.counters.credit, 0)
  const choices = () => registry.dai_v.abilities!(g, dai, 'runner', r.phase)
  assert.equal(choices().length, 0)
  mantle.counters.credit = 2
  exercise(choices()[0].exec!())
  assert.ok(r.subs.every(s => s.broken))
  assert.equal(mantle.counters.credit, 0)
})

test('One stealth credit alone falls short of Architect, adding a pool credit lets Fawkes break it', () => {
  for (const amount of [1, 2]) {
    const g = fixture(), ice = live(g, 'architect', 'rd')
    const fawkes = install(g, 'fawkes'), mantle = install(g, 'mantle')
    const r = run(g)
    r.ice = ice
    r.subs = g.subs(ice).map(s => new EncounterRow(s))
    const credits = g.runner.credits
    exercise(registry.fawkes.abilities!(g, fawkes, 'runner', r.phase)[0].exec!(), () => amount - 1)
    assert.equal(mantle.counters.credit, 0)
    assert.equal(g.runner.credits, credits - (amount - 1))
    assert.equal(g.strength(fawkes), 1 + amount)
    const offer = printedBreak(g, fawkes, registry.fawkes.breaker!, r.phase)
    assert.ok(offer)
    assert.equal(!offer.reason, amount === 2)
  }
})

test('Saker can return to grip for a derez only after personally breaking every subroutine', () => {
  const g = fixture(), ice = live(g, 'ice_wall', 'rd')
  const p = install(g, 'saker')
  const r = run(g)
  r.ice = ice
  r.subs = g.subs(ice).map(s => new EncounterRow(s))
  const menu = () => registry.saker.abilities!(g, p, 'runner', r.phase)
  assert.equal(menu().length, 0)
  exercise(g.breakSubs(p, 1))
  exercise(menu()[0].exec!())
  assert.equal(ice.rezzed, false)
  assert.equal(p.zone, 'hand')
})

test('Kitsune selects the first HQ access, skips roots and trashes itself after the breach', () => {
  const g = fixture(); start(g)
  const kitsune = live(g, 'kitsune', 'hq'), aumakua = install(g, 'aumakua'), agenda = add(g, 'offworld_office')
  const r = run(g); r.ice = kitsune
  exercise(g.fireSub(kitsune, g.subs(kitsune)[0]), d => pick(d, agenda, /Steal/))
  assert.equal(kitsune.zone, 'discard')
  assert.equal(agenda.zone, 'scored')
  assert.ok(!aumakua.counters.virus && !r.flags.skipRoot)
  const shiro = live(g, 'shiro', 'rd'); r.ice = shiro
  const op = add(g, 'hedge_fund'); g.move(op, 'deck')
  for (const s of g.subs(shiro)) exercise(g.fireSub(shiro, s), d => pick(d, op, 'No', /Leave/))
  assert.equal(aumakua.counters.virus, 1)
  assert.ok(!r.flags.skipRoot)
})

test('Kitsune waits through a private access decision in a live match', () => {
  let g = fixture()
  g.active = 'runner'
  start(g)
  live(g, 'kitsune', 'hq')
  const agenda = add(g, 'offworld_office')
  step(g, 'credit')
  g.apply('runner', g.project('runner').actions.find(o => o.kind === 'run' && o.server === 'hq')!.key)
  for (let i = 0; i < 12 && !g.project('corp').actions.some(o => o.card === agenda.uid); i++)step(g, 'continue')
  g.apply('corp', g.project('corp').actions.find(o => o.card === agenda.uid)!.key)
  g = reopen(g)
  g.apply('runner', g.project('runner').actions.find(o => /Steal/.test(o.label))!.key)
  assert.ok(g.corp.discard.some(q => q.id === 'kitsune'))
  assert.ok(g.runner.scored.some(q => q.uid === agenda.uid))
})

test('Hortum searches and ends the run only after the advanced mode finishes', () => {
  const g = fixture(); start(g)
  const hortum = live(g, 'hortum', 'rd'), r = run(g); r.ice = hortum
  const a = install(g, 'aumakua')
  hortum.counters.advancement = 3
  const n = g.corp.hand.length, credits = g.corp.credits
  for (const s of g.subs(hortum)) exercise(g.fireSub(hortum, s))
  assert.equal(g.corp.credits, credits + 4)
  assert.equal(g.corp.hand.length, n + 2)
  assert.ok(r.ended && registry.hortum.denyAI!(g, hortum) && a.zone === 'installed')
})
test('Search, stack ordering, damage and hand moves preserve the selected physical cards', () => {
  const g = fixture(); start(g)
  const watch = live(g, 'watchtower', 'rd'), tapestry = live(g, 'tapestry', 'rd'), nerine = live(g, 'nerine_2_0', 'rd'), weir = live(g, 'weir', 'rd'), hail = live(g, 'hailstorm', 'rd')
  const q = g.corp.deck[2], r = run(g)
  r.ice = watch
  exercise(g.fireSub(watch, g.subs(watch)[0]), d => pick(d, q))
  assert.equal(q.zone, 'hand')
  r.ice = tapestry
  exercise(g.fireSub(tapestry, g.subs(tapestry)[2]), d => pick(d, q))
  assert.equal(g.corp.deck[0], q)
  r.ice = nerine
  exercise(g.fireSub(nerine, g.subs(nerine)[0]), d => pick(d, 'Yes'))
  assert.equal(q.zone, 'hand')
  const grip = g.runner.hand.slice()
  exercise(g.encounterIce(live(g, 'data_loop', 'rd')), d => pick(d, grip[1], grip[0]))
  assert.deepEqual(g.runner.deck.slice(0, 2), [grip[1], grip[0]])
  r.ended = false
  r.ice = weir
  exercise(g.fireSub(weir, g.subs(weir)[1]), d => pick(d, grip[2]))
  assert.equal(grip[2].zone, 'discard')
  r.ice = hail
  exercise(g.fireSub(hail, g.subs(hail)[0]), d => pick(d, grip[2]))
  assert.ok(!g.runner.discard.includes(grip[2]))
})
test('The Runner chooses Bloodletter’s victim, while Machicolation and Holmegaard let the Corp choose', () => {
  const g = fixture(); start(g)
  const blood = live(g, 'bloodletter', 'rd'), holm = live(g, 'holmegaard', 'rd'), mach = live(g, 'machicolation_b', 'rd')
  const a = install(g, 'mimic'), b = install(g, 'corroder'), c = install(g, 'daily_casts'), r = run(g)
  r.ice = blood
  exercise(g.fireSub(blood, g.subs(blood)[0]), d => pick(d, a))
  assert.equal(a.zone, 'discard')
  r.ice = holm
  exercise(g.fireSub(holm, g.subs(holm)[1]))
  assert.equal(b.zone, 'discard')
  r.ice = mach
  exercise(g.fireSub(mach, g.subs(mach)[0]))
  assert.equal(c.zone, 'discard')
})
test('Counter interfaces charge at turn start and Mammon empties at turn end', () => {
  const g = fixture(); start(g)
  const war = install(g, 'god_of_war'), mammon = install(g, 'mammon')
  g.runner.credits = 5
  exercise(registry.god_of_war.on!.turnStart(g, war), d => pick(d, 'Yes'))
  assert.equal(war.counters.virus, 2)
  exercise(registry.mammon.on!.turnStart(g, mammon), () => 2)
  assert.equal(g.runner.credits, 3)
  assert.equal(mammon.counters.power, 2)
  exercise(registry.mammon.on!.turnEnd(g, mammon))
  assert.ok(!mammon.counters.power)
  const ice = live(g, 'authenticator', 'hq'); const r = run(g); r.ice = ice
  exercise(registry.authenticator.encounter!(g, ice), d => pick(d, 'Yes'))
  assert.ok(r.flags.bypass)
  assert.equal(g.runner.tags, 2)
})
test('Each disposable bypass works below strength; Flashbang must match to derez instead', () => {
  for (const [id, target] of [['demara', 'palisade'], ['lustig', 'tithe'], ['abagnale', 'diviner'], ['flashbang', 'tithe']]) {
    const g = fixture(); start(g)
    const p = install(g, id), ice = live(g, target, 'rd'), r = run(g)
    r.ice = ice; r.phase = 'encounter-ice'; r.subs = g.subs(ice).map(s => new EncounterRow(s))
    r.boosts[p.uid] = id === 'flashbang' ? 5 : -10
    g.runner.credits = 10
    const ability = registry[id].abilities!(g, p, 'runner', r.phase)[0]
    exercise(ability.exec!())
    if (id === 'flashbang') assert.ok(!ice.rezzed && g.runner.credits === 4)
    else assert.ok(p.zone === 'discard' && r.flags.bypass)
  }
})
test('Passing a fully broken gate allows one swap; passing a sentry mills R&D only for resolved arrows', () => {
  const g = fixture(); start(g)
  const inv = install(g, 'inversificator'), per = install(g, 'persephone')
  const a = live(g, 'diviner', 'rd'), b = live(g, 'tithe', 'hq'), r = run(g)
  r.ice = a; r.subs = g.subs(a).map(s => new EncounterRow(s))
  for (const row of r.subs) { row.broken = true; row.by = inv }
  exercise(g.emit('passIce', a), d => pick(d, b))
  assert.equal(a.server, 'hq')
  r.ice = b; r.lastEncountered = b.marks; r.subs = g.subs(b).map(s => new EncounterRow(s)); r.subs[0].fired = true
  const stack = g.runner.deck[0], rd = g.corp.deck[0]
  exercise(g.emit('passIce', b), d => pick(d, 'Yes'))
  assert.equal(stack.zone, 'discard')
  assert.equal(rd.zone, 'discard')
  assert.equal(per.zone, 'installed')
})

test('SYNC BRE stacks negative central accesses; Holmegaard prevents the attacked breach entirely', () => {
  const g = fixture(); start(g)
  const sync = live(g, 'sync_bre', 'rd'), holm = live(g, 'holmegaard', 'rd'), r = run(g)
  r.server = 'rd'; r.ice = sync
  for (let i = 0; i < 2; i++)exercise(g.fireSub(sync, g.subs(sync)[1]))
  assert.equal(r.flags.accessPenalty, 2)
  r.extra = 1
  exercise(g.breach('rd'), pass)
  assert.equal(r.accessed, 0)
  r.ice = holm
  exercise(g.fireSub(holm, g.subs(holm)[0]))
  assert.ok(r.flags.noAccess)
  const breaches = g.flags['breach:rd']
  exercise(g.breach('rd'), pass)
  assert.equal(g.flags['breach:rd'], breaches)
})
test('Mass-Driver suppresses the first three subroutines of just the next encounter', () => {
  const g = fixture(); start(g)
  const mass = install(g, 'mass_driver'), ice = live(g, 'enigma', 'rd'), r = run(g)
  r.server = 'rd'
  exercise(g.emit('fullBreak', mass))
  exercise(g.encounterIce(ice), pass)
  assert.ok(!r.ended)
  exercise(g.encounterIce(ice), pass)
  assert.ok(r.ended)
})

test('The Corp can resume choosing a resource or an icebreaker to trash during a live run', () => {
  for (const [id, victim, bystander] of [
    ['holmegaard', 'corroder', 'mimic'],
    ['machicolation_b', 'daily_casts', 'earthrise_hotel'],
  ]) {
    let g = fixture()
    g.active = 'runner'
    start(g)
    live(g, id, 'rd')
    const target = install(g, victim), other = install(g, bystander)
    step(g, 'credit')
    g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
    for (let i = 0; i < 18 && !g.project('corp').actions.some(a => a.card === target.uid); i++) {
      const v = g.project(g.project('corp').decision)
      const a = v.actions.find(o => o.kind === 'continue') ?? v.actions[0]
      g.apply(v.side, a.key)
    }
    g = reopen(g)
    const offers = g.project('corp').actions
    assert.ok(offers.some(a => a.card === other.uid))
    g.apply('corp', offers.find(a => a.card === target.uid)!.key)
    assert.ok(g.runner.discard.some(t => t.uid === target.uid))
    assert.ok(g.rig.some(t => t.uid === other.uid))
  }
})

test('Satellite Grid projects an advancement on each ice without creating a spendable counter', () => {
  const g = fixture()
  const grid = live(g, 'satellite_grid', 'rd')
  const wall = live(g, 'ice_wall', 'rd'), tyrant = live(g, 'tyrant', 'rd')
  const other = live(g, 'ice_wall', 'hq')
  assert.equal(g.strength(wall), g.strength(other) + 1)
  assert.equal(g.subs(tyrant).length, 1)
  assert.ok(!tyrant.counters.advancement)
  exercise(g.trash(grid))
  assert.equal(g.strength(wall), g.strength(other))
  assert.equal(g.subs(tyrant).length, 0)
})

test('Bloom installs inward or on a different server and Satellite Grid projects counters without placing them', () => {
  const g = fixture(); start(g)
  live(g, 'satellite_grid', 'hq')
  const bloom = live(g, 'bloom', 'hq'), r = run(g); r.ice = bloom; r.server = 'hq'
  const one = add(g, 'ice_wall'), two = add(g, 'masvingo')
  exercise(g.fireSub(bloom, g.subs(bloom)[0]), d => pick(d, one, 'R&D', 'Decline'))
  exercise(g.fireSub(bloom, g.subs(bloom)[1]), d => pick(d, two, 'Decline'))
  assert.equal(one.server, 'rd')
  assert.deepEqual(g.servers.find(s => s.id === 'hq')!.ice, [two, bloom])
  exercise(g.rez(two, Infinity))
  assert.equal(two.counters.advancement, 1)
  assert.equal(g.subs(two).length, 2)
  const od = live(g, 'oduduwa', 'hq')
  exercise(registry.oduduwa.encounter!(g, od), d => pick(d, one))
  assert.equal(one.counters.advancement, 2)
})
test('Loki gains a sentry’s subroutines before its own and shuffles the Runner’s grip to continue', () => {
  const g = fixture(); start(g)
  const loki = live(g, 'loki', 'hq'), target = live(g, 'tithe', 'rd'), r = run(g); r.ice = loki; r.phase = 'encounter-ice'
  r.subs = g.subs(loki).map(s => new EncounterRow(s))
  exercise(registry.loki.encounter!(g, loki), d => pick(d, target))
  assert.ok(g.subtype(loki, 'sentry'))
  assert.deepEqual(r.subs.slice(0, -1).map(s => s.label), g.subs(target).map(s => s.label))
  assert.equal(r.subs.filter(s => s.native).length, 1)
  exercise(g.fireSub(loki, g.subs(loki).at(-1)!), d => pick(d, 'Yes'))
  assert.equal(g.runner.hand.length, 0)
  assert.ok(!r.ended)
  run(g)
  assert.equal(g.subs(loki).length, 1)
})
test('Metamorph swaps installed ice and Sand Storm carries the run to a different server', () => {
  const g = fixture(); start(g)
  const m = live(g, 'metamorph', 'hq'), a = live(g, 'palisade', 'rd'), b = live(g, 'sand_storm', 'archives'), r = run(g); r.ice = m; r.server = 'hq'
  exercise(g.fireSub(m, g.subs(m)[0]), d => pick(d, a, b))
  assert.equal(a.server, 'archives')
  assert.equal(b.server, 'rd')
  r.ice = b; r.server = 'rd'; r.phase = 'encounter-ice'
  exercise(g.fireSub(b, g.subs(b)[0]), d => pick(d, 'HQ'))
  assert.equal(b.zone, 'discard')
  assert.equal(r.server, 'hq')
})
test('NRDB 975 · Breaking Mirāju redirects to Archives and derezzes it, unlike letting its subroutine resolve', () => {
  const g = fixture(); start(g)
  const ice = live(g, 'miraju', 'rd'), r = run(g); r.ice = ice; r.phase = 'encounter-ice'
  const q = g.corp.hand[0]
  exercise(g.fireSub(ice, g.subs(ice)[0]), d => pick(d, q, 'Yes'))
  assert.equal(q.zone, 'deck')
  assert.ok(ice.rezzed)
  r.subs = g.subs(ice).map(s => new EncounterRow(s)); r.subs[0].broken = true
  exercise(g.emit('encounterEnd', ice), pass)
  assert.equal(r.server, 'archives')
  assert.ok(!ice.rezzed)
})
test('Tithonium can exchange an agenda for its rez and ends the run after trashing a resource', () => {
  const g = fixture(); start(g)
  const t = install(g, 'tithonium', 'hq')
  scored(g, 'offworld_office')
  const res = install(g, 'daily_casts')
  g.corp.credits = 0
  exercise(g.rez(t))
  assert.equal(g.corp.scored.length, 0)
  assert.ok(t.rezzed)
  const r = run(g); r.ice = t
  exercise(g.fireSub(t, g.subs(t)[2]))
  assert.equal(res.zone, 'discard')
  assert.ok(r.ended)
})
test('Anansi, Sadaka, Tithonium and Mirāju resume across choices during live ice resolution', () => {
  for (const id of ['anansi', 'sadaka', 'tithonium', 'miraju']) {
    let g = fixture(); g.active = 'runner'; start(g)
    live(g, id, 'rd')
    install(g, 'daily_casts')
    install(g, 'earthrise_hotel')
    const corpHand = g.corp.hand.length
    const res = g.rig[0]
    step(g, 'credit')
    g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
    for (let i = 0; i < 55 && g.run; i++) {
      g = reopen(g)
      const v = g.project(g.project('corp').decision)
      const a = v.actions.find(o => o.kind === 'continue') ?? v.actions.find(o => o.card === res.uid) ?? v.actions.find(o => o.label === 'Yes') ?? v.actions[0]
      g.apply(v.side, a.key)
    }
    assert.ok(!g.run, id)
    if (id === 'sadaka' || id === 'tithonium') assert.ok(g.runner.discard.some(q => q.uid === res.uid), id)
    if (id === 'miraju') assert.equal(g.corp.hand.length, corpHand)
    if (id === 'anansi') assert.equal(g.corp.hand.length, corpHand + 1)
  }
})
test('NEXT Sapphire counts all rezzed NEXT ice when drawing and moving cards', () => {
  const g = fixture(); start(g)
  const ice = live(g, 'next_sapphire', 'rd'), diamond = live(g, 'next_diamond', 'hq')
  const one = add(g, 'hedge_fund', 'discard'), two = add(g, 'hedge_fund', 'discard')
  const r = run(g); r.ice = ice
  const n = g.corp.hand.length
  exercise(g.fireSub(ice, g.subs(ice)[0]), () => 2)
  assert.equal(g.corp.hand.length, n + 2)
  exercise(g.fireSub(ice, g.subs(ice)[1]), d => pick(d, one, two))
  assert.equal(g.corp.hand.length, n + 4)
  exercise(g.fireSub(ice, g.subs(ice)[2]), d => pick(d, one, two))
  assert.equal(g.corp.hand.length, n + 2)
  assert.ok(diamond.rezzed)
})
test('Jua lets the Runner choose which selected card returns to the stack and locks installation this turn', () => {
  const g = fixture(); start(g)
  const ice = live(g, 'jua', 'rd'), a = install(g, 'corroder'), b = install(g, 'mimic'), c = install(g, 'daily_casts')
  const r = run(g); r.ice = ice
  exercise(registry.jua.encounter!(g, ice))
  exercise(g.fireSub(ice, g.subs(ice)[0]), d => d.side === 'corp' ? pick(d, a, c) : pick(d, c))
  assert.ok(g.rig.includes(b) && g.rig.includes(a))
  assert.equal(g.runner.deck[0], c)
  assert.ok(!g.canInstall(c, Infinity))
})
test('Damage alternatives, six tolls and self-trashing ambush arrows apply independently', () => {
  const g = fixture(); start(g)
  const a = install(g, 'daily_casts'), kamali = live(g, 'kamali_1_0', 'hq'), mlinzi = live(g, 'mlinzi', 'hq'), endless = live(g, 'endless_eula', 'hq')
  const aimor = live(g, 'aimor', 'hq'), mganga = live(g, 'mganga', 'hq'), r = run(g)
  const hand = g.runner.hand.length, n = g.runner.deck.length
  r.ice = kamali
  exercise(g.fireSub(kamali, g.subs(kamali)[0]), d => pick(d, a))
  assert.equal(a.zone, 'discard')
  r.ice = mlinzi
  exercise(g.fireSub(mlinzi, g.subs(mlinzi)[2]))
  assert.equal(g.runner.deck.length, n - 4)
  r.ice = aimor
  exercise(g.fireSub(aimor, g.subs(aimor)[0]))
  assert.equal(g.runner.deck.length, n - 7)
  assert.equal(aimor.zone, 'discard')
  r.ice = mganga
  exercise(g.fireSub(mganga, g.subs(mganga)[0]))
  assert.equal(g.runner.hand.length, hand - 1)
  assert.equal(mganga.zone, 'discard')
  g.runner.credits = 9
  r.ice = endless
  for (const s of g.subs(endless)) exercise(g.fireSub(endless, s))
  assert.equal(g.runner.credits, 3)
})
test('Anarch virus breakers can spend other cards’ counters for either strength or a break', () => {
  const g = fixture(); start(g)
  const p = install(g, 'yusuf'), q = install(g, 'musaazi'), ice = live(g, 'ice_wall', 'rd'), r = run(g); r.ice = ice; r.phase = 'encounter-ice'
  r.subs = g.subs(ice).map(s => new EncounterRow(s))
  exercise(g.emit('success'), d => pick(d, 'Yes'))
  q.counters.virus++
  const abilities = () => registry.yusuf.abilities!(g, p, 'runner', r.phase)
  exercise(abilities().find(a => !a.breakCount)!.exec!(), d => pick(d, q))
  exercise(abilities().find(a => a.breakCount)!.exec!(), d => pick(d, q))
  assert.ok(r.subs[0].broken)
  assert.ok(!q.counters.virus)
  assert.equal(p.counters.virus, 1)
})
test('Painting ice is optional once per turn for each copy, and Puffer power costs memory', () => {
  const g = fixture(); start(g)
  const p = install(g, 'puffer')
  g.runner.clicks = 4
  const memory = g.memory()
  use(g, p)
  assert.equal(g.memory(), memory + 1)
  use(g, p, () => 1)
  assert.equal(g.memory(), memory)
  exercise(g.trash(p))
  const a = install(g, 'laamb'), b = install(g, 'engolo'), ice = live(g, 'tithe', 'hq'), r = run(g)
  r.ice = ice; g.runner.credits = 6
  exercise(g.emit('encounter', ice), d => pick(d, 'Yes'))
  assert.ok(g.subtype(ice, 'code gate') && g.subtype(ice, 'barrier'))
  assert.equal(g.runner.credits, 2)
  assert.equal(a.marks.painted, b.marks.painted)
})

test('Baba Yaga uses the price and duration of a hosted interface with its own strength and break credit', () => {
  const g = fixture(); start(g)
  const p = install(g, 'baba_yaga'), blade = install(g, 'gordian_blade'), ice = live(g, 'enigma', 'rd'), r = run(g)
  r.ice = ice; r.phase = 'encounter-ice'; r.subs = g.subs(ice).map(s => new EncounterRow(s))
  g.rehost(p, blade); g.runner.credits = 10
  const options = () => registry.baba_yaga.abilities!(g, p, 'runner', r.phase)
  assert.ok(!options().some(o => o.breakCount))
  exercise(options()[0].exec!())
  exercise(options()[0].exec!())
  exercise(options().find(o => o.breakCount)!.exec!())
  assert.equal(g.runner.credits, 7)
  assert.equal(r.subs[0].by, p)
  assert.equal(g.strength(p), 2)
  assert.equal(r.flags['strength:' + p.uid], 2)
})
test('Ika breaks only its host, and a Thimblerig swap preserves hosting', () => {
  const g = fixture(); start(g)
  const p = install(g, 'ika'), a = live(g, 'thimblerig', 'rd'), b = live(g, 'tithe', 'hq')
  g.runner.credits = 6
  use(g, p, d => pick(d, b))
  assert.equal(p.host, b)
  exercise(registry.thimblerig.on!.passIce(g, a), d => pick(d, b))
  assert.equal(p.host, b)
  assert.equal(b.server, 'rd')
  assert.equal(g.runner.credits, 4)
})
test('Meridian enters the Runner score area at negative value; Gatekeeper shuffles revealed agendas', () => {
  const g = fixture(); start(g)
  const ice = live(g, 'meridian', 'rd'), gate = live(g, 'gatekeeper', 'hq'), r = run(g)
  r.ice = ice
  exercise(g.fireSub(ice, g.subs(ice)[0]))
  assert.equal(ice.marks.bonusPoints, -1)
  assert.ok(g.runner.scored.includes(ice))
  assert.equal(g.strength(gate), 6)
  const a = add(g, 'offworld_office', 'discard'), b = add(g, 'offworld_office')
  r.ice = gate
  exercise(g.fireSub(gate, g.subs(gate)[0]), d => pick(d, '2', a, b, 'Decline'))
  assert.equal(a.zone, 'deck')
  assert.equal(b.zone, 'deck')
})
test('Otoroshi lets the Runner pay to avoid accessing a newly advanced remote root card', () => {
  const g = fixture(); start(g)
  const ice = live(g, 'otoroshi', 'rd'), agenda = install(g, 'offworld_office', 'new'), r = run(g)
  g.runner.credits = 5; r.ice = ice
  exercise(g.fireSub(ice, g.subs(ice)[0]), d => pick(d, agenda, '3', /Pay/))
  assert.equal(agenda.counters.advancement, 3)
  assert.equal(g.runner.credits, 2)
  assert.equal(agenda.zone, 'installed')
  exercise(g.fireSub(ice, g.subs(ice)[0]), d => pick(d, agenda, '1', /Steal/))
  assert.equal(agenda.zone, 'scored')
})
test('Peeping Tom adds matching grip types and Hydra’s later arrows see a newly received tag', () => {
  const g = fixture(); start(g)
  add(g, 'sure_gamble')
  const p = live(g, 'peeping_tom', 'rd'), hydra = live(g, 'hydra', 'hq'), r = run(g)
  r.ice = p; r.phase = 'encounter-ice'
  exercise(registry.peeping_tom.encounter!(g, p))
  assert.equal(g.subs(p).length, g.runner.hand.filter(q => q.card.type === 'event').length)
  exercise(g.fireSub(p, g.subs(p)[0]), d => pick(d, 'Yes'))
  assert.equal(g.runner.tags, 1)
  r.ice = hydra
  const n = g.corp.credits
  exercise(g.fireSub(hydra, g.subs(hydra)[1]))
  assert.equal(g.corp.credits, n + 5)
})
test('Formicary moves inward when rezzed on server approach and stops a run if damage is declined', () => {
  const g = fixture(); start(g)
  const p = install(g, 'formicary', 'rd')
  g.corp.credits = 10
  exercise(g.makeRun('hq'), d => d.side === 'corp' && d.focus === p ? pick(d, 'Yes') : pass(d))
  assert.ok(p.rezzed)
  assert.equal(p.server, 'hq')
  assert.ok(!g.flags.success)
})
test('Slot Machine reveals cards after rotating the stack and Border Control can sacrifice itself on its server', () => {
  const g = fixture(); start(g)
  const slots = live(g, 'slot_machine', 'rd'), border = live(g, 'border_control', 'rd'), r = run(g)
  r.ice = slots; r.server = 'rd'; r.phase = 'encounter-ice'
  for (let i = 0; i < 3; i++)g.move(add(g, 'sure_gamble'), 'deck')
  const top = add(g, 'corroder'); g.move(top, 'deck')
  exercise(registry.slot_machine.encounter!(g, slots))
  assert.equal(g.runner.deck.at(-1), top)
  const n = g.corp.credits
  exercise(g.fireSub(slots, g.subs(slots)[1]))
  exercise(g.fireSub(slots, g.subs(slots)[2]), d => pick(d, border))
  assert.equal(g.corp.credits, n + 3)
  assert.equal(border.counters.advancement, 3)
  exercise(registry.border_control.abilities!(g, border, 'corp', r.phase)[0].exec!())
  assert.ok(r.ended)
  assert.equal(border.zone, 'discard')
})

test('Jua cannot move a card back to the stack when fewer than two installed cards can be chosen', () => {
  const g = fixture(); start(g)
  const ice = live(g, 'jua', 'rd'), b = install(g, 'corroder')
  run(g).ice = ice
  exercise(g.fireSub(ice, g.subs(ice)[0]), () => { throw Error('No pair of targets') })
  assert.equal(b.zone, 'installed')
})

test('A failed trace on TMI returns priority to the Corp, who can pay its rez cost again', () => {
  const g = fixture(); g.active = 'runner'; start(g)
  const ice = install(g, 'tmi', 'rd')
  g.corp.credits = 10
  step(g, 'credit')
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  for (const boost of [2, 0]) {
    step(g, 'rez', ice)
    g.apply('corp', g.project('corp').actions[0].key)
    g.apply('runner', g.project('runner').actions[boost].key)
    assert.equal(ice.rezzed, boost === 0)
  }
  assert.equal(g.corp.credits, 4)
})

test('Information Sifting resumes the chosen pile, without granting an extra ordinary HQ access', () => {
  let g = fixture(); g.active = 'runner'; start(g)
  const op = add(g, 'information_sifting'), first = add(g, 'offworld_office'), second = add(g, 'pad_campaign')
  step(g, 'credit'); step(g, 'play', op); step(g, 'continue')
  for (const p of [first, second]) g.apply('corp', g.project('corp').actions.find(a => a.card === p.uid)!.key)
  g.apply('corp', g.project('corp').actions.find(a => a.label === 'Decline')!.key)
  g.apply('runner', g.project('runner').actions[0].key)
  for (let i = 0; i < 2; i++) {
    g = reopen(g)
    g.apply('runner', g.project('runner').actions[0].key)
  }
  assert.equal(g.runner.scored.length, 1)
  assert.equal(g.runner.scored[0].id, first.id)
  assert.ok(g.corp.hand.some(t => t.uid === second.uid))
  assert.ok(!g.run)
})

test('Paying with Muertos Gang Member resolves its free rez before drawing or trashing the ice for Prey', () => {
  for (const hunt of [false, true]) {
    let g = fixture(); g.active = 'runner'; start(g)
    const target = install(g, 'pad_campaign', 'new'), gang = install(g, 'muertos_gang_member')
    const hand = g.runner.hand.length
    if (hunt) {
      live(g, 'ice_wall', 'rd'); install(g, 'corroder')
      const op = add(g, 'prey')
      step(g, 'credit'); step(g, 'play', op)
      for (let i = 0; i < 14 && g.actingSeat === 'runner'; i++) {
        const choices = g.project('runner').actions
        const answer = choices.find(t => /Fully break/.test(t.label)) ??
          choices.find(t => t.kind === 'continue' || t.label === 'R&D' || t.label === 'Yes') ??
          choices.find(t => t.card === gang.uid)!
        g.apply('runner', answer.key)
      }
      assert.ok(g.installed('corp').some(t => t.id === 'ice_wall'))
    } else {
      step(g, 'credit'); step(g, 'ability', gang)
    }
    assert.equal(gang.zone, 'discard')
    const credits = g.corp.credits
    g = reopen(g)
    g.apply('corp', g.project('corp').actions.find(a => a.card === target.uid)!.key)
    assert.ok(g.installed('corp').some(t => t.uid === target.uid && t.rezzed))
    assert.equal(g.corp.credits, credits)
    if (hunt) assert.ok(g.corp.discard.some(t => t.id === 'ice_wall'))
    else assert.equal(g.runner.hand.length, hand + 1)
  }
})
