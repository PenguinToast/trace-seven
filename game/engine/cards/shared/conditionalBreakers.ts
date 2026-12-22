import { activated, type Requirement } from '../../activated.ts'
import { termsOffer } from '../../actionTerms.ts'
import { includesBreakFees, type CardContext, type Definition, type Flow, type Game, type Piece, type RuleChoice } from '../../api.ts'
import { customBreakFee, breakTargetReason, needIce, needIceType, needStrength, pumpTerms } from '../../breakRequirements.ts'
import { ask, mechanic } from '../../effects.ts'
import { cardName, joinMessages, msg } from '../../messages.ts'
import { def } from '../../pieces.ts'
import { optionalQuestion } from '../../publicQuestion.ts'
import { needPayment } from '../../requirements.ts'
import { amounts, canInstallFromDiscard } from './events.ts'
import { derez } from './extras.ts'
import { breaker } from './ice.ts'

const toBottom = mechanic('bottom-stack', function*({ g, p }: CardContext): Flow {
  const i = g.runner.deck.indexOf(p)
  if (i >= 0) g.runner.deck.push(...g.runner.deck.splice(i, 1))
}, child => child.trash)
export const bottomProgram = (g: Game, p: Piece) => toBottom.resolve({ g, p }, g.uninstall(p, 'deck'))

const returnPaid = mechanic('return-breaker', function*({ g, p, ice, returned }: CardContext & { ice: Piece; returned?: true }): Flow {
  if (!returned) return yield* returnPaid.resolve({ g, p, ice, returned: true }, g.uninstall(p, 'hand'))
  if (ice.rezzed) yield* derez(g, ice)
}, (child, { p, returned }) => returned ? child.trash : child.pays('runner', p, 2, 'ability'))
const returning = termsOffer({ effect: msg('Derez a card'), cost: joinMessages([msg('{0}₡', 2), msg('Return an installed card to the grip')]) })
export function hawk(type: string, fee: number, per: number, pump: number, boost: number): Definition {
  return {
    ...breaker(type, fee, per, pump, boost),
    abilities: activated({
      terms: returning.terms, need: (g, p, _s, phase) => needIce(g, phase) ??
        (!g.run!.subs.length || !g.subtype(g.run!.ice!, type) || !g.run!.subs.every(s => s.broken && s.by === p) ? msg('Breaking is prevented.') : undefined)
        ?? needPayment(g, 'runner', 2, 'ability', p)
    },
      (g, p) => [{ kind: 'ability', ...returning, creditCost: 2, exec: () => returnPaid.resolve({ g, p, ice: g.run!.ice! }, g.fund('runner', 2, { purpose: 'ability', target: p })) }])
  }
}

type Mixed = CardContext & { n: number; boost: number; rest?: true }
const mixedPaid = mechanic('mixed-stealth-boost', function*({ g, p, n, boost, rest }: Mixed): Flow {
  if (!rest && n > 1) return yield* mixedPaid.resolve({ g, p, n, boost, rest: true }, g.fund('runner', n - 1, { purpose: 'ability', target: p }))
  g.boost(p, boost)
}, (child, { p, n, rest }) => child.pays('runner', p, rest ? n - 1 : 1, rest ? 'ability' : 'stealth'))
function payMixed(g: Game, p: Piece, n: number, boost: number) {
  return mixedPaid.resolve({ g, p, n, boost }, g.fund('runner', 1, { purpose: 'stealth', target: p }))
}
// CR 1.16.10b, 9.5.6a and 9.5.7b: a combined activation can break
// subroutines. Its additional costs are due before the strength check.
function boostAmounts(g: Game, p: Piece, combined: boolean) {
  const extra = combined ? customBreakFee(g, p) : 0
  const choices: RuleChoice[] = amounts(g.money('runner', 'ability', p) - extra, '₡').slice(1)
  if (extra) for (const choice of choices) {
    const value = Number(choice.mode)
    choice.creditCost = value + extra
    choice.amountOffer = { value, pay: choice.creditCost }
  }
  const r = g.run, breaker = def(p).breaker
  if (!breaker || !r?.ice?.rezzed || r.ended || breakTargetReason(g, p, breaker, r.phase)) return choices
  const gap = g.strength(r.ice) - g.strength(p)
  if (gap > choices.length) return choices
  // Paperclip's X buys strength and breaks up to X rows. Fawkes buys
  // strength for the run and pays separately to break each subroutine.
  const rows = combined ? Math.min(g.breakLimit(r.ice, p), r.subs.filter(s => !s.broken && !s.fired).length) : 0
  const value = Math.min(choices.length, Math.max(gap, rows))
  if (value > 0) choices[value - 1].amountOffer = { ...choices[value - 1].amountOffer, value, preferred: true }
  return choices
}
const mixedVariable = ask({ mechanic: 'ice', choose: 'mixed-boost-amount' },
  ({ g, p }: CardContext) => g.choose('runner', cardName(p), boostAmounts(g, p, false), p),
  ({ g, p }, i) => payMixed(g, p, i + 1, i + 1))
