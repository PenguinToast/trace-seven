// Hold all ordinary decisions fixed to the same Hard policy. Only the
// bid changes. Even the opponent testing the old tell gets a seat view.
import { resolve } from 'node:path'
import { observeDecision, rememberAction, type Memory } from '../ai/memory.ts'
import { rank } from '../ai/policy.ts'
import type { psiBid } from '../ai/psi.ts'
import type { Deck } from '../catalog.ts'
import { Match } from '../engine.ts'
import { library } from '../lists.ts'
import { policyRoll } from '../policyRoll.ts'
import { cardHints } from '../registry.ts'
import type { Action, Side, View } from '../types.ts'
import { substitutePlaysets } from './scoringLists.ts'
import { worlds2026 } from './worlds2026.ts'

const { decks, heldOut } = worlds2026()
// The cut has no psi Corp deck. Keep the same seven psi lists and
// switch only the opposing Runner pool for the transfer check.
const split = process.env.SPLIT ?? 'train'
if (!['train', 'test', 'all'].includes(split)) throw Error('Unknown Runner split')
const runners = Object.keys(decks).filter(id => decks[id].side === 'runner' &&
  (split === 'all' || heldOut.has(id) === (split === 'test')) &&
  (!process.env.RUNNER || process.env.RUNNER.split(',').includes(id)))
const lists: Record<string, Deck> = {
  ...library, ...decks,
  'psi-redirect': substitutePlaysets('adv-jinteki', { adrian_seis: 'letheia_nisei' }),
  'psi-manifold': substitutePlaysets('adv-jinteki', { mindscaping: 'hyoubu_precog_manifold' }),
}
const corps = Object.entries(lists).filter(([, d]) => d.side === 'corp' &&
  Object.keys(d.cards).some(id => cardHints[id]?.psi)).map(([id]) => id)
  .filter(id => !process.env.CORP || process.env.CORP.split(',').includes(id))
if (!corps.length || !runners.length) throw Error('No psi matchups selected')

// Swap just the bid evaluator, so the reference never changes the action
// policy or the memory recorded before or after the contest.
const reference: typeof psiBid | undefined = process.env.PSI_BASELINE
  ? (await import(resolve(process.env.PSI_BASELINE))).psiBid : undefined

// The previous Corp's formula used only public facts. The previous
// Runner always chose the first bid. A reader makes the cheapest legal
// counterbid to that prediction, regardless of which pilot it faces.
function predictedCorp(v: View) {
  const max = Math.min(2, v.psiBid?.available?.corp ?? v.corp.credits)
  return (v.corp.credits + v.turn + v.corp.hand.length) % (max + 1)
}

function game(seed: string, c: string, r: string, pending: string[]) {
  const [corp, runner] = pending[0].split(',')
  let same = pending
  const g = new Match(seed, lists[c], lists[r])
  const memory: Record<Side, Memory> = { corp: {}, runner: {} }
  const diverged = { corp: false, runner: false }
  const bids = []
  for (let step = 0; !g.winner; step++) {
    if (step >= 4000) throw Error('Stalled ' + seed + ' ' + pending[0])
    const side = g.actingSeat, v = g.project(side)
    const x = observeDecision(v, 'hard', memory[side], lists[side === 'corp' ? r : c].cards)
    const policy = side === 'corp' ? corp : runner
    let action: Action
    if (v.psiBid) {
      const roll = policyRoll(seed, v, g.decisionNumber, process.env.AI_SALT)!
      const options = v.actions.filter(a => a.pickPurpose === 'psiBid')
      const guess = side === 'corp' ? predictedCorp(v) : 0
      const counter = side === 'corp' ? 1 : predictedCorp(v)
      const current = rank(x, undefined, roll)!.action
      const base = reference ? reference(x, roll)!.action : current
      const uniform = options[Math.floor(roll * options.length)]
      const moves: Record<string, Action> = {
        new: current,
        base,
        uniform,
        // Counterfactual: switch only the first bid on which uniform
        // disagrees. Resume the reference on the resulting board.
        first: diverged[side] ? base : uniform,
        old: options.find(a => a.mode === guess) ?? options[0],
        read: options.find(a => a.mode === counter) ?? options[0],
      }
      if (uniform.key !== base.key) diverged[side] = true
      action = moves[policy]
      // Policies that made the same bids throughout this game have
      // exactly the same transcript, including every subsequent draw.
      same = same.filter(pair => moves[pair.split(',')[side === 'corp' ? 0 : 1]].key === action.key)
      bids.push({ side, id: v.psiBid.id, count: options.length, bid: action.mode, guess })
    } else action = rank(x)!.action
    rememberAction(x, action, memory[side])
    g.apply(side, action.key)
  }
  return { same, result: { seed, c, r, aiSalt: process.env.AI_SALT, winner: g.winner, bids } }
}

const [prefix, reps, ...variants] = process.argv.slice(2)
const shard = Number(process.env.SHARD ?? 0), shards = Number(process.env.SHARDS ?? 1)
if (!prefix || ![+reps, shard, shards].every(Number.isSafeInteger) || +reps < 1 || shard < 0 || shard >= shards ||
    !variants.length || new Set(variants).size !== variants.length ||
    variants.some(pair => !/^(new|old|read|uniform|base|first),(new|old|read|uniform|base|first)$/.test(pair)))
  throw Error('Usage: bun bench/psiGames.ts prefix repetitions old,read new,read ...')
if ((process.env.PSI_BASELINE || variants.some(pair => pair.split(',').includes('base'))) && typeof reference !== 'function')
  throw Error('Set PSI_BASELINE to an earlier ai/psi.ts exporting psiBid')
for (const c of corps) for (const r of runners) for (let i = shard; i < +reps; i += shards) {
  const seed = [prefix, c, r, i].join('/')
  let pending = variants
  while (pending.length) {
    const { same, result } = game(seed, c, r, pending)
    for (const variant of same) console.log(JSON.stringify({ ...result, variant }))
    pending = pending.filter(pair => !same.includes(pair))
  }
}
