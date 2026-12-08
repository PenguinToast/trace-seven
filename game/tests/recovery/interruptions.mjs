// Additional real nested interruptions. Stop at the child decision, before
// the native generator can continue. The frozen reader exercises the forks.
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { decks } from '../../catalog.ts'
import { planHeist } from '../../heist/model.ts'
import { registry } from '../../registry.ts'
import { positionAt } from '../../engine/effects.ts'
import { subroutineDefinitions } from '../../engine/encounterSubs.ts'
import { add, fixture, next, options, put, rez, run } from '../rulings/rigCases.ts'

function interrupt(owner, flow, answer = next) {
  let step = flow.next()
  for (let i = 0; i < 20 && !step.done; i++) {
    if (positionAt(step.value).active.some(a => (a.owner.card ?? '@' + a.owner.mechanic) === owner)) return
    step = flow.next(answer(step.value))
  }
  assert.fail('No interruption for ' + owner)
}

// The Class Act interrupts the first draw, including draws initiated by
// damage reactions, an activated identity and successful-run abilities.
for (const [id, event] of [
  ['vrcation'], ['ashen_epilogue'], ['dreamnet', 'success'], ['jailbreak', 'success'],
  ['raindrops_cut_stone', 'runEnd'], ['hoshiko_shiro_untold_protagonist', 'turnStart'],
  ['virtual_intelligence_p_i_you_can_call_me_vic', 'activate'], ['esa_afontov_eco_insurrectionist', 'damage'],
]) {
  const identity = ['turnStart', 'activate', 'damage'].includes(event)
  const g = fixture(undefined, identity ? id : undefined)
  put(g, 'the_class_act')
  const p = identity ? g.runner.identity : id === 'dreamnet' ? put(g, id) : add(g, id)
  if (event === 'success' || event === 'runEnd') {
    const r = run(g)
    r.source = p
    r.successful = true
    r.flags['eligible:hq'] = 1
    g.flags.success = 1
    if (event === 'runEnd') p.counters.power = 1
  }
  if (event === 'turnStart') p.marks.face = 1
  if (event === 'damage') g.flags.coreDamage = 1
  interrupt(id, event === 'activate' ? options(g, p)[0].exec()
    : event ? registry[id].on[event](g, p) : g.play(p))
}

// The OB identity reacts to the Corp trashing a rezzed card, including
// out-of-turn costs. A campaign takes its final credits only once.
for (const id of ['nico_campaign', 'anthill_excavation_contract', 'otto_campaign', 'idiosyncresis',
  'clearinghouse', 'prana_condenser', 'bass_ch1r180g4', 'hype_machine', 'cybersand_harvester']) {
  const g = fixture('ob_superheavy_logistics_extract_export_excel')
  g.active = 'corp'
  add(g, 'sure_gamble')
  const p = rez(g, id, 'new')
  if (id === 'cybersand_harvester') p.counters.credit = 2
  if (p.counters.credit) p.counters.credit = 1
  if (id === 'hype_machine') put(g, 'offworld_office', p.server)
  if (id === 'prana_condenser') p.counters.power = 1
  if (id === 'clearinghouse' || id === 'idiosyncresis') p.counters.advancement = 1
  interrupt(id, registry[id].on?.turnStart?.(g, p) ?? options(g, p)[0].exec())
}

// Damage can be interrupted before the hit or while handling the trashed grip.
for (const id of ['diviner', 'empiricist', 'stick_and_poke', 'hypoxia', 'bangun_when_disaster_strikes', 'topan_ormas_leader']) {
  const g = fixture(id === 'bangun_when_disaster_strikes' ? id : undefined, id === 'topan_ormas_leader' ? id : undefined)
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  put(g, 'buffer_drive')
  if (id === 'hypoxia') {
    g.active = 'corp'
    g.runner.tags = 1
    interrupt(id, g.play(add(g, id)))
  } else if (id === g.corp.identity.id) {
    interrupt(id, registry[id].on.access(g, g.corp.identity))
  } else if (id === g.runner.identity.id) {
    add(g, 'unity')
    interrupt(id, options(g, g.runner.identity)[0].exec())
  } else {
    rez(g, 'prana_condenser', 'new')
    const ice = rez(g, id === 'stick_and_poke' ? 'palisade' : id)
    run(g, ice).phase = 'encounter-ice'
    const sub = id === 'stick_and_poke'
      ? [...subroutineDefinitions()].find(([, [source, name]]) => source === id && name === 'granted')[0]
      : g.subs(ice)[id === 'empiricist' ? 1 : 0]
    interrupt(id, g.fireSub(ice, sub))
  }
}

