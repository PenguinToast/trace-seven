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
// Give damage, trash and search effects actual targets. Keep the sparse
// fixture too, since it covers empty targets and lethal damage.
function stocked(puzzle,id) {
  const {type,side} = cards[id]
  puzzle.id += '-stocked'
  if (type === 'ice') {
    puzzle.corp.hand = ['hedge_fund','palisade','nico_campaign']
    puzzle.runner.hand = ['sure_gamble','jailbreak','sure_gamble','sure_gamble']
    puzzle.rig = ['daily_casts','magnum_opus','docklands_pass']
  } else {
    Object.assign(puzzle.corp,{credits:16,deck:Array(9).fill('hedge_fund')})
    Object.assign(puzzle.runner,{credits:13,tags:3,deck:Array(9).fill('sure_gamble')})
    puzzle.rig = ['akamatsu_mem_chip','telework_contract']
    puzzle[side].hand = [id,...Array(4).fill(side === 'runner' ? 'sure_gamble' : 'hedge_fund')]
  }
}

// Different prints, locations and costs make ordering, reveals, remote
// targeting and private hand/deck selections observable in both seats.
function varied(puzzle, id) {
  const {side} = cards[id]
  puzzle.id += '-varied'
  Object.assign(puzzle.corp, {
    credits: 16, discard: ['hedge_fund','ice_wall'],
    deck: ['tithe','offworld_office','palisade',...Array(6).fill('hedge_fund')],
  })
  Object.assign(puzzle.runner, {
    credits: 13, tags: 3, discard: ['leech','botulus','sure_gamble'],
    deck: ['carmen','jailbreak','unity','cleaver',...Array(5).fill('sure_gamble')],
  })
  puzzle.rig = ['akamatsu_mem_chip','telework_contract','cleaver']
  puzzle.servers = [{
    id: 'remote1',
    ice: [{id:'palisade', rezzed:true, counters:{advancement:2}}],
    root: [{id:'regolith_mining_license', rezzed:true, counters:{advancement:2}}],
  }]
  puzzle[side].hand = [id,...(side === 'runner'
    ? ['cleaver','jailbreak','the_class_act','sure_gamble']
    : ['tithe','hedge_fund','palisade','offworld_office'])]
}

function observe(id, rich, mode = 0) {
  const puzzle = fixture(id)
  if (rich === 'stocked') stocked(puzzle,id)
  if (rich === 'varied') varied(puzzle,id)
  if (rich === 'access' || rich === 'charged') installed(puzzle, id, rich)
  const {corp,runner} = puzzleDecks(puzzle)
  const seed = puzzleSeed(puzzle)
  const g = new Match(seed,corp,runner,undefined,puzzle)
  const choices = []
  const steps = []
  function capture() {
    const pair = sides.map(side => g.project(side,false))
    steps.push({id, rich, step:steps.length, views:pair.map(projection)})
    return pair[sides.indexOf(g.actingSeat)].actions
  }
  const actions = capture()
  const access = rich === 'access'
  const candidates = actions.flatMap((a,i) => {
    if (cards[id].type === 'ice' || access) return a.kind === 'run' && a.server === 'remote1' ? [i] : []
    return a.id === id && ['play','score','ability','dynamic-ability'].includes(a.kind) ? [i] : []
  })
  const index = candidates[mode] ?? -1
  if (index !== -1) {
    g.apply(g.actingSeat,actions[index].key)
    choices.push(index)
    let more = capture()
    const ice = cards[id].type === 'ice'
    const limit = ice ? 10 : access ? 6 : rich ? 4 : 0
    for (let depth = 0; depth < limit && more.length; depth++) {
      let i = more.findIndex(a => a.kind === 'continue')
      if (ice) {
        if (i === -1 && more.some(a => !['choice','select'].includes(a.kind))) break
        i = Math.max(0, i)
      } else {
        i = more.findIndex(a => ['choice','select','continue','subroutine','encounter','access'].includes(a.kind))
        if (i === -1) break
      }
      g.apply(g.actingSeat,more[i].key)
      choices.push(i)
      more = capture()
    }
  }
  requests.push({format:'puzzle',seed,puzzle,choices})
  expected.push(...steps)
  return candidates.length
}

