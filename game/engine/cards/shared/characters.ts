import { canAdvance } from '../../pieces.ts'
import { publicCondition } from '../../publicQuestion.ts'
import { reply, ask, mechanic } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { msg } from '../../messages.ts'
import type { OfferLabel } from '../../actionTerms.ts'
export { centralIds as central } from '../../state.ts'
import { activated, needUnused, type Requirement } from '../../activated.ts'
import { needPayment } from '../../requirements.ts'
import { registry } from '../../api.ts'
import { abilityDisplay } from './abilityDisplay.ts'
import type { CardContext, AbilityLimit, Definition, Effect, Flow, Game, LookOptions, Piece } from '../../api.ts'
import { once, turnLimit } from '../../turnLimits.ts'

export const C = 'corp'

export const R = 'runner'

export const own = publicCondition((g: Game, p: Piece) => p.owner === g.active)

export { canAdvance }

export const type = (p: Piece | undefined, t: string) => p?.card.type === t || !!p?.card.subtypes.includes(t)

export const increase = (p: Piece, k = 'power', n = 1) => (p.counters[k] = (p.counters[k] || 0) + n)

export { once }

export const stamp = (g: Game, p: Piece) => (p.marks.used = g.serial)

export const flip = (g: Game, p: Piece) => {
  p.marks.face = +!p.marks.face
  g.logBoard({ kind: 'flip', uid: p.uid }, L.event(L.msg('Identity'), L.card(p)))
}

export const trigger = (
  event: string,
  fx: Effect,
  when: (g: Game, p: Piece, t?: Piece) => boolean = own,
  limit?: AbilityLimit,
): Definition => ({
  ...(limit && { turnLimits: [limit] }),
  on: { [event]: fx },
  when: { [event]: when },
})

type IdentityActivation = CardContext & { print: string; face: number }
const activation = mechanic('identity-ability', ({ g, p, print, face }: IdentityActivation) => {
  const ability = registry[print].paidIdentity
  if (ability?.face !== face) throw Error('Missing printed identity ability')
  return ability.effect(g, p)
}, child => child.paying)

// The same terms govern the UI, affordability and payment. Only a genuine
// once-per-turn activation can be spent. An unavailable target is different.
export function identityAbility(
  id: string,
  terms: { caption: string; clickCost: number; creditCost?: number; oncePerTurn?: boolean; face?: number; bothFaces?: boolean },
  label: OfferLabel,
  fx: Effect,
  need?: Requirement,
): Definition {
  const { oncePerTurn, bothFaces, face = 0, ...profile } = terms
  const { clickCost, creditCost } = profile
  const payment = creditCost ? msg('Pay {0}₡', creditCost) : undefined
  const display = abilityDisplay(label, clickCost, payment)
  // Absent on another face is different from visible but unaffordable.
  const printed = (p: Piece) => !!bothFaces || (p.marks.face ?? 0) === face
  const used = (g: Game, p: Piece) => !!oncePerTurn && !once(g, p)
  return {
    ...(oncePerTurn && { turnLimits: [turnLimit('Once per turn', undefined, (_g, p) => printed(p))] }),
    identityAbility: (g, p) => printed(p) ? { ...profile, ...(used(g, p) && { used: true }) } : undefined,
    abilities: activated({
      ...display.action, printed: (_g, p) => printed(p),
      need: (g, p, s, phase) => (oncePerTurn ? needUnused(g, p) : undefined)
        ?? (creditCost ? needPayment(g, s, creditCost) : undefined)
        ?? need?.(g, p, s, phase),
    }, (g, p, s) => {
      return [{
        kind: 'ability',
        ...display.offer(g, p),
        exec: function* () {
          stamp(g, p)
          if (creditCost) return yield* activation.resolve({ g, p, print: id, face },
            g.fund(s, creditCost, { clicks: clickCost }))
          g.spendClicks(s, clickCost, p)
          return yield* fx(g, p)
        },
      }]
    }),
  }
}

export function install(id: string, test: (g: Game, c: Piece) => boolean, discount = 0): Effect {
  const installed = reply(function* ({ g }: { g: Game }, t?: Piece): Flow {
    if (t) yield* g.install(t, undefined, discount)
  })
  const choose = ask({ card: id, choose: 'install-from-hand' }, ({ g, p }: CardContext) => g.pick(
    p.owner, msg('Install from hand?'), g[p.owner].hand.filter(c => test(g, c) && g.canInstall(c, discount)),
    true, p, { installDiscount: discount },
  ), installed)
  return (g, p) => choose({ g, p })
}

export const look = (g: Game, p: Piece, arr: Piece[], visibility?: Pick<LookOptions, 'publicCount'>) => {
  if (!arr.length) return
  const text = L.source(p, ...arr.map(c => L.card(c)))
  g.lookAtTop(arr[0].owner, arr, { side: p.owner, text, ...visibility })
}

export const first = (
  label: string,
  event: string,
  fx: Effect,
  test: (g: Game, p: Piece, t?: Piece) => boolean = () => true,
): Definition => ({
  firstTrigger: event,
  ...trigger(
    event,
    function* (g, p, t) {
      stamp(g, p)
      yield* fx(g, p, t)
    },
    (g, p, t) => once(g, p) && test(g, p, t),
    turnLimit(label),
  ),
})

export const topInstall = (allowAgenda: boolean, visibility?: Pick<LookOptions, 'publicCount'>): Effect =>
  function* (g, p) {
    const top = g.corp.deck.slice(0, 3)
    look(g, p, top, visibility)
    return yield* sharedTopInstallResolveTarget({ g, p, allowAgenda })
  }

export function unblank(program: Definition, effect: Effect): Definition {
  return { ...program, on: { ...program.on, unblanked: effect } }
}

const sharedTopInstallResolveTarget = ask({ choose: 'install-top-of-rd' },
  ({ g, p, allowAgenda }: { g: Game; p: Piece; allowAgenda: boolean }) => {
    const top = g.corp.deck.slice(0, 3)
    return g.pick(
      C,
      msg('Install from top of R&D?'),
      top.filter((t) => (allowAgenda || !type(t, 'agenda')) && g.canInstall(t)),
      true,
      p,
      { installDiscount: 0, fromTop: top },
    )
  },
  function* ({ g }, q): Flow {
    if (q) {
      g.log(L.corp(L.text('Corp installs card {n} from the top of {server}', { n: g.corp.deck.indexOf(q) + 1, server: L.msg('R&D') })))
      yield* g.install(q)
    }
  })
