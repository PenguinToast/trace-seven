import test from 'node:test'
import assert from 'node:assert/strict'
import { fixture, install, live } from '../rulings/corpRulingsHelpers.ts'
import { mode, answer, finish, begin, rezRoot, use, start } from './roots.ts'

for (const [id, counter, amount] of [
  ['adonis_campaign', 'credit', 12], ['eve_campaign', 'credit', 16], ['marilyn_campaign', 'credit', 8],
  ['anthill_excavation_contract', 'credit', 8], ['otto_campaign', 'credit', 6],
  ['private_contracts', 'credit', 14], ['regolith_mining_license', 'credit', 15],
  ['dr_vientiane_keeling', 'power', 1], ['nico_campaign', 'credit', 9], ['launch_campaign', 'credit', 6],
  ['public_support', 'power', 3], ['rex_campaign', 'power', 3], ['drudge_work', 'power', 3],
  ['nihilo_agent', 'power', 3], ['perfect_recall', 'power', 1], ['urban_renewal', 'power', 3],
  ['superdeep_borehole', 'badPub', 6],
] as const) test(id + ' loads its reserve after paying the rez cost', () => {
  const g = fixture(true), root = install(g, id, 'new')
  g.corp.credits = 30
  start(g)
  rezRoot(g, root)
  finish(g)
  assert.equal(g.corp.credits, 30 - Number(root.card.cost))
  assert.equal(root.counters[counter], amount)
})

for (const [id, bp, credits, draw] of [
  ['spin_doctor', 1, 0, 2], ['elizabeth_mills', 0, 0, 0], ['reality_threedee', 2, 0, 0],
  ['advanced_assembly_lines', 1, 3, 0], ['lily_lockwell', 1, 0, 3],
] as const) test(id + ' resolves its immediate rez effect once', () => {
  const g = fixture(true), root = install(g, id, 'new')
  g.corp.badPub = 1
  start(g)
  rezRoot(g, root)
  finish(g)
  assert.deepEqual([g.corp.badPub, g.corp.credits, g.corp.hand.length], [bp, 5 + credits - Number(root.card.cost), 6 + draw])
})

for (const [id, gain, draw, runner] of [
  ['adonis_campaign', 3, 0, 0], ['eve_campaign', 2, 0, 0], ['anthill_excavation_contract', 4, 1, 0],
  ['nico_campaign', 3, 1, 0], ['pad_campaign', 1, 0, 0], ['refuge_campaign', 2, 0, 0],
  ['ubiquitous_vig', 3, 0, 0], ['public_health_portal', 2, 0, 0], ['otto_campaign', 2, 0, 0], ['launch_campaign', 2, 0, 0], ['commercial_bankers_group', 3, 0, 0],
  ['bio_ethics_association', 0, 0, -1], ['bladderwort', 1, 0, -1],
  ['expo_grid', 1, 0, 0], ['illegal_arms_factory', 1, 1, 0], ['mental_health_clinic', 1, 0, 0],
  ['palana_agroplex', 0, 1, 1], ['public_access_plaza', 1, 0, 0], ['reality_threedee', 2, 0, 0],
  ['server_diagnostics', 2, 0, 0],
] as const) test(id + ' pays out before the mandatory draw', () => {
  const g = fixture(true), root = live(g, id)
  if (id === 'expo_grid') live(g, 'regolith_mining_license', root.server)
  if (id === 'reality_threedee') g.runner.tags = 1
  if (id === 'ubiquitous_vig') root.counters.advancement = 3
  const last = !!root.counters.credit
  if (last) root.counters.credit = gain
  g.corp.credits = 3
  begin(g)
  finish(g)
  assert.deepEqual([g.corp.credits, g.corp.hand.length, g.runner.hand.length], [3 + gain, 6 + draw, 5 + runner])
  assert.equal(root.zone, last ? 'discard' : 'installed')
  assert.equal(g.corp.clicks, id === 'otto_campaign' ? 5 : 3)
})

for (const [id, counter, count] of [
  ['anson_rose', 'advancement', 1], ['cold_site_server', 'power', 0],
  ['janaina_jk_dumont_kindelan', 'credit', 3], ['dr_vientiane_keeling', 'power', 2],
  ['superdeep_borehole', 'badPub', 5],
] as const) test(id + ' updates its hosted counters at the start of the Corp turn', () => {
  const g = fixture(true), root = live(g, id)
  if (id === 'cold_site_server') root.counters.power = 3
  begin(g)
  finish(g)
  assert.equal(root.counters[counter] || 0, count)
  if (id === 'superdeep_borehole') assert.equal(g.corp.badPub, 1)
})

for (const id of ['public_support', 'urban_renewal']) test(id + ' reaches its terminal effect on the last counter', () => {
  const g = fixture(true), root = live(g, id)
  root.counters.power = 1
  begin(g)
  finish(g)
  if (id === 'public_support') assert.ok(g.corp.scored.includes(root))
  else assert.deepEqual([root.zone, g.runner.hand.length], ['discard', 1])
})

for (const [id, clicks, credits, draw, spent, power] of [
  ['calvin_b4l3y', 1, 0, 2, false, 0], ['jackson_howard', 1, 0, 2, false, 0],
  ['nanoetching_matrix', 1, 2, 0, false, 0], ['regolith_mining_license', 1, 3, 0, false, 0],
  ['it_department', 1, 0, 0, false, 1], ['mark_yale', 0, 2, 0, true, 0], ['working_prototype', 1, 3, 0, false, 0],
  ['capital_investors', 1, 2, 0, false, 0], ['private_contracts', 1, 2, 0, true, 0],
  ['cold_site_server', 1, 0, 0, false, 1], ['docklands_crackdown', 2, 0, 0, false, 1],
  ['melange_mining_corp', 3, 7, 0, false, 0], ['bass_ch1r180g4', -1, 0, 0, true, 0],
  ['haas_arcology_ai', -1, 0, 0, false, 0], ['nasx', 1, 4, 0, true, 0],
  ['c_i_fund', 0, 6, 0, true, 0], ['echo_chamber', 3, 0, 0, false, 0],
] as const) test(id + ' resolves the paid action from the main menu', () => {
  const g = fixture(true), root = live(g, id)
  if (id === 'haas_arcology_ai') root.counters.advancement = 1
  if (id === 'private_contracts') root.counters.credit = 2
  if (id === 'nasx') root.counters.power = 2
  begin(g)
  if (id === 'c_i_fund') {
    answer(g, root, mode(0))
    finish(g)
    root.counters.credit = 8
  }
  const before = g.corp.credits
  use(g, root, id === 'jackson_howard' ? /Draw/i : /./)
  assert.deepEqual([g.corp.clicks, g.corp.credits, g.corp.hand.length], [3 - clicks, before + credits, 6 + draw])
  assert.equal(root.zone === 'discard', spent)
  if (id === 'echo_chamber') assert.ok(g.corp.scored.includes(root))
  if (power) assert.equal(root.counters.power, power)
})
