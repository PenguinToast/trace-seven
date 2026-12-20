import { clickAmount, termsOffer } from '../../actionTerms.ts'
import { income } from '../shared/abilityRules.ts'
import { publicQuestion } from '../../publicQuestion.ts'
import { choiceLabels } from '../modeLabels.ts'
import { ask, cardRule } from '../../effects.ts'
import { cardAlias, labeled, msg, serverName } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { orderAs } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import {
  C,
  R,
  central,
  identityAbility,
  flip,
  once,
  own,
  stamp,
  trigger,
  type,
  unblank,
} from '../shared/characters.ts'

const az = (t?: Piece) => type(t, 'job') || type(t, 'connection') || type(t, 'hardware')
const distinctReward = { actions: 3, clicks: 1, credits: 1 }
const runEntry = { hq: 1, remote: 6 }

const latDraw = publicQuestion({ card: 'lat_ethical_freelancer', choose: 'draw-cards' }, {
  optionalWhen: g => g.runner.hand.length === g.corp.hand.length,
  offer: ({ g, p }) => g.yes(R, msg('Draw a card?'), p),
  resolve: function* ({ g }, answer): Flow {
    if (answer) yield* g.draw(R, 1)
  },
})

export const identityCards: Record<string, Definition> = {
  az_mccaffrey_mechanical_prodigy: {
    firstTrigger: 'install',
    turnLimits: [turnLimit('Install discount')],
    installCostResets: (g, p) => !once(g, p),
    mod: { installCost: (g, p, t) => (once(g, p) && az(t) ? -1 : 0) },
    ...trigger(
      'install',
      orderAs('fixed', function* (g, p) {
        stamp(g, p)
      }),
      (g, p, t) => az(t),
    ),
  },
  lat_ethical_freelancer: { runnerPayoff: { draw: true }, ...trigger('turnEnd', latDraw) },
  mirrormorph_endless_iteration: {
    ai: { distinctReward },
    ...trigger('action', function* (g, p) {
      if (g.flags.terminal && g.cardPoolVersion < 6) {
        g.gain(C, distinctReward.credits)
        return
      }
      return yield* mirrormorphGrantBonusChoice({ g, p })
    }, g => g.active === C && g.flags.actions === distinctReward.actions && g.flags.distinct === distinctReward.actions),
  },
  hyoubu_institute_absolute_clarity: {
    turnLimits: [turnLimit('Reveal bonus', g => g.flags.revealed)],
    mod: { revealCredit: () => 1 },
    ...identityAbility(
      'hyoubu_institute_absolute_clarity',
      { caption: 'Reveal a card', clickCost: 1 },
      msg('Reveal 1 card from the grip at random or the top card of the stack'),
      function* (g, p) {
        return yield* hyoubuRevealChoice({ g, p })
      },
      g => g.runner.hand.length || g.runner.deck.length ? undefined : msg('The grip and stack are empty.'),
    ),
  },
  hoshiko_shiro_untold_protagonist: {
    runnerPayoff: { draw: true, credits: true },
    reverseIdentity: { link: 1, subtypes: ['digital'] },
    orderText: { turnStart: msg('Draw 1, then lose 1₡') },
    readsStackAtTurnStart: (g, p) => !!p.marks.face,
    when: { turnStart: (g, p) => own(g, p) && !!p.marks.face, turnEnd: own },
    on: {
      // At zero, drawing before income also prevents the loss of a credit.
      turnStart: orderAs(g => g.runner.credits ? 'runnerDraw' : undefined, function* (g) {
        return yield* hoshikoShiroUntoldProtagonistRule.resolve({ g }, g.draw(R, 1))
      }),
      turnEnd: orderAs((g, p) => !!g.flags.accessed === !!p.marks.face ? 'noTargets' : 'fixed', function* (g, p) {
        if (!!g.flags.accessed !== !!p.marks.face) {
          if (!p.marks.face) g.gain(R, 2)
          flip(g, p)
        }
      }),
    },
  },
  gamenet_where_dreams_are_real: { mod: { corpDemand: () => 1 } },
  earth_station_sea_headquarters: unblank(
    {
      ai: { runEntry },
      mod: { remoteLimit: () => 1 },
      runCost: (_g, p, server) => {
        if (p.marks.face) return central.includes(server) ? 0 : runEntry.remote
        return server === 'hq' ? runEntry.hq : 0
      },
      ...identityAbility(
        'earth_station_sea_headquarters',
        { caption: 'Flip identity', clickCost: 1, face: 0 },
        msg('Flip {0}', cardAlias('Earth Station')),
        function* (g, p) {
          flip(g, p)
        },
      ),
      ...trigger(
        'success',
        function* (g, p) {
          flip(g, p)
        },
        (g, p) => !!p.marks.face && g.run!.server === 'hq',
      ),
    },
    function* (g, p) {
      const remotes = stationRemotes(g)
      if (remotes.length < 2) return
      return yield* earthStationTrashRemotesChoice({ g, p })
    },
  ),
}

