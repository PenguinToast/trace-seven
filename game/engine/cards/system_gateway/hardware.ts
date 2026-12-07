import type { Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { after, follow } from '../../effects.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { trashFromHand } from '../shared/selection.ts'
import { turnLimit } from '../../turnLimits.ts'
import { click, gain, load, once, take } from '../shared/gateway.ts'

const mu = () => 1

const pantograph: Effect = function* (g, p) {
  return yield* follow(gain(1)(g, p), pantographAfterGain1, { g, p })
}

export const hardwareCards: Record<string, Definition> = {
  carnivore: {
    turnLimits: [turnLimit('Trash on access')],
    mod: { mu },
    accessAbilities: (g, p, target) =>
      once(g, p) && g.runner.hand.length >= 2 + g.mod('trashGrip', target)
        ? [
            {
              kind: 'choice',
              ...labeled(msg('Carnivore · trash 2 cards from grip to trash this card')),
              pickVerb: 'Trash this + 2 from grip',
              exec: function* () {
                p.marks.used = g.serial
                return yield* follow(trashFromHand(g, p, 2, { hint: msg('Pay this cost to trash {0}.', cardName(target.card.title)) }), carnivoreAccessAbilitiesExecAfterTrashFromHand, { g, target })
              },
            },
          ]
        : [],
  },
  docklands_pass: {
    ai: { access: { server: 'hq', once: true, cards: 1 } },
    turnLimits: [turnLimit('Extra HQ access', g => g.flags['breach:hq'])],
    accessBonus: (g, _p, { server }) => server === 'hq' && !g.flags['breach:hq'] ? 1 : 0,
    mod: { access: (g) => (g.run?.flags['breaching:hq'] && g.flags['breach:hq'] === 1 ? 1 : 0) },
  },
  pennyshaver: {
    mod: { mu },
    on: { success: load(1) },
    abilities: click('Load 1 and take all credits', msg('Cash out'), function* (g, p) {
      g.store(p, 1)
      yield* take(Infinity)(g, p)
    }),
  },
  dzmz_optimizer: {
    turnLimits: [turnLimit('Program discount', g => g.flags['install:program'])],
    installCostResets: g => !!g.flags['install:program'],
    mod: {
      mu,
      installCost: (g, p, t) => (t?.card.type === 'program' && !g.flags['install:program'] ? -1 : 0),
    },
  },
  pantograph: { mod: { mu }, on: { steal: pantograph, score: pantograph } },
  t400_memory_diamond: { mod: { mu, handSize: () => 1 } },
}

const pantographAfterGain1 = after('pantograph', 'after-gain1',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    return yield* follow(g.pick(
      'runner',
      msg('Install a card from your grip?'),
      g.runner.hand.filter((q) => g.canInstall(q)),
      true,
      p,
      { installDiscount: 0 },
    ), pantographAfterPick, { g })
  })

const carnivoreAccessAbilitiesExecAfterTrashFromHand = after('carnivore', 'access-abilities-exec-after-trash-from-hand',
  function* ({ g, target }: { g: Game; target: Piece }): Flow {
    yield* g.trash(target, true)
  })

const pantographAfterPick = after('pantograph', 'after-pick',
  function* ({ g }: { g: Game }, t: Piece | undefined): Flow {
    if (t) yield* g.install(t)
  })