export function mixedPump(type: string, fee: number): Definition {
  const terms = pumpTerms({ effect: msg('+{0} strength', fee ? 4 : 'X'), cost: msg('{0}₡', fee || 'X'), detail: msg('Requires a stealth credit.') })
  return {
    stealthCost: true, breaker: { ...breaker(type, 1, 1, 0, 0).breaker!, pumpRun: true },
    abilities: activated({ kind: 'pump', publicTerms: terms, need: (g, p) => needPayment(g, 'runner', 1, 'stealth', p) ?? needPayment(g, 'runner', fee || 1, 'ability', p) },
      (g, p, _s, phase) => phase === 'encounter-ice' || phase === 'outside-pump' ? [{
        kind: 'ability', dynamic: 'pump', ...termsOffer(terms(g, p, phase)), creditCost: fee || 1,
        exec: () => fee ? payMixed(g, p, fee, 4) : mixedVariable({ g, p })
      }] : [])
  }
}

const heapInstall = optionalQuestion({ mechanic: 'ice', choose: 'install-breaker-from-heap' }, {
  ready: canInstallFromDiscard,
  offer: ({ g, p }) => g.yes('runner', msg('Install {0}?', cardName(p)), p),
  resolve: function* ({ g, p }, yes) { if (yes) yield* g.install(p) },
})
type Combined = CardContext & { boost: number; fee: number; type: string; phase: string }
const combinedPaid = mechanic('boost-and-break', function*({ g, p, boost, type, phase }: Combined): Flow {
  g.boost(p, boost)
  if (!breakTargetReason(g, p, { type }, phase) && !needStrength(g, p)) {
    // The boost already changed the game state, so "up to" includes zero.
    const selection = g.cardPoolVersion >= 6 ? 'optional' : undefined
    yield* g.breakSubs(p, boost, selection)
  }
}, (child, { p, fee }) => child.pays('runner', p, fee, 'ability'))
const payCombined = (data: Combined) => combinedPaid.resolve(data, data.g.fund('runner', data.fee, { purpose: 'ability', target: data.p }))
const variable = ask({ mechanic: 'ice', choose: 'boost-and-break-amount' },
  ({ g, p }: CardContext & { type: string; phase: string }) => g.choose('runner', cardName(p), boostAmounts(g, p, true), p),
  (data, i) => payCombined({ ...data, fee: i + 1 + customBreakFee(data.g, data.p), boost: i + 1 }))
export function combinedBreaker(type: string, fee: number): Definition {
  const amount = fee ? 2 : 'X'
  const breakTarget: Requirement = (g, p, _s, phase) => breakTargetReason(g, p, { type }, phase)
  const baseTerms = pumpTerms({ effect: joinMessages([msg('+{0} strength', amount), msg('Break up to {0}', amount)]), cost: msg('{0}₡', fee || 'X') })
  const terms = (g: Game, p: Piece, phase: string, extra = customBreakFee(g, p)) => {
    const base = baseTerms(g, p, phase)
    if (!extra) return base
    const cost = fee ? msg('{0}₡', fee + extra) : joinMessages([base.cost!, msg('{0}₡', extra)], ' + ')
    return { ...base, cost }
  }
  return {
    breaker: { ...breaker(type, 0, 0, 0, 0).breaker!, boostAndBreak: true },
    declineRest: { timing: 'encounter', since: 6 },
    discardTriggers: ['encounter'],
    when: { encounter: (g, p, t) => p.zone === 'discard' && !!t && g.subtype(t, type) },
    on: { encounter: heapInstall },
    // CR 9.5.6a,c applies to the entire combined ability, even if a
    // separate effect would let this program retain the strength increase.
    abilities: activated({
      kind: 'pump', publicTerms: terms, breakTarget,
      need: (g, _p, _s, phase) => g.cardPoolVersion >= 6 ? needIce(g, phase) ?? needIceType(g, type) : undefined,
      breakCost: (g, p) => needPayment(g, 'runner', (fee || 1) + customBreakFee(g, p), 'ability', p),
    }, (g, p, side, phase) => {
      if (phase !== 'encounter-ice' && phase !== 'outside-pump') return []
      const ice = !breakTarget(g, p, side, phase) && g.run?.ice
      const extra = customBreakFee(g, p)
      const price = (fee || 1) + extra
      return [{
        kind: 'ability', ...termsOffer(terms(g, p, phase, extra)), creditCost: price, [includesBreakFees]: !!extra,
        ...(ice && { encounterBreak: ice.uid }),
        ...(ice && !needStrength(g, p) ? { breakCount: fee ? 2 : 1 } : { dynamic: 'pump' as const }),
        exec: () => fee ? payCombined({ g, p, fee: price, boost: 2, type, phase }) : variable({ g, p, type, phase })
      }]
    })
  }
}
