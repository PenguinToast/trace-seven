import type { Definition, Flow, Game, Piece } from '../../api.ts'
import { cardRule } from '../../effects.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { breaker, is as iceIs, tokenPump } from '../shared/ice.ts'
import { extra, is, place } from '../shared/rig.ts'

const opposite = (g: Game, p: Piece, t?: Piece) => Number(p.host === t)

export const programCards: Record<string, Definition> = {
  gourmand: {
    runnerPayoff: { draw: true },
    accessAbilities: (g, p, t) =>
      is(t, 'agenda')
        ? []
        : [
            {
              kind: 'choice',
              ...labeled(msg('Trash {0} to trash this card and draw 1', cardName(p))),
              pickVerb: 'Trash both · draw 1',
              exec: function* () {
                return yield* gourmandRule.resolve({ cost: 'self', g, t }, g.trashAsCost(p))
              },
            },
          ],
  },
  hantu: { ...breaker('sentry', 1, 1, 0, 0), ...tokenPump('virus', 2) },
  rising_tide: {
    ...breaker('barrier', 1, 1, 1, 1),
    strength: (g) => g.runner.discard.filter((q) => iceIs(q, 'fracter')).length,
  },
  sang_kancil: breaker(
    'code gate',
    1,
    1,
    (g) => (iceIs(g.run?.source, 'event') && iceIs(g.run?.source, 'run') ? 1 : 3),
    2,
  ),
  azimat: { recurring: 2, creditFor: (g, _p, purpose, t) => g.paysTrashCost(purpose, t) },
  chromatophores: {
    hostIce: true,
    installBefore: 'encounter',
    mod: { 'subtype:barrier': opposite, 'subtype:code gate': opposite, 'subtype:sentry': opposite },
  },
  devadatta_drone: {
    ai: { access: { server: 'rd', cards: { counter: 'power', max: 1 } } },
    accessBonus: (_g, p, { server }) => server === 'rd' && p.counters.power > 0 ? 1 : 0,
    install: place(2),
    when: { breach: (g, p) => !!g.run?.flags['breaching:rd'] && p.counters.power > 0 },
    on: { breach: extra(1) },
  },
  principia: { ...breaker('barrier', 1, 1, 2, 2), discountPerProgram: (q) => +iceIs(q, 'icebreaker') },
}

type GourmandProgress =
  | { g: Game; t: Piece; cost: 'self' }
  | { g: Game; cost: 'accessed' }
const gourmandRule = cardRule('gourmand', function* (state: GourmandProgress): Flow {
  switch (state.cost) {
    case 'self': {
      const { g, t } = state
      return yield* gourmandRule.resolve({ cost: 'accessed', g }, g.trash(t, true))
    }
    case 'accessed': {
      const { g } = state
      yield* g.draw('runner', 1)
      return
    }
  }
}, { owns: child => child.trash })
