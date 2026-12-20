import type { CardContext, Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { trashFromHand } from '../shared/selection.ts'
import { turnLimit } from '../../turnLimits.ts'
import { click, load, once, take } from '../shared/gateway.ts'

const mu = () => 1
const firstProgramDiscount = 1
const trashWithGrip = 2

const pantograph: Effect = function* (g, p) {
  g.gain('runner', 1)
  return yield* pantographTarget({ g, p })
}

export const hardwareCards: Record<string, Definition> = {
  carnivore: {
    ai: { trashWithGrip },
    payUnderTrashProhibition: true,
    turnLimits: [turnLimit('Trash on access')],
    mod: { mu },
    accessAbilities: (g, p, target) =>
      once(g, p) && g.runner.hand.length >= trashWithGrip + (g.mod('cannotTrash', target) ? 0 : g.mod('trashGrip', target))
        ? [
            {
              kind: 'choice',
              ...(g.mod('cannotTrash', target)
                ? labeled(msg('{0} · trash 2 cards from grip only', cardName(p)))
                : { ...labeled(msg('{0} · trash 2 cards from grip to trash this card', cardName(p))), pickVerb: 'Trash this + 2 from grip' }),
              exec: function* () {
                p.marks.used = g.serial
                return yield* carnivoreRule.resolve({ g, target }, carnivoreTrash({ g, p, target }))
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
    ai: { economyAction: { clicks: 1, credits: 1, takeAll: true } },
    mod: { mu },
    on: { success: load(1) },
    abilities: click(msg('Load 1 and take all credits'), msg('Cash out'), function* (g, p) {
      g.store(p, 1, 'click')
      yield* take(Infinity)(g, p)
    }),
  },
  dzmz_optimizer: {
    ai: { firstProgramDiscount },
    turnLimits: [turnLimit('Program discount', g => g.flags['install:program'])],
    installCostResets: g => !!g.flags['install:program'],
    mod: {
      mu,
      installCost: (g, p, t) => (t?.card.type === 'program' && !g.flags['install:program'] ? -firstProgramDiscount : 0),
    },
  },
  pantograph: { runnerPayoff: { credits: true }, mod: { mu }, on: { steal: pantograph, score: pantograph } },
  t400_memory_diamond: { mod: { mu, handSize: () => 1 } },
}

const carnivoreRule = cardRule('carnivore', function* ({ g, target }: { g: Game; target: Piece }): Flow {
  yield* g.trash(target, true)
}, { owns: child => child.choice === 'trash-from-hand', allows: child => child.choice === 'trash-from-hand' || child.trash })

const pantographTarget = ask({ card: 'pantograph', choose: 'install-from-grip' },
  ({ g, p }: CardContext) => g.pick(
    'runner',
    msg('Install a card from your grip?'),
    g.runner.hand.filter((q) => g.canInstall(q)),
    true,
    p,
    { installDiscount: 0 },
  ),
  function* ({ g }, t): Flow {
    if (t) yield* g.install(t)
  })

const carnivoreTrash = trashFromHand('carnivore', ({ g, target }: { g: Game; p: Piece; target: Piece }) => ({
  count: trashWithGrip, hint: g.mod('cannotTrash', target)
    ? msg('Trash {0} cards from your grip', trashWithGrip) : msg('Pay this cost to trash {0}.', cardName(target)),
}))