// Manually allocating recurring stealth credits must finish the paid effect.
for (const id of ['afterimage', 'mu_safecracker', 'lampades', '@stealth-boost']) {
  const g = fixture()
  g.manualFunding.runner = true
  for (let i = 0; i < 3; i++) put(g, 'mantle').counters.credit = 1
  const ice = rez(g, 'tithe')
  run(g, ice).phase = 'encounter-ice'
  const p = put(g, id === '@stealth-boost' ? 'afterimage' : id)
  interrupt(id, id === '@stealth-boost' ? options(g, p, 'encounter-ice')[0].exec()
    : id === 'lampades' ? registry[id].accessAbilities(g, p, add(g, 'nico_campaign'))[0].exec()
    : id === 'mu_safecracker' ? registry[id].on.success(g, p) : registry[id].on.encounter(g, p, ice))
}

{
  const g = fixture()
  g.move(add(g, 'aggressive_trendsetting'), 'scored')
  const t = put(g, 'nico_campaign', 'new')
  run(g, undefined, t.server)
  const p = put(g, 'gourmand')
  interrupt(p.id, registry[p.id].accessAbilities(g, p, t)[0].exec())
}

for (const id of ['caveat_emptor', 'petty_cash', 'peer_review', 'realloc', 'nonequivalent_exchange']) {
  const g = fixture('the_zwicky_group_invisible_hands')
  g.active = 'corp'
  add(g, 'hedge_fund')
  add(g, 'tithe')
  if (id === 'realloc') {
    rez(g, 'tithe')
    rez(g, 'palisade')
  }
  interrupt(id, g.play(add(g, id)))
}

for (const id of ['byte', 'nihilo_agent', 'witch_hunt', 'rotary']) {
  const g = fixture('nbn_reality_plus')
  if (id === 'byte') {
    add(g, 'sure_gamble')
    interrupt(id, registry[id].ambush(g, put(g, id, 'new')))
  } else if (id === 'rotary') {
    run(g).flags['breaching:hq'] = 1
    interrupt(id, registry[id].on.breach(g, put(g, id)))
  } else if (id === 'witch_hunt') {
    const p = add(g, id)
    g.move(p, 'scored')
    p.marks.scored = g.serial
    interrupt(id, registry[id].on.actionEnd(g, p))
  } else {
    g.active = 'corp'
    interrupt(id, registry[id].on.turnEnd(g, rez(g, id, 'new')))
  }
}

{
  const g = new Match('mission-tag', { ...decks['starter-corp'], identity: 'nbn_reality_plus' },
    decks['starter-runner'], 'receipt')
  interrupt('@mission', g.tag(1))
}

for (const id of ['self_modifying_code', 'prognostic_q_loop', 'baker']) {
  const g = fixture()
  g.manualFunding.runner = true
  const p = put(g, id)
  for (let i = 0; i < 2; i++) put(g, 'mantle').counters.credit = 1
  if (id === 'baker') {
    run(g, undefined, 'archives').source = p
    interrupt(id, registry[id].on.beforeApproach(g, p), () => 1)
  } else interrupt(id, options(g, p)[0].exec())
}

for (const id of ['superdeep_borehole', 'vulture_fund']) {
  const g = fixture('editorial_division_ad_nihilum')
  g.active = 'corp'
  add(g, 'hypoxia', 'deck')
  interrupt(id, id === 'vulture_fund' ? g.play(add(g, id)) : registry[id].on.turnStart(g, rez(g, id, 'new')))
}

{
  const g = fixture()
  const p = put(g, 'umbrella')
  const ice = rez(g, 'diviner')
  put(g, 'monkeywrench')
  run(g, ice).phase = 'encounter-ice'
  interrupt('@subroutine-break', g.breakSubs(p, 1, true))
}
{
  const g = fixture()
  const p = put(g, 'banner')
  put(g, 'mantle').counters.credit = 1
  g.manualFunding.runner = true
  run(g, rez(g, 'palisade')).phase = 'encounter-ice'
  interrupt('banner', options(g, p, 'encounter-ice')[0].exec())
}
{
  // Evidence previously allowed accepting a payout or pushing on. Preserve
  // recovery at the end-of-turn choice even on contemporary Heist rules.
  const heist = planHeist('swift', 2, 4, 'evidence')
  const g = new Match('evidence', decks['starter-corp'], decks['starter-runner'], { heist, setup: {
    servers: [{ id: 'remote1', root: ['urtica_cipher'] }, { id: 'remote2', root: ['nico_campaign'] }],
  } })
  for (const s of g.servers.slice(-2)) {
    const t = g.trashMany([...s.root], 'runner').next()
    assert.ok(t.done)
  }
  interrupt('@extraction', g.heist.endTurn(g))
}
