// One synthetic midgame per Unlimited design, using real Skirmish seat menus.
// The opening play, a visit to its server and its rez are directed probes.
// All other decisions use Architect, including paid windows and nested picks.
import { cards, type Card } from '../catalog.ts'
import { Match } from '../engine.ts'
import { observeDecision, rememberAction, type Memory } from '../ai/memory.ts'
import { rank } from '../ai/policy.ts'
import { avoidOptionalLoop } from '../ai/optionalVisits.ts'
import { policyRoll } from '../policyRoll.ts'
import { puzzleDecks } from '../puzzles/setup.ts'
import { openingSerial, type Puzzle } from '../puzzles/types.ts'
import type { Side } from '../types.ts'

function positionFor(c: Card): Puzzle {
  const position: Puzzle = {
    id: c.id, title: 'Card audit', side: c.side, difficulty: 2, art: '', hints: ['', ''], insight: '',
    target: { kind: 'points' }, clicks: c.side === 'corp' ? 3 : 4,
    corp: {
      identity: 'haas_bioroid_engineering_the_future', credits: c.id === 'too_big_to_fail' ? 7 : 17,
      hand: ['hedge_fund', 'enigma', 'project_vitruvius', 'pad_campaign'],
      deck: ['enigma', 'hedge_fund', 'project_vitruvius', 'ice_wall', 'pad_campaign', 'priority_requisition',
        'enigma', 'priority_requisition', 'ice_wall', 'pad_campaign'],
      scored: ['project_vitruvius'], discard: ['hedge_fund'],
    },
    runner: {
      identity: 'kate_mac_mccaffrey_digital_tinker', credits: c.id === 'observe_and_destroy' ? 4 : 18,
      tags: c.type === 'operation' ? 2 : 0,
      hand: ['diesel', 'sure_gamble', 'daily_casts', 'corroder'],
      deck: ['diesel', 'mimic', 'sure_gamble', 'modded', 'datasucker', 'corroder', 'diesel',
        'daily_casts', 'modded', 'mimic', 'datasucker', 'corroder'],
      scored: ['priority_requisition'], discard: ['sure_gamble', 'parasite'],
    },
    rig: [{ id: 'datasucker', counters: { virus: 1 }, marks: { gainedVirus: openingSerial({ side: c.side }) } },
      'scrubber', 'dyson_mem_chip'],
    servers: [
      { id: 'rd', ice: ['ice_wall'] },
      { id: 'remote1', ice: ['enigma'], root: c.type === 'agenda' || c.type === 'ice' ? [] :
        [{ id: 'priority_requisition', counters: { advancement: 1 } }] },
    ],
    flags: { lastRuns: 2, lastSuccess: 1, lastSteal: 1, lastStolenPoints: 3, lastTrash: 1,
      lastAccess: 1, lastAccessTrash: 1, lastResources: 1 },
  }
  if (c.type === 'program') position.servers!.push({ id: 'hq', ice: ['neural_katana'] })
  if (c.type === 'event' || c.type === 'hardware') position.rig!.push('corroder', 'yog_0')
  // Give conditional cards the prior results and targets they require.
  if (c.side === 'runner' && /only if you (made|stole)/i.test(c.text))
    Object.assign(position.flags!, { runs: 3, success: 3, 'success:rd': 1, 'success:archives': 1, 'success:hq': 1, steal: 1 })
  if (c.id === 'shipment_from_tennin') position.flags = { lastRuns: 1 }
  if (c.id === 'myoshu' || c.id === 'aggressive_negotiation') Object.assign(position.flags!, { score: 1, scoredOlder: 1 })
  if (c.id === 'measured_response') position.corp.scored!.push('project_vitruvius')
  if (c.type === 'identity') position[c.side].identity = c.id
  else position[c.side].hand!.unshift(c.id)
  return position
}

const filter = new RegExp(process.argv[2] ?? '')
const level = Number(process.env.LEVEL ?? 2)
const pool = Object.values(cards).filter(c => c.formats.includes('unlimited') && filter.test(c.id))
if (![0, 1, 2].includes(level) || !pool.length) throw Error('Expected LEVEL 0, 1 or 2 and a matching card ID pattern')
const totals = { cards: pool.length, identities: 0, played: 0, preferred: 0, nonpositive: 0, decisions: 0, failures: 0 }

function audit(c: Card) {
  const position = positionFor(c), lists = puzzleDecks(position), seed = 'architect/' + c.id
  function restore(g: Match) {
    if (c.id === 'blackmail' || c.id === 'investigative_journalism') g.corp.badPub = 1
    if (c.id === 'en_passant') {
      const ice = g.servers.find(s => s.id === 'rd')!.ice[0]
      ice.rezzed = false
      g.flags['passedRun:' + ice.uid] = g.flags.runs
    }
  }
  const game = new Match(seed, lists.corp, lists.runner, undefined, { position, restore }, false, 'unlimited',
    undefined, 'headless')
  const memory: Record<Side, Memory> = { corp: {}, runner: {} }
  const probe = c.type === 'identity' ? undefined : game[c.side].hand[0]
  let played = false, attacked = false, rezzed = false
  for (let n = 0, start = game.serial; !game.winner && game.serial < start + 3; n++) {
    const side = game.actingSeat, v = game.project(side), m = memory[side]
    if (n >= 300) throw Error('Decision cap at ' + (v.prompt ?? v.phase))
    const list = level === 2 ? lists[side === 'corp' ? 'runner' : 'corp'].cards : undefined
    const x = observeDecision(v, level, m, list, true)
    const scores = new Map<string, number>()
    const best = rank(x, scores, policyRoll(seed, v, game.decisionNumber))
    if (!best || !Number.isFinite(best.score) || [...scores.values()].some(s => !Number.isFinite(s)))
      throw Error('Missing or nonfinite decision at ' + (v.prompt ?? v.phase))
    const choice = avoidOptionalLoop(x, best, m)
    if (!v.actions.includes(choice.action)) throw Error('Action outside the legal menu')
    let action = choice.action
    if (probe) {
      const plays = v.actions.filter(a => !played && a.card === probe.uid && a.kind === 'play')
      const rez = v.actions.find(a => !rezzed && a.kind === 'rez' && a.card === probe.uid)
      const run = v.actions.find(a => !attacked && c.side === 'corp' && probe.server &&
        a.kind === 'run' && a.server === probe.server)
      if (plays.length) {
        action = plays.sort((a, b) => (scores.get(b.key) ?? 0) - (scores.get(a.key) ?? 0))[0]
        played = true
        if (plays.includes(choice.action)) totals.preferred++
        const grade = scores.get(action.key)
        if (grade === undefined) throw Error('Missing play grade')
        if (grade <= 0) totals.nonpositive++
        if (process.env.GRADES) console.log(c.type, c.id, grade)
      } else if (rez) {
        action = rez
        rezzed = true
      } else if (run) {
        action = run
        attacked = true
      }
    }
    if (process.env.TRACE) console.log(c.id, n, v.phase, action.label, scores.get(action.key),
      action === choice.action ? choice.reason : '(probe)')
    rememberAction(x, action, m)
    game.apply(side, action.key)
    totals.decisions++
  }
  if (!probe) totals.identities++
  else if (played) totals.played++
  else throw Error('Probe never became playable')
}

for (const c of pool) {
  try { audit(c) }
  catch (e) {
    console.error(c.id, e)
    totals.failures++
    process.exitCode = 1
  }
}
console.log(JSON.stringify(totals))