const mirrormorphIncome = income(C, distinctReward.credits)
const mirrormorphDiscount = distinctReward.clicks
const mirrormorphGrantBonusChoice = ask({ card: 'mirrormorph_endless_iteration', choose: 'credit-or-distinct-action' },
  ({ g, p }: CardContext) => g.choose(
    C,
    msg('After {0} different actions', distinctReward.actions),
    [
      { value: 'gain', ...termsOffer(mirrormorphIncome.terms) },
      ...(!g.flags.terminal ? [{ value: 'action', ...termsOffer({
        effect: choiceLabels.mirrormorph_endless_iteration.action,
        detail: msg('Costs {0} less', clickAmount(mirrormorphDiscount)),
      }) }] : []),
      ...(g.cardPoolVersion >= 6 ? [{ value: 'decline', ...labeled(msg('Decline')) }] : []),
    ],
    p,
    'mode',
  ),
  function* ({ g, p }, answer): Flow {
    if (answer === 1 && !g.flags.terminal) {
      g.distinctAction = { fallbackCredits: mirrormorphIncome.amount, source: p }
      g.changeClicks('corp', mirrormorphDiscount, p)
    } else if (!answer) mirrormorphIncome.apply(g)
  })

const hyoubuRevealChoice = ask({ card: 'hyoubu_institute_absolute_clarity', choose: 'grip-or-stack-to-reveal' },
  ({ g, p }: CardContext) => {
    const choices = [
      ...(g.runner.hand.length ? [{ value: 'grip', ...termsOffer({ effect: msg('Grip'), detail: msg('1 random card') }) }] : []),
      ...(g.runner.deck.length ? [{ value: 'stack', ...termsOffer({ effect: msg('Stack'), detail: msg('Top card') }) }] : []),
    ]
    return g.choose(C, msg('Reveal from'), choices, p)
  },
  function* ({ g }, choice): Flow {
    const fromGrip = g.runner.hand.length && choice === 0
    const t = fromGrip ? g.runner.hand[g.random(g.runner.hand.length)] : g.runner.deck[0]
    g.revealCards('corp', [t])
  })

const hoshikoShiroUntoldProtagonistRule = cardRule('hoshiko_shiro_untold_protagonist', function* ({ g }: { g: Game }): Flow {
  g.gain('runner', -1)
}, { owns: child => child.draw })

const stationRemotes = (g: Game) => g.servers.filter(s => !central.includes(s.id))
const earthStationTrashRemotesChoice = ask({ card: 'earth_station_sea_headquarters', choose: 'remote-to-keep' },
  ({ g, p }: CardContext) => {
    const remotes = stationRemotes(g)
    return g.choose(
      C,
      msg('Keep one remote server'),
      remotes.map((s) => ({ value: s.id, ...labeled(serverName(s.label)) })),
      p,
      'targetServer',
    )
  },
  function* ({ g }, keep): Flow {
    const remotes = stationRemotes(g)
    yield* g.trashMany(
      remotes.filter((_, i) => i !== keep).flatMap((s) => [...s.root, ...s.ice]),
      'game',
    )
  })
