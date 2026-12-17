/**
 * Manual passIce ordering on legal Open deals, through the response to
 * the run. Default stdout is private referee JSONL. Cases are zero-based.
 *
 * node --experimental-strip-types bench/rust/pass_probe.ts [--case N] [--verify EXE]
 */
import { reactionCases, runCases } from './reaction_check.ts'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'

const corp: Deck = {
  name: 'Passing', format: 'open', side: 'corp', identity: 'jinteki_restoring_humanity',
  cards: {
    send_a_message: 3, sisyphus_protocol: 3, offworld_office: 3, congratulations: 3, vertigo: 3,
    tatu_bola: 3, phoneutria: 3, hedge_fund: 3, palisade: 3, tithe: 2, whitespace: 3,
    regolith_mining_license: 3, mahkota_langit_grid: 3, napd_cordon: 3, petty_cash: 3, virtual_service_agent: 1,
  },
}
const runner: Deck = {
  name: 'Movement', format: 'open', side: 'runner', identity: 'captain_padma_isbister_intrepid_explorer',
  cards: {
    pichacao: 3, sipa: 3, marjanah: 3, dr_nuka_vrolyck: 3, aircheck: 3, azimat: 3, beta_build: 3,
    burner: 3, cataloguer: 3, chromatophores: 3, coalescence: 3, conduit: 3, cordyceps: 3,
    creative_commission: 3, sure_gamble: 3,
  },
}

const click = 'pichacao', swap = 'sipa', breaker = 'marjanah', repeat = 'sisyphus_protocol'
const money = 'congratulations', tatu = 'tatu_bola', other = 'whitespace', phone = 'phoneutria'
const score = [repeat, ...Array<string>(5).fill('advance')]
const fixtures = {
  credit: { index: 15, first: [money], rig: [click] },
  copies: { index: 118, first: [money], rig: [click, click] },
  lock: { index: 6, first: ['offworld_office', 'vertigo'], rig: [click, 'credit'] },
  swap: { index: 159, first: [other, tatu], rig: [swap, breaker] },
  hosted: { index: 1583, first: [other, tatu], rig: [swap, breaker, click] },
  noOther: { index: 1583, first: [tatu], rig: [swap, breaker, click] },
  empty: { index: 1610, first: [tatu], rig: [swap, breaker] },
  repeat: { index: 16, first: [...score, money], rig: [click] },
  twice: { index: 78, first: ['hedge_fund', ...score, 'credit', 'credit', ...score, money], rig: [] },
  forcedEnd: { index: 783, first: ['hedge_fund', ...score, 'credit', 'credit', ...score, other], rig: [] },
  short: { index: 6, first: [...score, phone], rig: [] },
  tag: { index: 22, first: ['virtual_service_agent'], rig: [click] },
}
type Plan = {
  name: keyof typeof fixtures
  last?: boolean
  unrezzed?: boolean
  decline?: boolean
  declineFirst?: boolean
  cost?: 'pay' | 'trash' | 'decline'
}

export const plans: Plan[] = [
  { name: 'credit' }, { name: 'credit', unrezzed: true },
  { name: 'copies' }, { name: 'copies', last: true },
  { name: 'lock' }, { name: 'lock', decline: true },
  { name: 'swap' }, { name: 'hosted' }, { name: 'hosted', last: true },
  { name: 'noOther' }, { name: 'empty' },
  { name: 'repeat' }, { name: 'repeat', last: true, cost: 'trash' },
  { name: 'twice', last: true }, { name: 'short', cost: 'decline' }, { name: 'tag' },
  // Whitespace ends the run on the first paid repeat. Both copies have
  // already matched, so the second still offers all affordable choices.
  { name: 'forcedEnd', cost: 'decline' }, { name: 'forcedEnd', last: true, cost: 'pay' },
  { name: 'forcedEnd', cost: 'trash' }, { name: 'forcedEnd', last: true, declineFirst: true, cost: 'pay' },
]

export function probe(plan: Plan) {
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid pass registrations')
  const { index, first, rig } = fixtures[plan.name]
  const target = first.at(-1)!, server = plan.name === 'lock' ? 'remote1' : 'hq'
  const spec = { seed: 'e87-pass', index, mode: 'policy' as const, limit: 260 }
  let c = 0, r = 0, started = false, offers = 0
  const picks: number[] = []
  const game = trace([corp, runner], spec, ({ actions, side, phase, focus, servers, runner }) => {
    const find = (kind: string, id?: string, dest?: string) =>
      actions.findIndex(a => a.kind === kind && (!id || a.id === id) && (!dest || a.server === dest))
    const purpose = actions[0].pickPurpose, source = focus?.id
    let i: number
    if (actions.length === 1) i = 0
    else if (phase === 'mulligan') i = find('keep')
    else if (find('score', repeat) >= 0) i = find('score', repeat)
    else if (phase === 'action' && side === 'corp') {
      const next = first[c++] ?? 'credit'
      if (next === 'credit' || next === 'advance') i = find(next)
      else i = find('play', next, next === target ? server : next === other ? 'rd' : next === 'hedge_fund' ? undefined : 'new')
    } else if (phase === 'action') {
      // Start on exactly 10 credits. The first encounter leaves 7, then
      // the repeat leaves 4, below Whitespace's end-the-run threshold.
      if (c < first.length) i = find(plan.name === 'forcedEnd' && runner.credits >= 10 ? 'draw' : 'credit')
      else if (r < rig.length) {
        const next = rig[r++]
        i = next === 'credit' ? find(next) : find('play', next)
      } else {
        started = true
        i = find('run', undefined, server)
      }
    } else if (phase === 'choice') {
      if (purpose === 'discard') i = actions.findIndex(a => a.id !== repeat && a.id !== target)
      else if (purpose === 'order') i = plan.last ? actions.length - 1 : 0
      else if (purpose === 'replace') i = actions.findIndex(a => a.mode === 'decline')
      else if (purpose === 'hostOnIce') {
        const ice = servers.find(s => s.id === server)!.ice[0]
        i = actions.findIndex(a => a.card === ice.uid)
      } else if (source === click) i = actions.findIndex(a => a.answer === !plan.decline)
      else if (source === repeat) {
        const initial = plan.name === 'forcedEnd' && offers++ === 0
        const mode = initial ? plan.declineFirst ? 'decline' : 'pay' : plan.cost ?? 'pay'
        i = actions.findIndex(a => a.mode === mode)
      } else if (source === swap || source === tatu || purpose === 'trash') i = find('select')
      else throw Error('Unexpected pass choice for ' + plan.name)
    } else if (phase === 'access') i = actions.findIndex(a => a.access === 'leave' || a.access === 'steal')
    else if (!plan.unrezzed && find('rez', target) >= 0) i = find('rez', target)
    else {
      const auto = actions.findIndex(a => a.dynamic === 'auto-pump-and-break')
      i = auto >= 0 ? auto : find('continue')
    }
    picks.push(i)
    return i
  })
  for (const row of game) {
    if (!started || row.type !== 'step' || row.phase !== 'response') continue
    let i = 0
    return Array.from(trace([corp, runner], { ...spec, limit: picks.length, tensors: true,
      liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('No response after the run for ' + plan.name)
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)
