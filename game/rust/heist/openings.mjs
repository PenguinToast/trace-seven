// Exercise the real opening priority window and authenticated re-entry.
// Verify each seat against the authored job and deck inventory.
import assert from 'node:assert/strict'
import { drawOpponent } from '../../heist/corp.ts'
import { planHeist, nextHeist, emptyCollection, raid, signatures } from '../../heist/model.ts'
import { runnerIds } from '../../heist/roster.ts'
import { nextChoices } from '../../heist/routes.ts'
import { heistDeal } from '../../heist/setup.ts'
import { native, walk } from '../rules/driver.mjs'
import { difference } from '../rules/structured.mjs'
import { coverage, projection, sides } from '../rules/projection.mjs'
const reach = coverage()

const supported = new Set(JSON.parse(native(['--prints'])))
const missing = new Set()
let count = 0, admitted = 0, views = 0, differences = 0
const scenarios = []
function observe(heist, opponent, key, seed) {
  count++
  const {corp, runner, setup} = heistDeal(heist, key)
  const prints = [corp.identity, runner.identity, ...Object.keys(corp.cards), ...Object.keys(runner.cards),
    ...setup.systemCards.map(p => p.id)]
  const absent = prints.filter(id => !supported.has(id))
  if (absent.length) {
    for (const id of absent) missing.add(id)
    return
  }
  admitted++
  const {attempt, sites, stage, job, first, security, caches, kitCount, runner: pilot, signature, loot} = heist
  const facts = {
    route:{attempt, sites, stage, job, first}, opponent, security, caches,
    loadout:{runner:pilot, signature, kitCount, loot},
  }
  scenarios.push({ input: { format: 'open', seed, raid: [facts, key], choices: [] },
    corp, runner, setup, attempt, frames: [] })
}

function choose({ input, corp, runner, attempt, setup, frames }, pair, step) {
  const label = input.seed + '/' + step
  const by = pair[0].decision
  const active = pair[sides.indexOf(by)]
  for (const [i, view] of pair.entries()) {
    reach.observe(view)
    assert.equal(view.side, sides[i], label)
    assert.equal(view.decision, by, label)
    assert.equal(view.corp.identity.id, corp.identity, label)
    assert.equal(view.runner.identity.id, runner.identity, label)
    assert.ok(view[sides[1 - i]].hand.every(f => !f.id), 'Opponent saw a private opening hand ' + label)
    if (view !== active) assert.deepEqual(view.actions, [], label)
  }
  if (!step) {
    const systems = lane => setup.systemCards.filter(s => s.lane === lane).map(s => s.id)
    const ids = pieces => pieces.map(p => p.id).sort()
    const [owner, pilot] = pair
    assert.deepEqual(ids(pilot.rig), [...setup.rig ?? [], ...systems('rig')].sort(), label)
    for (const server of owner.servers) {
      const site = setup.servers.find(s => s.id === server.id)
      assert.deepEqual(server.ice.map(p => p.id), site?.ice ?? [], label)
      assert.deepEqual(ids(server.root), [...site?.root ?? [], ...systems(server.id)].sort(), label)
    }
    for (const side of sides) {
      const hand = pair[sides.indexOf(side)][side].hand
      const held = setup[side]?.hand ?? []
      assert.deepEqual(hand.slice(0, held.length).map(p => p.id), held, label)
    }
  }
  frames.push(pair.map(v => projection(v, { native: true })))
  if (active.phase !== 'mulligan') return null
  const kind = step || attempt % 2 ? 'mulligan' : 'keep'
  const index = active.actions.findIndex(a => a.kind === kind)
  assert(index >= 0 && step < 2, label)
  input.choices.push(index)
  return index
}

for (let i = 0; i < 96; i++) {
  const key = 'raid-' + i
  const campaign = {...emptyCollection, attempts: i < 24 ? 0 : i - 23}
  const opponent = drawOpponent(key, campaign)
  const kit = campaign.attempts ? {runner:runnerIds[i % runnerIds.length],kitCount:10} :
    {runner:'criminal',kitCount:1}
  const signature = signatures[campaign.attempts % signatures.length]
  let h = {...planHeist(signature, 1 + i%4, campaign), ...opponent, ...kit}
  for (;;) {
    observe(h, opponent, key, key + '-' + h.stage)
    if (h.job === 'hq') break
    const at = (i + h.stage) % 4
    const next = nextChoices(h)
    h = nextHeist({...h,bonus:at === 1,systemScored:at === 2},
      at === 3 ? undefined : raid(h).loot, undefined, next.length ? next[i%next.length].job : undefined)
  }
}
await walk(scenarios, choose)
for (let i = 0; i < scenarios.length; i += 20) {
  const group = scenarios.slice(i, i + 20)
  const expected = group.flatMap(({ input, frames }) => frames.map(pair => [input.seed, pair]))
  const lines = native([], group.map(s => JSON.stringify(s.input))).split('\n')
  assert.equal(lines.length, expected.length)
  for (const [j, line] of lines.entries()) {
    const [seed, pair] = expected[j]
    const actual = JSON.parse(line)
    for (const [seat, name] of sides.entries()) {
      views++
      const detail = difference(projection(actual[seat], { native: true }), pair[seat])
      if (detail && ++differences <= 8) console.error(seed, name, detail)
    }
  }
}
console.log(admitted, 'of', count, 'openings admitted,', views, 'seat views,', differences, 'differences')
if (missing.size) console.log('Missing prints', [...missing].sort().join(' '))
if (differences || (process.argv.includes('--require-all') && admitted !== count)) process.exitCode=1
reach.report('heist')
