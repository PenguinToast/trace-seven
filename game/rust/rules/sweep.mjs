// Synthetic catalog scenarios. The test driver opens real puzzle positions,
// signs the exposed controls and restores an authenticated frame before
// each choice. Assert player-visible facts here, independently of Rust.
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { validMessageData } from '../../engine/messages.ts'
import { native, walk } from './driver.mjs'
import { coverage, projection, sides } from './projection.mjs'
import { eventStream } from './causes.mjs'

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

const privacy = new Set(['invasion_of_privacy', 'reboot_invasion_of_privacy'])
function scenario(print, variant, mode = 0) {
  const puzzle = fixture(print)
  if (variant === 'stocked') stocked(puzzle, print)
  if (variant === 'varied') varied(puzzle, print)
  if (variant === 'access' || variant === 'charged') installed(puzzle, print, variant)
  // Exercise one legal choice among duplicate events, a resource and an
  // ineligible program. Leave exactly the operation fee for a waived install.
  if (variant === 'stocked' && privacy.has(print)) puzzle.runner.hand = ['sure_gamble', 'mimic', 'daily_casts', 'sure_gamble']
  if (variant === 'varied' && print === 'priority_construction') puzzle.corp.credits = 1
  return { print, variant, mode, input: { puzzle, interactive: true, seed: 'puzzle/' + puzzle.id, format: 'puzzle', choices: [] } }
}

// Neither hidden hand transmits an addressable copy. An HQ access grants a
// print, not the order of Corp's hand or a permanent handle. These checks
// cover the entire catalog, including repeated prints and multiple accesses.
function hands(corp, runner, print, where) {
  for (const [owner, observer, side] of [[corp, runner, 'corp'], [runner, corp, 'runner']]) {
    const privateHand = owner[side].hand
    const rows = observer[side].hand
    assert.equal(rows.length, privateHand.length, where)
    for (const [index, row] of rows.entries()) {
      if (!row.id) assert.deepEqual(row, { uid: 'hidden-' + index }, where)
    }
    const known = rows.filter(f => f.id).map(f => f.id)
    if (known.length) {
      assert.deepEqual(rows.slice(0, known.length).map(f => f.id), known.slice().sort(), where)
      const unseen = privateHand.map(f => f.id)
      for (const id of known) {
        const at = unseen.indexOf(id)
        assert.notEqual(at, -1, where + ' unknown hand print ' + id)
        unseen.splice(at, 1)
      }
    }
  }
  const known = runner.corp.hand.filter(f => f.id)
  for (const [i, row] of known.entries()) assert.equal(row.uid, 'seen-' + i, where)
  if (known.length) {
    shown.add(print)
    const controls = JSON.stringify([runner.focus, runner.actions, runner.responses, runner.nextActions, runner.prepare])
    for (const { uid } of corp.corp.hand) assert.ok(!controls.includes('"' + uid + '"'), where + ' exposed HQ handle')
  }
  if (runner.focus && runner.accessing?.id === runner.focus.id) {
    // A card set aside before an access is already addressable in its
    // public zone. An access directly from R&D grants no such handle.
    if (runner.accessing.from === 'rd' && !runner.corp.other.some(f => f.uid === runner.focus.uid)) {
      assert.equal(runner.focus.uid, 'access', where)
      accesses.add(print)
    } else if (runner.accessing.from === 'hq') {
      assert.ok(known.some(f => f.uid === runner.focus.uid && f.id === runner.focus.id), where)
    }
  }
}

function checkSeat(view, side, where) {
  assert.equal(view.side, side, where)
  assert.ok(view.decklist && Object.keys(view.decklist).every(id => cards[id]?.side === side), where)
  if (view.decision !== side) {
    assert.deepEqual(view.actions, [], where)
    assert.equal(view.pause, undefined, where)
  } else {
    assert.equal(view.responses, undefined, where)
    assert.equal(view.prepare, undefined, where)
  }
  for (const a of [view.actions, view.responses, view.nextActions, view.prepare?.actions].flat().filter(Boolean)) {
    assert.ok(a.key && validMessageData(a.labelMessage), where + ' invalid ' + a.kind + ' offer')
    if (a.installCost !== undefined) {
      assert.ok(Number.isInteger(a.installCost) && a.installCost >= 0, where)
      if (a.serverInstall?.cost !== undefined) assert.equal(a.installCost, a.serverInstall.cost, where)
    }
  }
}

