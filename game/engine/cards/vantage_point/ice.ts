import { after, follow } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { risk } from '../../encounterData.ts'
import { orderAs } from '../../api.ts'
import type { Definition, Effect, Flow, Game, Piece } from '../../api.ts'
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
  return yield* follow(g.pick(
    'corp',
    msg('Shuffle a card into R&D'),
    [...g.corp.hand, ...g.corp.discard],
    true,
    p,
    { purpose: 'recycle' },
  ), vantagePointIceShuffleCardAfterPick, { g })
}

const gainDraw = chain(gain(1), mayDraw())

type Tocsin = { g: Game; p: Piece; subtype: 'barrier' | 'sentry' }
const searchIce: Effect = (g, p) => searchSubtype({ g, p, subtype: 'barrier' })

function* searchSubtype(data: Tocsin): Flow {
  const { g, p, subtype } = data
  const pick = g.pick(
    'corp',
    msg('Search R&D for a {0}', msg(subtype)),
    g.corp.deck.filter((t) => is(t, subtype)),
    true,
    p,
    { declineLabel: msg('Skip {0}', msg(subtype)), verb: 'Reveal' },
  )
  return yield* follow(pick, tocsinSelected, data)
}

const tocsinSelected = after('tocsin', 'selected-ice', function* ({ g, p, subtype }: Tocsin, q?: Piece): Flow {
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
        return yield* follow(g.pick('corp', msg('Remove a card in the heap from the game'), g.runner.discard, false, p), ansel20SubsAfterPick, { g })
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
                return yield* follow(g.pick(
                  'corp',
                  msg('Swap with which ice?'),
                  defenses(g).filter((t) => t !== p),
                  false,
                  p,
                ), ezamAbilitiesExecAfterPick, { g, p })
              },
            },
          ]
        : [],
    subs: [
      function* (g, p) {
        const q = g.corp.deck[0]
        if (!q) return
        g.log(L.event(L.text('Top of {server}', { server: L.msg('R&D') }), L.card(q.card.title)), 'corp')
        return yield* follow(g.yes('corp', msg('Put {0} on the bottom of R&D?', cardName(q.card.title)), q), ezamSubsAfterYes, { g, q })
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
      payOr(3, 'Suffer 2 net damage', net(2)),
      risk({ damage: 2 }, function* (g, p) {
        return yield* follow(g.yes('runner', msg('Jack out to avoid 2 net damage?'), p, 'jackOut'), lionsmaneSubsAfterYes, { g, p })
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
      chain(tag(), selfTrash),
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
        return yield* follow(g.pick('corp', msg('Move a card from Archives to R&D'), g.corp.discard, true, p), letheSubsAfterPick, { g, p })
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
    subs: [payOr(3, 'Let the Corp trash a program', trash('program')), payEnd(3)],
  },
  flywheel: { subs: [gainDraw, gainDraw] },
  tocsin: { ...expend(searchIce), subs: [loss(2), end, end] },
}

const vantagePointIceShuffleCardAfterPick = after('vantage_point-ice', 'shuffle-card-after-pick',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) {
      g.move(q, 'deck')
      g.shuffle('corp')
    }
  })

const ansel20SubsAfterPick = after('ansel_2_0', 'subs-after-pick',
  function* ({ g }: { g: Game }, t: Piece | undefined): Flow {
    if (t) yield* expel(g, t)
  })

const ezamAbilitiesExecAfterPick = after('ezam', 'abilities-exec-after-pick',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) {
      g.spendClicks('corp', 1, p)
      swapIce(g, p, q, 'corp')
    }
  })

const ezamSubsAfterYes = after('ezam', 'subs-after-yes',
  function* ({ g, q }: { g: Game; q: Piece }, answer: boolean): Flow {
    if (answer) moveBottom(g, q)
  })

const knowledgeSeekerOnEncounterEndAfterPurge = after('knowledge_seeker', 'on-encounter-end-after-purge',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    p.rezzed = false
    g.log(L.corp(L.text('Corp derezzes {card}', { card: L.card('Knowledge Seeker') })))
    yield* g.emit('derez', p)
  })

const knowledgeSeekerSubsAfterArrangeRdOrder = after('knowledge_seeker', 'subs-after-arrange-rd-order',
  function* ({ g }: { g: Game }, order: Piece[]): Flow {
    for (const q of order.reverse()) g.move(q, 'deck')
  })

const lionsmaneSubsAfterYes = after('lionsmane', 'subs-after-yes',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) yield* g.jackOut()
    else yield* g.damage(2, 'net', p)
  })

const vicsekSubsAfterDamage = after('vicsek', 'subs-after-damage',
  function* ({ g, x }: { g: Game; x: number }): Flow {
    yield* g.tag(x)
  })

const letheSubsAfterPick = after('lethe', 'subs-after-pick',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) {
      return yield* follow(g.choose(
          'corp',
          msg('Where in R&D?'),
          [
            { value: 'top', ...labeled(msg('Top')) },
            { value: 'bottom', ...labeled(msg('Bottom')) },
          ],
          p,
        ), letheSubsAfterChoose, { g, q })
    }
  })

const eventHorizonAbilitiesExecAfterTrash = after('event_horizon', 'abilities-exec-after-trash',
  function* ({ g }: { g: Game }): Flow {
    g.endRun()
  })

const letheSubsAfterChoose = after('lethe', 'subs-after-choose',
  function* ({ g, q }: { g: Game; q: Piece }, answer: number): Flow {
    if (answer === 0) g.move(q, 'deck')
    else moveBottom(g, q)
  })
