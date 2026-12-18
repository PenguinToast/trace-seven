/** Legal Open deals for interrupts on both sides of a run. */
import assert from 'node:assert/strict'
import { listenerCounts, reactionCases, runCases } from './reaction_check.ts'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'

const built = 'weyland_consortium_built_to_last', earth = 'earth_station_sea_headquarters', teia = 'a_teia_ip_recovery'
const charm = 'lucky_charm', flip = 'flip_switch', direct = 'direct_access', shred = 'shred'
const window = 'window_of_opportunity', saci = 'saci', wall = 'palisade', asset = 'regolith_mining_license'
const seed = 'interrupt-112'

function decks(identity: string): [Deck, Deck] {
  const corp: Deck = { name: 'Remote limits', format: 'open', side: 'corp', identity, cards: {
    send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
    hedge_fund: 3, csr_campaign: 3, palisade: 3, lamplighter: 3, tithe: 3, whitespace: 3,
    regolith_mining_license: 3, mahkota_langit_grid: 3, b_1001: 3, napd_cordon: 3, petty_cash: 2,
    [identity === built ? 'winchester' : 'flyswatter']: 3,
  } }
  const runner: Deck = { name: 'Interrupts', format: 'open', side: 'runner', identity: 'zahya_sadeghi_versatile_smuggler', cards: {
    lucky_charm: 3, shred: 3, direct_access: 3, flip_switch: 3, window_of_opportunity: 3, saci: 3,
    afterimage: 3, always_have_a_backup_plan: 3, backstitching: 3, baker: 3, blueberry_diesel: 3,
    borrowed_goods: 3, bravado: 3, bukhgalter: 3, carmen: 3,
  } }
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid interrupt registration')
  return [corp, runner]
}

type Plan = { deal: number; id?: string; doubles?: boolean; order?: string; prevent?: string; answer?: boolean }
const plans: Plan[] = [
  ...[charm, shred].flatMap(order => [charm, shred, undefined].map(prevent => ({ deal: 35, order, prevent }))),
  { deal: 53 }, { deal: 53, doubles: true }, { deal: 53, doubles: true, answer: true },
  { deal: 212 }, { deal: 212, doubles: true },
  ...[teia, earth].flatMap(id => [true, false].map(answer => ({ deal: 0, id, answer }))),
]

function probe({ deal, id, doubles, order, prevent, answer }: Plan) {
  const pair = decks(id ?? built)
  const corp = deal === 35 ? [asset, wall] : deal === 53 ? ['winchester'] : deal === 212 ? [wall] : []
  const runner = deal === 35 ? [charm, 'hq', shred] : deal === 53 ? [flip, ...(doubles ? [flip] : []), 'rd']
    : deal === 212 ? [saci, ...(doubles ? [saci] : []), 'rd', window] : [direct]
  const spec = { seed, index: deal, mode: 'policy' as const, limit: 90 }
  const picks: number[] = []
  let c = 0, r = 0
  const server = deal === 35 ? 'remote1' : deal === 0 ? 'archives' : 'rd'
  const prefix = trace(pair, spec, ({ phase, side, actions, focus, prompt }) => {
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    const yes = (accept: boolean) => actions.findIndex(a => a.answer === accept)
    const target = actions[0].pickPurpose
    let i: number
    if (actions.length === 1) i = 0
    else if (phase === 'mulligan') i = find('keep')
    else if (phase === 'action') {
      const next = (side === 'corp' ? corp[c++] : runner[r++]) ?? 'credit'
      if (next === 'credit') i = find(next)
      else if (next === 'hq' || next === 'rd') i = actions.findIndex(a => a.kind === 'run' && a.server === next)
      else i = actions.findIndex(a => a.kind === 'play' && a.id === next && (!a.server || a.server === (next === asset ? 'new' : server)))
    } else if (phase === 'choice') {
      if (target === 'order') i = order ? actions.findIndex(a => a.id === order) : 1
      else if (target === 'install' || target === 'replace') i = actions.findIndex(a => a.mode === 'decline')
      else if (target === 'run') i = actions.findIndex(a => a.mode === server)
      else if (focus?.id === charm) i = yes(prevent === charm)
      else if (focus?.id === shred) i = yes(prevent !== shred)
      else if (focus?.id === direct) i = yes(!!answer)
      else if (focus?.id === flip) i = doubles && target === 'trash' ? (answer ? 1 : actions.length - 1) : yes(false)
      else i = 0
    } else if (phase === 'access') i = actions.findIndex(a => a.access === 'leave' || a.access === 'steal')
    else {
      const rez = actions.findIndex(a => a.kind === 'rez' && (a.id === 'winchester' || a.id === wall))
      i = rez >= 0 ? rez : find('continue')
    }
    if (i < 0) throw Error(JSON.stringify({ deal, phase, side, focus, prompt, target, actions: actions.slice(0, 3) }))
    picks.push(i)
    return i
  })
  for (const row of prefix) {
    if (r < runner.length || row.type !== 'step' || row.phase !== 'response') continue
    let i = 0
    const rows = Array.from(trace(pair, { ...spec, limit: picks.length, tensors: true, liveIce: true, subroutines: true,
      captions: true, runHistory: true, corpText: true }, () => picks[i++]))
    if (rows[0]?.type === 'game' && rows[0].listeners) {
      const { matched, fired } = listenerCounts(rows)
      if (order) {
        // The first interrupt can prevent the stop. The sibling still matched.
        for (const name of [shred, charm]) {
          const key = 'wouldEndRun:' + name
          assert.equal(matched[key], 1)
          assert.equal(fired[key] ?? 0, order === prevent && name !== order ? 0 : 1)
        }
      } else {
        // Flip Switch uses one shared choice per trace. Each Saci pays independently.
        const key = id ? 'unblanked:' + id : deal === 212 ? 'derez:' + saci : 'beforeTrace:' + flip
        const n = deal === 53 || doubles ? 2 : 1
        assert.equal(matched[key], n)
        assert.equal(fired[key], n)
      }
    }
    return rows
  }
  throw Error('Missing return from interrupt')
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)