// Public source and concealed installation have independent audiences.
// Check the actual invocation on each seat's stream, even after removal.
const hiddenInstalls = new Map([
  ['janaina_jk_dumont_kindelan', 'hand'],
  ['architect', 'deck'], ['psychokinesis', 'deck'], ['reboot_psychokinesis', 'deck'],
])
const removed = new Map([['preemptive_action', 'shuffle'], ['rebirth', 'effect']])
function journal(test, pair, where) {
  const { print } = test
  if (hiddenInstalls.has(print)) {
    const zone = hiddenInstalls.get(print)
    const [full, peer] = pair.map(v => v.events?.find(e => e.kind === 'install' && e.zone === zone))
    if (!full && !peer) return
    assert.ok(full.id, where)
    assert.equal(peer.id, undefined, where)
    assert.equal(peer.handUid, undefined, where)
    assert.equal(peer.uid, full.uid, where)
    for (const move of [full, peer]) {
      assert.equal(move.source, print, where)
      assert.equal(move.action.id, print, where)
      assert.ok(move.action.key, where)
    }
    checked.add(print)
  }
  if (removed.has(print)) {
    for (const view of pair) {
      const link = test[view.side] ??= {}
      for (const event of view.events ?? []) {
        if (event.kind === 'play' && event.id === print) link.play = event
        if (event.kind === 'resolve' && event.id === print) {
          assert.equal(event.destination, 'removed', where)
          assert.equal(event.ownerEvent, link.play.eventId, where)
          link.resolved = true
        }
        if (event.kind === removed.get(print) && event.action?.id === print) {
          assert.equal(event.cause.playEvent, link.play.eventId, where)
          assert.deepEqual(event.action, link.play.action, where)
          if (print === 'rebirth') assert.equal(event.type, 'board', where)
          link.applied = true
        }
      }
    }
    if (pair.every(v => test[v.side].resolved && test[v.side].applied)) checked.add(print)
  }
}

// Critical choices have independent expected outcomes. Reaching an earlier
// prompt or ending a scenario before the result must not count as coverage.
const checked = new Set()
function review(test, step, corp, runner, where) {
  const { print, variant } = test
  if (variant === 'access' && step === 0) {
    const root = view => view.servers.find(s => s.id === 'remote1').root[0]
    assert.equal(root(corp).id, print, where)
    assert.equal(root(runner).id, undefined, where)
  }
  if (print === 'reboot_an_offer_you_cant_refuse' && variant === 'varied' && step === 4) {
    assert.equal(runner.accessing.from, 'hq', where)
    assert.equal(runner.focus.uid, 'seen-0', where)
    assert.equal(runner.focus.id, runner.accessing.id, where)
    assert.deepEqual(corp.corp.hand.map(f => f.id), ['tithe', 'hedge_fund', 'palisade', 'offworld_office'], where)
    checked.add(print)
  }
  if (privacy.has(print) && variant === 'stocked') {
    // Both players bid zero. A trace margin of two allows stopping after
    // one of two identical events. The program must never be offered.
    if (step === 1 || step === 2) {
      const zero = (step === 1 ? corp : runner).actions.findIndex(a => a.mode === 0)
      assert.notEqual(zero, -1, where)
      return zero
    }
    if (step === 3 || step === 4) {
      assert.equal(corp.decision, 'corp', where)
      const picks = corp.actions.filter(a => a.cardPick)
      const ids = step === 3 ? ['daily_casts', 'sure_gamble', 'sure_gamble'] : ['daily_casts', 'sure_gamble']
      assert.deepEqual(picks.map(a => a.id), ids, where)
      assert.ok(picks.every(a => a.kind === 'select' && a.pickPurpose === 'trash' && !a.card), where)
      assert.equal(corp.actions.length, picks.length + 1, where)
      const done = corp.actions.findIndex(a => a.mode === 'decline')
      assert.notEqual(done, -1, where)
      assert.equal(corp.pickProgress.limit, 2, where)
      assert.equal(corp.pickProgress.picked.length, step - 3, where)
      const peer = JSON.stringify(corp)
      for (const card of runner.runner.hand) assert.ok(!peer.includes('"' + card.uid + '"'), where)
      return step === 3 ? corp.actions.findIndex(a => a.id === 'sure_gamble') : done
    }
    if (step === 5) {
      assert.deepEqual(runner.runner.hand.map(f => f.id).sort(), ['daily_casts', 'mimic', 'sure_gamble'], where)
      assert.deepEqual(runner.runner.discard.map(f => f.id), ['sure_gamble'], where)
      checked.add(print)
      return null
    }
  }
  if (print === 'priority_construction' && variant === 'varied') {
    if (step === 1) {
      const ice = corp.actions.findIndex(a => a.id === 'tithe')
      assert.notEqual(ice, -1, where)
      return ice
    }
    if (step === 2) {
      const site = corp.actions.findIndex(a => a.server === 'remote1')
      assert.notEqual(site, -1, where)
      assert.equal(corp.corp.credits, 0, where)
      assert.equal(corp.actions[site].installCost, 0, where)
      assert.equal(corp.actions[site].serverInstall.cost, 0, where)
      return site
    }
    if (step === 3) {
      const keep = corp.actions.findIndex(a => a.mode === 'decline' || a.answer === false)
      assert.notEqual(keep, -1, where)
      return keep
    }
    if (step === 4) {
      const ice = corp.servers.find(s => s.id === 'remote1').ice
      assert.deepEqual(ice.map(f => f.id), ['palisade', 'tithe'], where)
      assert.equal(ice[1].counters.advancement, 3, where)
      assert.equal(corp.corp.credits, 0, where)
      assert.equal(runner.servers.find(s => s.id === 'remote1').ice[1].id, undefined, where)
      checked.add(print)
      return null
    }
  }
}

