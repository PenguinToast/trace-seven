import { ask, after, follow } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { risk } from '../../encounterData.ts'
import { orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { central } from '../../state.ts'
import { arrangeRD } from '../shared/events.ts'
import * as corpTiming from '../shared/corpTiming.ts'
import {
  attacked,
  bounce,
  chain,
  click,
  counter,
  defenses,
  end,
  expel,
  expend,
  gain,
  installFrom,
  lockAccess,
  is,
  loss,
  mayDraw,
  net,
  oncePass,
  payEnd,
  payOr,
  purge,
  selfTrash,
  swapIce,
  tag,
  trash,
  upAll,
} from '../shared/ice.ts'

const shuffleCard: Effect = function* (g, p) {
  return yield* vantagePointIceShuffleCardTarget({ g, p })
}

const gainDraw = chain('flywheel', gain(1), mayDraw())

type Tocsin = { g: Game; p: Piece; subtype: 'barrier' | 'sentry' }
const searchIce: Effect = (g, p) => searchSubtype({ g, p, subtype: 'barrier' })

function* searchSubtype(data: Tocsin): Flow {
  return yield* tocsinSelectedTarget(data)
}

const tocsinSelectedTarget = ask('tocsin', 'target-selected-ice',
  ({ g, p, subtype }: { g: Game; p: Piece; subtype: 'barrier' | 'sentry' }) => g.pick(
    'corp',
    msg('Search R&D for a {0}', msg(subtype)),
    g.corp.deck.filter((t) => is(t, subtype)),
    true,
    p,
    { declineLabel: msg('Skip {0}', msg(subtype)), verb: 'Reveal' },
  ),
  function* ({ g, p, subtype }, q?: Piece): Flow {
    if (q) {
      g.revealCards('corp', [q])
      g.move(q, 'hand')
    }
    if (subtype === 'barrier') return yield* searchSubtype({ g, p, subtype: 'sentry' })
    g.shuffle('corp')
  })

const moveBottom = (g: Game, q: Piece) => {
  g.move(q, 'deck')
  g.corp.deck.push(g.corp.deck.shift()!)
}

export const iceCards: Record<string, Definition> = {
  ansel_2_0: {
    iceBreakCost: -2,
    subs: [
      trash(),
      function* (g, p) {
        return yield* ansel20SubsTarget({ g, p })
      },
      installFrom(true),
      end,
    ],
  },
  reverb: { cost: (g, p) => -defenses(g).filter((q) => q !== p && !q.rezzed).length, subs: [end, end] },
  sleipnir: { subs: [mayDraw(), shuffleCard, end] },
  vertigo: {
    demandsRunnerClicks: () => true,
    when: { passIce: (g, p, t) => p === t },

    on: {
      passIce: oncePass(function* (g, p) {
        if (g.runner.clicks === 0 && g.run) {
          if (!g.run.accessLock) g.log(L.source(p.card.title, L.msg('No clicks left. Runner can’t steal or trash Corp cards this run.')))
          yield* lockAccess(g, p)
        }
      }),
    },
    subs: [click],
  },
  ezam: {
    abilities: (g, p, side, phase) =>
      side === 'corp' && phase === 'action' && g.corp.clicks && defenses(g).length > 1
        ? [
            {
              kind: 'ability',
              card: p.uid,
              ...labeled(msg('Spend 1 click to swap Ezam with another ice')), pickVerb: 'Swap',
              singleClick: true,
              exec: function* () {
                return yield* ezamAbilitiesExecTarget({ g, p })
              },
            },
          ]
        : [],
    subs: [
      function* (g, p) {
        const q = g.corp.deck[0]
        if (!q) return
        g.log(L.event(L.text('Top of {server}', { server: L.msg('R&D') }), L.card(q.card.title)), 'corp')
        return yield* ezamSubsConfirm({ g, q })
      },
      upAll(1),
    ],
  },
  knowledge_seeker: {
    when: { encounterEnd: (g, p, t) => p === t },

    on: {
      encounterEnd: oncePass(function* (g, p) {
        if (p.counters.virus >= 3) {
          return yield* follow(purge(g, p), knowledgeSeekerOnEncounterEndAfterPurge, { g, p })
        }
      }),
    },
    subs: [
      function* (g, p) {
        counter(p, 'virus', 1)
      },
      function* (g, p) {
        const options = g.corp.deck.slice(0, 4)
        g.log(L.event(L.text('Top of {server}', { server: L.msg('R&D') }), L.list(options.map((q) => q.card.title))), 'corp')
        return yield* follow(arrangeRD(g, 'corp', options, p), knowledgeSeekerSubsAfterArrangeRdOrder, { g })
      },
      end,
    ],
  },
  lionsmane: {
    subs: [
      net(2),
      payOr(3, 'net2'),
      risk({ damage: 2 }, function* (g, p) {
        return yield* lionsmaneSubsConfirm({ g, p })
      }),
    ],
  },
  vicsek: {
    subs: [
      risk({ damagePerTag: true, tag: true }, function* (g, p) {
        const x = g.runner.tags
        if (x) {
          return yield* follow(g.damage(x, 'net', p), vicsekSubsAfterDamage, { g, x })
        }
      }),
      chain('vicsek', tag(), selfTrash),
    ],
  },
  grubber: {
    rez: orderAs((_g, p) => central(p.server) ? undefined : 'noTargets', function* (g, p) {
      if (central(p.server)) yield* g.badPublicity(1)
    }),
    subs: [payEnd(3), payEnd(3)],
  },
  lethe: {
    when: { bypass: (g, p, t) => p === t, fullBreak: (g, p) => g.run?.ice === p },
    on: { bypass: tag(), fullBreak: tag() },
    subs: [
      function* (g, p) {
        return yield* letheSubsTarget({ g, p })
      },
      bounce,
    ],
  },
  paywall: { encounter: loss(1), subs: [payEnd(1)] },
  event_horizon: {
    smartStop: corpTiming.endRunWindow,

    abilities: (g, p, side) =>
      side === 'corp' && attacked(g, p)
        ? [
            {
              kind: 'ability',
              ...labeled(msg('Trash Event Horizon to end the run')),
              card: p.uid,
              exec: function* () {
                return yield* follow(g.trash(p), eventHorizonAbilitiesExecAfterTrash, { g })
              },
            },
          ]
        : [],
    subs: [payOr(3, 'trashProgram'), payEnd(3)],
  },
  flywheel: { subs: [gainDraw, gainDraw] },
  tocsin: { ...expend('tocsin', searchIce), subs: [loss(2), end, end] },
}

const vantagePointIceShuffleCardTarget = ask('vantage_point-ice', 'shuffle-card-target',
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Shuffle a card into R&D'),
    [...g.corp.hand, ...g.corp.discard],
    true,
    p,
    { purpose: 'recycle' },
  ),
  function* ({ g }, q): Flow {
    if (q) {
      g.move(q, 'deck')
      g.shuffle('corp')
    }
  })