// Exercise installed modes separately, including options only available
// after a card has accumulated counters. The access case tests the same
// asset facedown and never gives the Runner its identity before access.
function installed(puzzle, id, scenario) {
  puzzle.id += '-' + scenario
  const {type, text} = cards[id]
  const counters = {}
  if (/advance/i.test(text)) counters.advancement = 4
  if (/power/i.test(text)) counters.power = 5
  if (/take (?:up to )?(?:\d+|all)\s*\[credit\]|hosted .*credit/i.test(text)) counters.credit = 5
  puzzle.corp.discard = ['tithe','hedge_fund']
  puzzle.runner.hand = ['sure_gamble','jailbreak','carmen','sure_gamble','cleaver']
  puzzle.runner.deck = Array(6).fill('sure_gamble')
  if (scenario === 'charged' && /tag/i.test(text)) puzzle.runner.tags = 2
  if (scenario === 'charged' && /forfeit/i.test(text)) puzzle[cards[id].side].scored = ['offworld_office','superconducting_hub']
  if (scenario === 'charged' && type === 'asset' && /rez.*ignoring/i.test(text)) {
    puzzle.servers[0].ice = [{id:'palisade',rezzed:false}]
    puzzle.servers.push({id:'remote2',ice:[{id:'tithe',rezzed:false}],root:[{id:'nico_campaign',rezzed:false}]})
  }
  puzzle.rig = ['akamatsu_mem_chip','cleaver']
  if (type === 'resource') puzzle.rig.push({id,counters})
  else puzzle.servers[0].root[0] = {id,counters,rezzed:scenario !== 'access'}
  if (scenario === 'access') {
    puzzle.side = 'runner'
    puzzle.target = {kind:'steal',card:'offworld_office',server:'remote1'}
  }
}

function assetScenarios(id) {
  if (cards[id].type === 'asset') observe(id, 'access')
  const modes = observe(id, 'charged')
  for (let i = 1; i < modes; i++) observe(id, 'charged', i)
}

// A mismatched menu can make a later ordinal invalid. Split only failed
// batches so one stale choice does not mask differences on unrelated cards.
function compareBatch(batch, offset = 0) {
  try {
    return native([], batch.map(r => JSON.stringify(r))).split('\n')
  } catch (error) {
    if (batch.length > 1) {
      const first = batch.slice(0, batch.length >> 1)
      const count = first.reduce((n, r) => n + 1 + r.choices.length, 0)
      return compareBatch(first, offset).concat(compareBatch(batch.slice(first.length), offset + count))
    }
    const {id, rich} = expected[offset]
    console.error(cards[id].type, id, rich || 'sparse', 'native scenario:', error.message)
    failed.add(id)
    return Array(batch[0].choices.length + 1).fill(null)
  }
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
  try {
    observe(id)
    if (['asset','resource'].includes(cards[id].type)) assetScenarios(id)
    if (['ice','operation','event'].includes(cards[id].type)) observe(id,'stocked')
    if (['operation','event'].includes(cards[id].type)) observe(id,'varied')
  } catch (e) {
    failed.add(id)
    console.error(cards[id].type, id, 'TS scenario:', e.message)
  }
}

const rows = compareBatch(requests)
if (rows.length !== expected.length) throw Error('Unexpected position count ' + rows.length + ' vs ' + expected.length)
for (const [index,row] of rows.entries()) {
  if (row === null) continue
  const {id,rich,step,views} = expected[index]
  const pair = JSON.parse(row)
  for (const [seat,side] of sides.entries()) {
    const actual = projection(pair[seat])
    const target = views[seat]
    if (!isDeepStrictEqual(actual,target)) {
      if (!failed.has(id)) console.error(cards[id].type, id, rich || 'sparse', step, side, diff(actual,target))
      failed.add(id)
    }
  }
}
console.log(prints.length + ' prints, ' + rows.filter(Boolean).length * 2 + ' seat views, ' + failed.size + ' prints with differences')
if (failed.size) process.exitCode = 1
