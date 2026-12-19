import test from 'node:test'
import assert from 'node:assert/strict'
import { fixture, install, add, start, step, exercise, live, pick, idx, pass } from '../rulings/corpRulingsHelpers.ts'

// Spend a click to put the final counter on the installed card, then
// check what that counter changes on access, on activation or on scoring.
function advance(id: string, count = 1) {
  const g = fixture(),
    p = install(g, id, 'new')
  g.corp.credits = 20
  p.counters.advancement = count - 1
  start(g)
  step(g, 'advance', p)
  assert.equal(p.counters.advancement, count)
  assert.equal(g.corp.credits, 19)
  return { g, p }
}

for (const [id, count, tags, damage, fee] of [
  ['false_flag', 3, 1, 0, 0],
  ['gene_splicer', 2, 0, 2, 0],
  ['ghost_branch', 2, 2, 0, 0],
  ['chekist_scion', 1, 2, 0, 0],
  ['project_junebug', 2, 0, 4, 1],
  ['urtica_cipher', 1, 0, 3, 0],
  ['cerebral_overwriter', 2, 0, 2, 3],
] as const) {
  test(id + ' uses its advancement counters when accessed unrezzed', () => {
    const { g, p } = advance(id, count)
    const before = g.runner.hand.length
    exercise(g.access(p), d => pick(d, 'Yes', 'Leave card'))
    assert.equal(g.runner.tags, tags)
    assert.equal(g.runner.hand.length, before - damage)
    assert.equal(g.runner.core, id === 'cerebral_overwriter' ? 2 : 0)
    assert.equal(g.corp.credits, 19 - fee)
  })
}

for (const [id, fee, program, hardware] of [
  ['neurostasis', 3, 'deck', 'deck'],
  ['shattered_remains', 1, 'installed', 'discard'],
  ['aggressive_secretary', 2, 'discard', 'installed'],
] as const) {
  test(id + ' removes the eligible installed cards after the Corp pays', () => {
    const { g, p } = advance(id, 2)
    const a = install(g, 'mimic'),
      b = install(g, 'e3_feedback_implants')
    exercise(g.access(p), d => pick(d, 'Yes', a, b, 'Leave card'))
    assert.equal(g.corp.credits, 19 - fee)
    assert.equal(a.zone, program)
    assert.equal(b.zone, hardware)
  })
}

test('Plan B scores an eligible agenda directly from HQ, including its score effect', () => {
  const { g, p } = advance('plan_b', 2)
  const a = add(g, 'hostile_takeover'),
    b = add(g, 'project_atlas')
  exercise(g.access(p), d => {
    assert.equal(idx(d, b), -1)
    return pick(d, a, 'Leave card')
  })
  assert.equal(a.zone, 'scored')
  assert.equal(g.corp.points, 1)
  assert.equal(g.corp.badPub, 1)
})

test('After an advanced Sakai swaps with an HQ trap, the Runner may refuse the new access', () => {
  const { g, p } = advance('toshiyuki_sakai', 2)
  const trap = add(g, 'urtica_cipher'),
    server = p.server
  exercise(g.access(p), d => pick(d, trap, 'No'))
  assert.equal(p.zone, 'hand')
  assert.equal(trap.server, server)
  assert.ok(!trap.rezzed && trap.zone === 'installed')
  assert.equal(trap.counters.advancement, 2)
  assert.equal(g.runner.hand.length, 5)
})

test('Allele Repression swaps HQ and Archives; Test Ground derezzes only the chosen card', () => {
  const { g, p } = advance('allele_repression')
  const out = g.corp.hand[0],
    back = add(g, 'hedge_fund', 'discard')
  step(g, 'rez', p)
  step(g, 'ability', p)
  step(g, 'select', out)
  if (g.project('corp').phase === 'choice') step(g, 'select', back)
  assert.equal(out.zone, 'discard')
  assert.equal(back.zone, 'hand')
  const t = advance('test_ground'),
    ice = live(t.g, 'ice_wall', 'hq'),
    other = live(t.g, 'ice_wall', 'rd')
  step(t.g, 'rez', t.p)
  step(t.g, 'ability', t.p)
  step(t.g, 'select', ice)
  assert.ok(!ice.rezzed && other.rezzed)
})

for (const [id, clicks, gain] of [
  ['thomas_haas', 0, 4],
  ['grndl_refinery', 1, 8],
  ['charlotte_cacador', 0, 3],
  ['reversed_accounts', 1, 0],
] as const) {
  test(id + ' cashes in at two counters', () => {
    const { g, p } = advance(id, 2)
    g.runner.credits = 10
    step(g, 'rez', p)
    const before = g.corp.credits
    step(g, 'ability', p)
    assert.equal(g.corp.clicks, 2 - clicks)
    assert.equal(g.corp.credits, before + gain)
    assert.equal(g.runner.credits, id === 'reversed_accounts' ? 2 : 10)
    assert.equal(p.zone, 'discard')
  })
}

for (const [id, needed, points] of [
  ['gene_splicer', 3, 1],
  ['false_flag', 7, 3],
] as const) {
  test(id + ' enters the score area only with enough counters', () => {
    const { g, p } = advance(id, needed - 1)
    step(g, 'rez', p)
    assert.ok(!g.project('corp').actions.some(a => a.kind === 'ability' && a.card === p.uid))
    step(g, 'advance', p)
    step(g, 'ability', p)
    assert.equal(p.zone, 'scored')
    assert.equal(g.corp.points, points)
    assert.equal(g.corp.clicks, 0)
  })
}

test('Drago can turn two advancements into a tag without spending a click, only during Corp turns', () => {
  const { g, p } = advance('drago_ivanov', 4)
  step(g, 'rez', p)
  step(g, 'ability', p)
  assert.equal(g.runner.tags, 1)
  assert.equal(p.counters.advancement, 2)
  assert.equal(g.corp.clicks, 2)
  g.active = 'runner'
  exercise(g.makeRun('rd'), d => {
    assert.ok(!d.options.some(o => o.kind === 'ability' && o.card === p.uid))
    return pass(d)
  })
})

test('Contract Killer can spend its action on meat damage instead of a connection', () => {
  const { g, p } = advance('contract_killer', 2)
  const kati = install(g, 'kati_jones')
  step(g, 'rez', p)
  step(g, 'ability', p)
  const mode = g.project('corp').actions.find(a => a.label.includes('damage'))!
  assert.ok(mode)
  g.apply('corp', mode.key)
  assert.equal(kati.zone, 'installed')
  assert.equal(g.runner.hand.length, 3)
  assert.equal(g.corp.clicks, 1)
  assert.equal(p.zone, 'discard')
})