const ansel20SubsTarget = ask('ansel_2_0', 'subs-target',
  ({ g, p }: CardContext) => g.pick('corp', msg('Remove a card in the heap from the game'), g.runner.discard, false, p),
  function* ({ g }, t): Flow {
    if (t) yield* expel(g, t)
  })

const ezamAbilitiesExecTarget = ask('ezam', 'abilities-exec-target',
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Swap with which ice?'),
    defenses(g).filter((t) => t !== p),
    false,
    p,
  ),
  function* ({ g, p }, q): Flow {
    if (q) {
      g.spendClicks('corp', 1, p)
      swapIce(g, p, q, 'corp')
    }
  })

const ezamSubsConfirm = ask('ezam', 'subs-confirm',
  ({ g, q }: { g: Game; q: Piece }) => g.yes('corp', msg('Put {0} on the bottom of R&D?', cardName(q.card.title)), q),
  function* ({ g, q }, answer): Flow {
    if (answer) moveBottom(g, q)
  })

const knowledgeSeekerOnEncounterEndAfterPurge = after('knowledge_seeker', 'on-encounter-end-after-purge',
  function* ({ g, p }: CardContext): Flow {
    p.rezzed = false
    g.log(L.corp(L.text('Corp derezzes {card}', { card: L.card('Knowledge Seeker') })))
    yield* g.emit('derez', p)
  })

const knowledgeSeekerSubsAfterArrangeRdOrder = after('knowledge_seeker', 'subs-after-arrange-rd-order',
  function* ({ g }: { g: Game }, order: Piece[]): Flow {
    for (const q of order.reverse()) g.move(q, 'deck')
  })

const lionsmaneSubsConfirm = ask('lionsmane', 'subs-confirm',
  ({ g, p }: CardContext) => g.yes('runner', msg('Jack out to avoid 2 net damage?'), p, 'jackOut'),
  function* ({ g, p }, answer): Flow {
    if (answer) yield* g.jackOut()
    else yield* g.damage(2, 'net', p)
  })

const vicsekSubsAfterDamage = after('vicsek', 'subs-after-damage',
  function* ({ g, x }: { g: Game; x: number }): Flow {
    yield* g.tag(x)
  })

const letheSubsTarget = ask('lethe', 'subs-target',
  ({ g, p }: CardContext) => g.pick('corp', msg('Move a card from Archives to R&D'), g.corp.discard, true, p),
  function* ({ g, p }, q): Flow {
    if (q) {
      return yield* letheSubsChoice({ g, p, q })
    }
  })

const eventHorizonAbilitiesExecAfterTrash = after('event_horizon', 'abilities-exec-after-trash',
  function* ({ g }: { g: Game }): Flow {
    g.endRun()
  })

const letheSubsChoice = ask('lethe', 'subs-choice',
  ({ g, p }: { g: Game; p: Piece; q: Piece }) => g.choose(
    'corp',
    msg('Where in R&D?'),
    [
      { value: 'top', ...labeled(msg('Top')) },
      { value: 'bottom', ...labeled(msg('Bottom')) },
    ],
    p,
  ),
  function* ({ g, q }, answer): Flow {
    if (answer === 0) g.move(q, 'deck')
    else moveBottom(g, q)
  })
