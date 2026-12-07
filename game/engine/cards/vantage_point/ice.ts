import * as L from '../../logMessages.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { risk } from '../../encounterData.ts'
import { orderAs, type Definition, type Effect, type Game, type Piece } from '../../api.ts'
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
  const q = yield* g.pick(
    'corp',
    msg('Shuffle a card into R&D'),
    [...g.corp.hand, ...g.corp.discard],
    true,
    p,
    { purpose: 'recycle' },
  )
  if (q) {
    g.move(q, 'deck')
    g.shuffle('corp')
  }
}

const gainDraw = chain(gain(1), mayDraw())

const searchIce: Effect = function* (g, p) {
  for (const subtype of ['barrier', 'sentry']) {
    const q = yield* g.pick(
      'corp',
      msg('Search R&D for a {0}', msg(subtype)),
      g.corp.deck.filter((t) => is(t, subtype)),
      true,
      p,
      { declineLabel: msg('Skip {0}', msg(subtype)), verb: 'Reveal' },
    )
    if (q) {
      g.revealCards('corp', [q])
      g.move(q, 'hand')
    }
  }
  g.shuffle('corp')
}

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
        const t = yield* g.pick('corp', msg('Remove a card in the heap from the game'), g.runner.discard, false, p)
        if (t) yield* expel(g, t)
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
                const q = yield* g.pick(
                  'corp',
                  msg('Swap with which ice?'),
                  defenses(g).filter((t) => t !== p),
                  false,
                  p,
                )
                if (q) {
                  g.spendClicks('corp', 1, p)
                  swapIce(g, p, q, 'corp')
                }
              },
            },
          ]
        : [],
    subs: [
      function* (g, p) {
        const q = g.corp.deck[0]
        if (!q) return
        g.log(L.event(L.text('Top of {server}', { server: L.msg('R&D') }), L.card(q.card.title)), 'corp')
        if (yield* g.yes('corp', msg('Put {0} on the bottom of R&D?', cardName(q.card.title)), q)) moveBottom(g, q)
      },
      upAll(1),
    ],
  },
  knowledge_seeker: {
    when: { encounterEnd: (g, p, t) => p === t },

    on: {
      encounterEnd: oncePass(function* (g, p) {
        if (p.counters.virus >= 3) {
          yield* purge(g, p)
          p.rezzed = false
          g.log(L.corp(L.text('Corp derezzes {card}', { card: L.card('Knowledge Seeker') })))
          yield* g.emit('derez', p)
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
        const order = yield* arrangeRD(g, 'corp', options, p)
        for (const q of order.reverse()) g.move(q, 'deck')
      },
      end,
    ],
  },
  lionsmane: {
    subs: [
      net(2),
      payOr(3, 'Suffer 2 net damage', net(2)),
      risk({ damage: 2 }, function* (g, p) {
        if (yield* g.yes('runner', msg('Jack out to avoid 2 net damage?'), p, 'jackOut')) yield* g.jackOut()
        else yield* g.damage(2, 'net', p)
      }),
    ],
  },
  vicsek: {
    subs: [
      risk({ damagePerTag: true, tag: true }, function* (g, p) {
        const x = g.runner.tags
        if (x) {
          yield* g.damage(x, 'net', p)
          yield* g.tag(x)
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
        const q = yield* g.pick('corp', msg('Move a card from Archives to R&D'), g.corp.discard, true, p)
        if (q) {
          if (
            (yield* g.choose(
              'corp',
              msg('Where in R&D?'),
              [
                { value: 'top', ...labeled(msg('Top')) },
                { value: 'bottom', ...labeled(msg('Bottom')) },
              ],
              p,
            )) === 0
          )
            g.move(q, 'deck')
          else moveBottom(g, q)
        }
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
                yield* g.trash(p)
                g.endRun()
              },
            },
          ]
        : [],
    subs: [payOr(3, 'Let the Corp trash a program', trash('program')), payEnd(3)],
  },
  flywheel: { subs: [gainDraw, gainDraw] },
  tocsin: { ...expend(searchIce), subs: [loss(2), end, end] },
}
