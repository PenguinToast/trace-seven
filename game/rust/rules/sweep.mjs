// Compare each registered print in an authored board position and, where
// possible, after one action using that print. This is a migration diagnostic,
// not a claim of rules coverage for every branch of a card.
import { native } from './driver.mjs'
import { isDeepStrictEqual } from 'node:util'
import { cards } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { puzzleDecks, puzzleSeed } from '../../puzzles/setup.ts'
import { projection, sides } from './projection.mjs'

function fixture(id) {
  const {type, side} = cards[id]
  const actor = type === 'ice' ? 'runner' : side
  const site = {id:'remote1', root:[], ice:[]}
  const puzzle = {
    id: 'card-' + id, title: id, side: actor, clicks: 4,
    target: actor === 'runner' ? {kind:'steal', card:'offworld_office', server:'remote1'} : {kind:'score', count: 2},
    corp: {identity:'haas_bioroid_precision_design', credits:10, hand:['hedge_fund'], deck:['palisade','tithe','hedge_fund']},
    runner: {identity:'barry_baz_wong_tri_maf_veteran', credits:10, hand:['sure_gamble'], deck:['carmen','jailbreak','sure_gamble']},
    rig: [], servers: [],
  }
  switch (type) {
    case 'identity': puzzle[side].identity = id; break
    case 'agenda': site.root.push({id, counters: {advancement: 5}}); break
    case 'upgrade': case 'asset': site.root.push({id, rezzed:true}); break
    case 'ice': site.ice.push({id, rezzed:true}); break
    case 'operation': case 'event': puzzle[side].hand = [id]; break
    default: puzzle.rig.push(id)
  }
  if (site.root.length || site.ice.length) puzzle.servers.push(site)
  return puzzle
}

const requests = [], expected = []
function observe(id) {
  const puzzle = fixture(id)
  const {corp,runner} = puzzleDecks(puzzle)
  const seed = puzzleSeed(puzzle)
  const g = new Match(seed,corp,runner,undefined,puzzle)
  const choices = []
  const steps = []
  function capture() {
    const pair = sides.map(side => g.project(side,false))
    steps.push({id, step:steps.length, views:pair.map(projection)})
    return pair[sides.indexOf(g.actingSeat)].actions
  }
  const actions = capture()
  const index = actions.findIndex(a => cards[id].type === 'ice'
    ? a.kind === 'run' && a.server === 'remote1'
    : a.id === id && ['play','score','ability','dynamic-ability'].includes(a.kind))
  if (index !== -1) {
    g.apply(g.actingSeat,actions[index].key)
    choices.push(index)
    capture()
  }
  requests.push({format:'puzzle',seed,puzzle,choices})
  expected.push(...steps)
}

function diff(a, b, path = '') {
  if (a && b && typeof a === 'object' && typeof b === 'object') {
    for (const key of new Set([...Object.keys(a),...Object.keys(b)])) {
      if (!isDeepStrictEqual(a[key], b[key])) return diff(a[key], b[key], path ? path + '.' + key : key)
    }
  }
  const show = x => String(JSON.stringify(x)).slice(0,100)
  return path + '  Rust ' + show(a) + '  TS ' + show(b)
}

const filter = process.argv.slice(2)
const prints = JSON.parse(native(['--prints'])).filter(id =>
  !filter.length || filter.includes(cards[id].type) || filter.includes(id))
if (!prints.length) throw Error('No matching native prints')
const failed = new Set()
for (const id of prints) {
  try { observe(id) } catch (e) {
    failed.add(id)
    console.error(cards[id].type, id, 'TS scenario:', e.message)
  }
}

const rows = native([], requests.map(r => JSON.stringify(r))).split('\n')
if (rows.length !== expected.length) throw Error('Unexpected position count ' + rows.length + ' vs ' + expected.length)
for (const [index,row] of rows.entries()) {
  const {id,step,views} = expected[index]
  const pair = JSON.parse(row)
  for (const [seat,side] of sides.entries()) {
    const actual = projection(pair[seat])
    const target = views[seat]
    if (!isDeepStrictEqual(actual,target)) {
      if (!failed.has(id)) console.error(cards[id].type, id, step, side, diff(actual,target))
      failed.add(id)
    }
  }
}
console.log(prints.length + ' prints, ' + rows.length * 2 + ' seat views, ' + failed.size + ' prints with differences')
if (failed.size) process.exitCode = 1
