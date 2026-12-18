/**
 * Open registrations, full manual timing. The second Corp turn installs
 * under a retained Grid while the Runner is waiting for the first root.
 * node --experimental-strip-types bench/rust/corp_install_probe.ts [--case N] [--verify EXE]
 */
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'
import { reactionCases, runCases } from './reaction_check.ts'

const grid = 'tranquility_home_grid', stoke = 'stoke_the_embers', shelter = 'lago_paranoa_shelter'
const teia = 'a_teia_ip_recovery', bangun = 'bangun_when_disaster_strikes'
const epiphany = 'epiphany_analytica_nations_undivided', act = 'the_class_act'
type Plan = { identity: string; gridFirst: boolean; drawn?: boolean; classAct?: boolean }
export const plans: Plan[] = [epiphany, bangun, teia].flatMap(identity =>
  [false, true].map(gridFirst => ({ identity, gridFirst })))
plans.push({ identity: teia, gridFirst: true, drawn: true })
plans.push({ identity: teia, gridFirst: true, classAct: true })

function registrations(identity: string, classAct: boolean): [Deck, Deck] {
  const corp: Deck = {
    name: 'Grid', format: 'open', side: 'corp', identity,
    cards: {
      send_a_message: 3, [identity === epiphany ? stoke : 'offworld_office']: 3,
      orbital_superiority: 1, superconducting_hub: 3, b_1001: 3, csr_campaign: 3, flyswatter: 3,
      hedge_fund: 3, lamplighter: 3, mahkota_langit_grid: 3, palisade: 3, regolith_mining_license: 3,
      tithe: 3, whitespace: 3, tranquility_home_grid: 3, perfect_recall: 2,
    },
  }
  const runner: Deck = {
    name: 'Shelter', format: 'open', side: 'runner', identity: 'tao_salonga_telepresence_magician',
    cards: {
      aircheck: 3, azimat: 3, beta_build: 3, propeller: 3, lago_paranoa_shelter: 3, nanuq: 3,
      coalescence: 3, conduit: 3, cordyceps: 3, creative_commission: 3,
      ...(classAct ? { word_on_the_street: 2, the_class_act: 1 } : { word_on_the_street: 3 }),
      sure_gamble: 3, mantle: 3, simulchip: 3, mayfly: 3,
    },
  }
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid Corp install registrations')
  return [corp, runner]
}

export function probe({ identity, gridFirst, drawn, classAct = false }: Plan) {
  const pair = registrations(identity, classAct), picks: number[] = []
  const spec = { seed: 'grid', index: 21, mode: 'policy' as const, limit: 90 }
  const corp = [grid, 'draw', grid, identity === epiphany ? stoke : 'superconducting_hub']
  const runner = classAct ? [shelter, 'credit', act] : [shelter]
  let ordered = false, offered = false, interrupted = false, payouts = 0
  const game = trace(pair, spec, ({ side, turn, phase, actions, focus }) => {
    const find = (kind: string, id?: string, server?: string) =>
      actions.findIndex(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
    let i = 0
    if (actions.length === 1) i = 0
    else if (phase === 'mulligan') i = find('keep')
    else if (phase === 'action') {
      const next = (side === 'corp' ? corp : runner).shift()
      i = !next || next === 'credit' ? find('credit') : next === 'draw' ? find('draw')
        : find('play', next, side === 'runner' ? undefined : next === grid ? 'new' : 'remote1')
    } else if (phase === 'choice') {
      if (actions[0].trigger === 'install') {
        if (ordered || actions.length !== 2 || actions[0].id !== (identity === epiphany ? stoke : identity)
            || actions[1].id !== grid) throw Error('Unexpected install order')
        ordered = true
        i = Number(gridFirst)
      } else if (classAct && focus?.id === act && actions[0].pickPurpose === 'discard') {
        // Once for the discard-phase draw and once inside Shelter. Both
        // Grid payouts must have settled before Shelter mills and draws.
        if (turn === 2) {
          if (!offered || interrupted || actions.length !== 2) throw Error('Unexpected Shelter draw')
          interrupted = true
        }
        i = 0
      } else if (actions[0].pickPurpose === 'replace' || turn === 1) {
        i = actions.findIndex(a => a.mode === 'decline')
      } else if (focus?.id === teia) {
        // The first Grid's draw adds another Flyswatter at the end of HQ.
        if (actions.filter(a => a.id === 'flyswatter').length !== (gridFirst ? 2 : 1))
          throw Error('A Teia evaluated the wrong hand')
        i = drawn ? actions.findLastIndex(a => a.id === 'flyswatter') : actions.findIndex(a => a.id === 'send_a_message')
      } else if (focus?.id === grid) {
        i = Number(gridFirst && payouts === 0)
        payouts++
      } else if (identity === bangun && focus?.id === 'superconducting_hub') i = actions.findIndex(a => a.answer === gridFirst)
      else if (focus?.id === shelter) {
        if (!ordered || offered || payouts !== (identity === teia && !drawn ? 2 : 1))
          throw Error('Shelter must wait for every Corp installation')
        offered = true
        i = actions.findIndex(a => a.answer === gridFirst)
      } else throw Error('Unexpected Corp install choice')
    } else i = find('rez', grid) >= 0 ? find('rez', grid) : find('continue')
    picks.push(i)
    return i
  })
  for (const row of game) {
    if (!offered || row.type !== 'step' || row.phase !== 'response') continue
    if (classAct !== interrupted) throw Error('Missing Class Act interruption during Shelter')
    let i = 0
    return Array.from(trace(pair, { ...spec, limit: picks.length, tensors: true, liveIce: true,
      subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('No priority after the install')
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)
