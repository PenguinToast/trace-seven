// Hold all ordinary decisions fixed to the same Hard policy. Only the
// bid changes. Even the opponent testing the old tell gets a seat view.
import { observeDecision, rememberAction, type Memory } from '../ai/memory.ts'
import { rank } from '../ai/policy.ts'
import type { Deck } from '../catalog.ts'
import { Match } from '../engine.ts'
import { library } from '../lists.ts'
import { policyRoll } from '../policyRoll.ts'
import { cardHints } from '../registry.ts'
import type { Action, Side, View } from '../types.ts'
import { substitutePlaysets } from './scoringLists.ts'
import { worlds2026 } from './worlds2026.ts'

const { decks, heldOut } = worlds2026()
const runners = Object.keys(decks).filter(id => !heldOut.has(id) && decks[id].side === 'runner' &&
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
  const bids = []
  for (let step = 0; !g.winner; step++) {
    if (step >= 4000) throw Error('Stalled ' + seed + ' ' + pending[0])
    const side = g.actingSeat, v = g.project(side)
    const x = observeDecision(v, 'hard', memory[side], lists[side === 'corp' ? r : c].cards)
    const policy = side === 'corp' ? corp : runner
    let action: Action
    if (v.psiBid) {
      const roll = policyRoll(seed, v, process.env.AI_SALT)!
      const options = v.actions.filter(a => a.pickPurpose === 'psiBid')
      const guess = side === 'corp' ? predictedCorp(v) : 0
      const counter = side === 'corp' ? 1 : predictedCorp(v)
      const moves: Record<string, Action> = {
        new: rank(x, undefined, roll)!.action,
        uniform: options[Math.floor(roll * options.length)],
        old: options.find(a => a.mode === guess) ?? options[0],
        read: options.find(a => a.mode === counter) ?? options[0],
      }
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
    variants.some(pair => !/^(new|old|read|uniform),(new|old|read|uniform)$/.test(pair)))
  throw Error('Usage: bun bench/psiGames.ts prefix repetitions old,read new,read ...')
for (const c of corps) for (const r of runners) for (let i = shard; i < +reps; i += shards) {
  const seed = [prefix, c, r, i].join('/')
  let pending = variants
  while (pending.length) {
    const { same, result } = game(seed, c, r, pending)
    for (const variant of same) console.log(JSON.stringify({ ...result, variant }))
    pending = pending.filter(pair => !same.includes(pair))
  }
}
