/** Registered Open lists. Each trace begins before the mulligan and
 * scores via ordinary clicks. Keep the order cases in score_order_probe. */
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'
import { reactionCases, runCases } from './reaction_check.ts'

const issuaq = 'issuaq_adaptics_sustaining_diversity', salvo = 'salvo_testing'
const office = 'offworld_office', precision = 'haas_bioroid_precision_design'
const cases = [
  { card: 'djupstad_grid', deal: 38, runner: 'daeg_first_net_cat' },
  { card: 'malapert_data_vault', deal: 16, runner: 'marrow' },
  { card: 'the_red_room', deal: 52, runner: 'hermes' },
  { card: 'tucana', deal: 18 }, { card: 'magistrate_revontulet', deal: 6 },
  { card: 'phat_gioan_baotixita', deal: 10 }, { card: 'the_powers_that_be', deal: 1 },
  { card: 'vera_ivanovna_shuyskaya', deal: 18 }, { card: issuaq, deal: 1 }, { card: salvo, deal: 0 },
]

function score(card: string, runnerCard: string | undefined, index: number) {
  const installed = ![issuaq, salvo].includes(card)
  const agenda = card === salvo ? salvo : office
  const corp: Deck = { name: 'Scoring', format: 'open', side: 'corp',
    identity: card === issuaq ? issuaq : precision,
    cards: {
      [card === salvo ? salvo : 'send_a_message']: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
      b_1001: 3, csr_campaign: 3, flyswatter: 3, hedge_fund: 3, lamplighter: 3, mahkota_langit_grid: 3,
      palisade: 3, regolith_mining_license: 3, tithe: 3, whitespace: 3,
      [installed ? card : 'perfect_recall']: 3, napd_cordon: 2,
    } }
  const runner: Deck = { name: 'Reactions', format: 'open', side: 'runner', identity: 'lat_ethical_freelancer',
    cards: {
      aircheck: 3, azimat: 3, beta_build: 3, propeller: 3, [runnerCard ?? 'pantograph']: 3, nanuq: 3, coalescence: 3,
      conduit: 3, cordyceps: 3, creative_commission: 3, word_on_the_street: 3, sure_gamble: 3,
      mantle: 3, simulchip: 3, mayfly: 3,
    } }
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid registrations for ' + card)
  const spec = { seed: 'score-listeners', index, mode: 'policy' as const, limit: 200 }
  const picks: number[] = []
  let ready: number | undefined
  let c = 0, hand = runnerCard, rezzed = false, advances = 0
  const setup = [agenda, ...(installed ? [card] : []), ...Array<string>(5).fill('credit')]
  for (const r of trace([corp, runner], spec, ({ phase, side, actions, turn }) => {
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    const rez = actions.findIndex(a => a.kind === 'rez' && a.id === card)
    let a: number
    // Issuaq scores on a later turn than the last advancement.
    if (find('score') >= 0) ready ??= turn
    if (actions.length === 1) a = 0
    else if (phase === 'mulligan') a = find('keep')
    else if (rez >= 0) { a = rez; rezzed = true }
    else if (find('score') >= 0 && (card !== issuaq || turn !== ready)) a = find('score')
    else if (phase === 'action' && side === 'corp') {
      const next = setup[c++]
      if (!next) a = advances++ < (card === salvo ? 5 : 4) ? find('advance') : find('credit')
      else if (next === 'credit') a = find('credit')
      else {
        const here = ['djupstad_grid', 'malapert_data_vault', 'tucana'].includes(next)
        const server = next === 'the_red_room' ? 'hq' : here ? 'remote1' : 'new'
        a = actions.findIndex(a => a.kind === 'play' && a.id === next && a.server === server)
      }
    } else if (phase === 'action' && hand) {
      a = actions.findIndex(a => a.kind === 'play' && a.id === hand)
      hand = undefined
    } else if (phase === 'action') a = find('credit')
    else if (phase === 'choice') {
      a = Math.max(0, actions.findIndex(a => a.answer === false || a.mode === 'decline'))
    } else a = find('continue')
    picks.push(a)
    return a
  })) {
    if (r.type !== 'step' || !r.view.corp.scored.includes(agenda) || r.phase === 'choice') continue
    if ((installed && !rezzed) || hand) throw Error('Missing setup for ' + card)
    let i = 0
    return Array.from(trace([corp, runner], { ...spec, limit: picks.length, tensors: true, liveIce: true,
      subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('Score did not finish for ' + card)
}

export const check = reactionCases(cases, p => score(p.card, p.runner, p.deal))
if (import.meta.main) runCases(check)
