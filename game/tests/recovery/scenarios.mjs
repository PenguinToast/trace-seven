// Extra synthetic positions for rare branches of printed abilities. The
// recorder observes each genuine prompt and each completed child transaction.
import { Match } from '../../engine.ts'
import { registry } from '../../registry.ts'
import { decks } from '../../catalog.ts'
import { secondRemoteRun } from '../../engine/cards/shared/runs.ts'
import { add, fixture, fire, next, play, put, rez, run, use } from '../rulings/rigCases.ts'

function operation(id, prepare, answer = next) {
  const g = fixture()
  g.active = 'corp'
  prepare(g)
  play(g.play(add(g, id)), answer)
}

operation('bring_them_home', g => {
  g.corp.points = 3
  g.flags.lastTrash = 1
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
})
operation('sudden_commandment', g => { g.corp.points = 3 }, d => d.options.length - 1)
operation('greasing_the_palm', g => { g.runner.tags = 1; add(g, 'palisade') })
operation('trust_operation', g => { g.runner.tags = 1; put(g, 'daily_casts') })
operation('scapegoat', g => { put(g, 'daily_casts') }, d => d.options.length === 2 ? 1 : 0)
operation('kakurenbo', g => { add(g, 'nico_campaign'); add(g, 'hedge_fund') })
operation('cultivate', g => {
  for (const id of ['palisade', 'tithe', 'offworld_office', 'nico_campaign', 'konjin']) add(g, id, 'deck')
})

{
  const g = fixture()
  g.active = 'corp'
  const books = add(g, 'off_the_books')
  g.move(books, 'scored')
  books.counters.agenda = 1
  const target = add(g, 'palisade', 'deck')
  play(registry.off_the_books.on.turnEnd(g, books), d => Math.max(0, d.options.findIndex(o => o.card === target.uid)))
}
{
  const g = fixture()
  const p = add(g, 'aggressive_trendsetting')
  g.move(p, 'scored')
  play(registry[p.id].on.trash(g, p))
}
{
  const g = fixture('editorial_division_ad_nihilum')
  add(g, 'oppo_research', 'deck')
  add(g, 'hypoxia', 'deck')
  play(g.badPublicity(1))
}
{
  const g = fixture()
  add(g, 'palisade')
  const asset = rez(g, 'vaporframe_fabricator', 'new')
  play(g.trash(asset))
}
{
  const g = fixture()
  put(g, 'nico_campaign', 'new')
  put(g, 'offworld_office', 'new')
  const hannah = put(g, 'hannah_wheels_pilintra')
  use(g, hannah)
  use(g, hannah)
  play(secondRemoteRun(g, add(g, 'trick_shot')))
}
{
  const g = fixture()
  g.active = 'corp'
  for (const id of ['tithe', 'palisade']) add(g, id, 'deck')
  const p = add(g, 'tocsin')
  play(registry.tocsin.handAbilities(g, p, 'corp', 'action')[0].exec())
}
{
  const g = fixture()
  add(g, 'hedge_fund')
  add(g, 'sure_gamble')
  const agenda = add(g, 'sisyphus_protocol')
  g.move(agenda, 'scored')
  const ice = rez(g, 'tithe')
  run(g, ice)
  play(registry[agenda.id].on.passIce(g, agenda, ice), d => {
    const i = d.options.findIndex(o => o.mode === 'trash')
    return i >= 0 ? i : next(d)
  })
}
{
  const g = fixture()
  const ice = rez(g, 'lamplighter')
  run(g, ice)
  fire(g, ice)
}
{
  const g = fixture()
  rez(g, 'letheia_nisei')
  let bid = 0
  play(g.makeRun('hq'), d => d.psiBid ? bid++ : next(d))
}
{
  const g = fixture()
  for (const id of ['cleaver', 'carmen', 'daily_casts', 'sure_gamble', 'unity', 'telework_contract']) add(g, id, 'deck')
  use(g, put(g, 'gachapon'))
}
{
  const g = fixture()
  for (const id of ['hq', 'rd', 'archives']) g.flags['success:' + id] = 1
  for (const id of ['cleaver', 'carmen', 'daily_casts', 'sure_gamble', 'unity', 'gachapon']) add(g, id, 'deck')
  use(g, put(g, 'the_wizards_chest'))
}
{
  const g = fixture()
  use(g, put(g, 'hyperbaric'))
  play(registry.umbrella.breaker.onBreak(g, put(g, 'umbrella')))
}
{
  const g = fixture()
  add(g, 'cleaver')
  play(g.play(add(g, 'window_of_opportunity')))
}
{
  const g = fixture()
  add(g, 'cleaver', 'deck')
  const card = add(g, 'into_the_depths')
  run(g).flags.passed = 1
  play(registry[card.id].on.success(g, card), d => {
    const i = d.options.findIndex(o => o.label.includes('Install a program'))
    return i >= 0 ? i : next(d)
  })
}
{
  const g = fixture()
  const tree = put(g, 'world_tree')
  const console = put(g, 'hermes')
  add(g, 'gachapon', 'deck')
  while (g.memory() < g.maxMemory()) put(g, 'unity')
  play(registry.world_tree.on.success(g, tree), d => Math.max(0, d.options.findIndex(o => o.card === console.uid)))
}
{
  const g = fixture()
  const ice = put(g, 'palisade', 'hq')
  g.host(ice, add(g, 'hush'))
  play(registry.hermes.on.score(g, put(g, 'hermes')))
  const nanuq = put(g, 'nanuq')
  g.host(nanuq, add(g, 'sure_gamble'))
  play(registry.nanuq.on.score(g, nanuq))
}
{
  const g = new Match('tag-mission', decks['starter-corp'], decks['starter-runner'], 'receipt')
  play(g.tag(1))
}
{
  // Synthetic stress case. Today's pool has only one unique prevention
  // source per side. Two simultaneous copies exercise the priority picker
  // and its pending installation identities without inventing a new rule.
  const g = fixture()
  const shield = put(g, 'airbladex_jsrf_ed')
  const copy = add(g, shield.id)
  g.runner.hand.shift()
  Object.assign(copy, { zone: 'installed', installed: g.serial, faceup: true, counters: { power: 2 } })
  g.rig.push(copy)
  add(g, 'sure_gamble')
  run(g)
  play(g.damage(1))
}