const filter = process.argv.slice(2).filter(x => x !== '--history')
const registry = JSON.parse(native(['--prints']))
assert.deepEqual(registry.toSorted(), Object.getOwnPropertyNames(cards).sort(), 'Missing or duplicate native print')
const prints = registry.filter(id =>
  !filter.length || filter.includes(cards[id].type) || filter.includes(id))
assert.ok(prints.length, 'No matching native prints')
const scenarios = []
for (const print of prints) {
  const { type } = cards[print]
  scenarios.push(scenario(print, 'sparse'))
  if (type === 'asset') scenarios.push(scenario(print, 'access'))
  if (['asset', 'resource'].includes(type)) scenarios.push(scenario(print, 'charged'))
  if (['ice', 'operation', 'event'].includes(type)) scenarios.push(scenario(print, 'stocked'))
  if (['operation', 'event'].includes(type)) scenarios.push(scenario(print, 'varied'))
}

const reach = coverage()
const shown = new Set(), accesses = new Set()
let positions = 0, events = 0
const exercised = new Set()
const reached = {}
let streams
function choose({ print, variant, mode }, actions, step) {
  const ice = cards[print].type === 'ice'
  const access = variant === 'access'
  if (step === 0) {
    const matches = actions.flatMap((a, i) => {
      if (ice || access) return a.kind === 'run' && a.server === 'remote1' ? [i] : []
      return a.id === print && ['play', 'score', 'ability', 'dynamic-ability'].includes(a.kind) ? [i] : []
    })
    if (variant === 'charged' && mode === 0) {
      for (let i = 1; i < matches.length; i++) scenarios.push(scenario(print, variant, i))
    }
    return matches[mode] ?? null
  }
  if (!actions.length || step > (ice ? 10 : access ? 6 : variant === 'sparse' ? 0 : 4)) return null
  if (ice) {
    const pass = actions.findIndex(a => a.kind === 'continue')
    if (pass !== -1) return pass
    return actions.every(a => ['choice', 'select'].includes(a.kind)) ? 0 : null
  }
  const next = actions.findIndex(a =>
    ['choice', 'select', 'continue', 'subroutine', 'encounter', 'access'].includes(a.kind))
  return next === -1 ? null : next
}

await walk(scenarios, (test, pair, step) => {
  const { print, variant, mode } = test
  const where = [print, variant, mode, step].join('/')
  if (step === 0) streams = sides.map(() => eventStream())
  positions++
  const [corp, runner] = pair
  hands(corp, runner, print, where)
  journal(test, pair, where)
  assert.equal(corp.decision, runner.decision, where)
  for (const [seat, side] of sides.entries()) {
    const view = pair[seat]
    checkSeat(view, side, where)
    reach.observe(view)
    events += view.events?.length ?? 0
    projection(streams[seat](view, where + '/' + side), { journal: true, native: true })
  }
  const actor = pair[sides.indexOf(corp.decision)]
  if (step === 1) {
    exercised.add(print)
    reached[variant] = (reached[variant] ?? 0) + 1
  }
  const reviewed = review(test, step, corp, runner, where)
  if (reviewed !== undefined) return reviewed
  return choose(test, actor.actions, step)
}, '--sweep')

const critical = [
  ...privacy, 'priority_construction', 'reboot_an_offer_you_cant_refuse',
  ...removed.keys(), ...hiddenInstalls.keys(),
]
for (const print of critical) {
  if (prints.includes(print)) assert.ok(checked.has(print), 'Missed outcome for ' + print)
}
if (!filter.length) {
  // A disappearing offer can end a scenario early with no illegal moves.
  // Guard coverage separately from the outcome assertions above.
  assert.ok(positions >= 12482 && exercised.size >= 1690, 'Catalog exercise lost moves')
  assert.equal(reached.access, registry.filter(id => cards[id].type === 'asset').length)
  assert.ok(shown.size >= 75 && accesses.size >= 15, 'Missing private central accesses')
  const distinct = new Set([...shown, ...accesses, ...privacy, 'priority_construction'])
  assert.ok(distinct.size >= 92, 'Lost private access, hand selection or waived install coverage')
}
console.log(prints.length, 'prints,', exercised.size, 'with a move,', positions * 2, 'seat views,',
  'HQ accesses across', shown.size, 'prints, R&D across', accesses.size, reached)
if (process.argv.includes('--history')) console.log('Checked', events, 'seat events and their references')
reach.report('catalog')
