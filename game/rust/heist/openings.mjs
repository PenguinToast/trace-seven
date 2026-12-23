// Compare engine-owned deals through the first live priority window.
// Supply both engines the public route, kit and private key. Neither
// engine receives the other one's decks, placement, shuffles or decisions.
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { drawOpponent } from '../../heist/corp.ts'
import { planHeist, nextHeist, emptyCollection, raid, signatures } from '../../heist/model.ts'
import { runnerIds } from '../../heist/roster.ts'
import { nextChoices } from '../../heist/routes.ts'
import { heistDeal } from '../../heist/setup.ts'
import { native } from '../rules/driver.mjs'
import { difference } from '../rules/structured.mjs'
import { coverage, projection, sides } from '../rules/projection.mjs'
const reach = coverage()
function expectedView(view) { reach.observe(view); return projection(view) }

const supported = new Set(JSON.parse(native(['--prints'])))
const missing = new Set()
let count = 0, admitted = 0, views = 0, differences = 0
const requests = [], expected = []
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
  const game = new Match(seed, corp, runner, {setup, heist})
  const choices = []
  for (;;) {
    const pair = sides.map(side => game.project(side, false))
    const active = pair[sides.indexOf(game.actingSeat)]
    expected.push({label:[seed, job, ...choices].join('/'), pair:pair.map(expectedView)})
    if (active.phase !== 'mulligan') break
    const kind = choices.length || attempt % 2 ? 'mulligan' : 'keep'
    const i = active.actions.findIndex(a => a.kind === kind)
    assert(i >= 0 && choices.length < 2)
    choices.push(i)
    game.apply(game.actingSeat, active.actions[i].key)
  }
  requests.push(JSON.stringify({format:'open', seed, raid:[facts,key], choices}))
}
function flush() {
  if (!requests.length) return
  const lines = native([],requests).split('\n')
  assert.equal(lines.length,expected.length)
  for (const [i,line] of lines.entries()) {
    const actual = JSON.parse(line).map(projection)
    for (const [seat,name] of sides.entries()) {
      views++
      const detail = difference(actual[seat], expected[i].pair[seat])
      if (detail && ++differences <= 8) console.error(expected[i].label, name, detail)
    }
  }
  requests.length = 0
  expected.length = 0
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
    if (requests.length >= 20) flush()
    if (h.job === 'hq') break
    const at = (i + h.stage) % 4
    const next = nextChoices(h)
    h = nextHeist({...h,bonus:at === 1,systemScored:at === 2},
      at === 3 ? undefined : raid(h).loot, undefined, next.length ? next[i%next.length].job : undefined)
  }
}
flush()
console.log(admitted, 'of', count, 'openings admitted,', views, 'seat views,', differences, 'differences')
if (missing.size) console.log('Missing prints', [...missing].sort().join(' '))
if (differences || (process.argv.includes('--require-all') && admitted !== count)) process.exitCode=1
reach.report('heist')
