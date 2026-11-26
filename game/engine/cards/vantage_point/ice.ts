import { risk } from '../../encounterData.ts'
import { orderAs, type Definition, type Effect, type Game, type Piece } from '../../api.ts'
import { central } from '../../state.ts'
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
  is,
  loss,
  mayDraw,
  net,
  oncePass,
  payEnd,
  payOr,
  purge,
  selfTrash,
  tag,
  trash,
  upAll,
  when,
} from '../shared/ice.ts'

const shuffleCard: Effect = function* (g, p) {
  const q = yield* g.pick(
    'corp',
    'Shuffle a card into R&D',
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
      'Search R&D for a ' + subtype,
      g.corp.deck.filter((t) => is(t, subtype)),
      true,
      p,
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

const swap = (g: Game, p: Piece, q: Piece) => {
  const a = g.servers.find((s) => s.id === p.server)!,
    b = g.servers.find((s) => s.id === q.server)!
  const i = a.ice.indexOf(p),
    j = b.ice.indexOf(q)
  a.ice[i] = q
  b.ice[j] = p
  q.server = a.id
  p.server = b.id
}

export const iceCards: Record<string, Definition> = {
  ansel_2_0: {
    iceBreakCost: -2,
    subs: [
      trash(),
      function* (g, p) {
        const t = yield* g.pick('corp', 'Remove a card in the heap from the game', g.runner.discard, false, p)
        if (t) yield* expel(g, t)
      },
      installFrom(true),
      end,
    ],
  },
  reverb: { cost: (g, p) => -defenses(g).filter((q) => q !== p && !q.rezzed).length, subs: [end, end] },
  sleipnir: { subs: [mayDraw(), shuffleCard, end] },
  vertigo: {
    when: { passIce: (g, p, t) => p === t },

    on: {
      passIce: oncePass(function* (g) {
        if (g.runner.clicks === 0 && g.run) {
          g.run.flags.noSteal = 1
          g.run.flags.noTrash = 1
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
              label: 'Spend 1 click to swap Ezam with another ice',
              exec: function* () {
                const q = yield* g.pick(
                  'corp',
                  'Swap with which ice?',
                  defenses(g).filter((t) => t !== p),
                  false,
                  p,
                )
                if (q) {
                  g.corp.clicks--
                  swap(g, p, q)
                }
              },
            },
          ]
        : [],
    subs: [
      function* (g, p) {
        const q = g.corp.deck[0]
        if (!q) return
        g.log('Top of R&D · ' + q.card.title, 'corp')
        if (yield* g.yes('corp', 'Put ' + q.card.title + ' on the bottom of R&D?', q)) moveBottom(g, q)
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
          g.log('Corp derezzes Knowledge Seeker')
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
        g.log('Top of R&D · ' + options.map((q) => q.card.title).join(', '), 'corp')
        const order: Piece[] = []
        while (options.length > 1) {
          const t = (yield* g.pick(
            'corp',
            'Choose position ' + (order.length + 1) + ' from the top',
            options,
            false,
            p,
          ))!
          order.push(t)
          options.splice(options.indexOf(t), 1)
        }
        order.push(...options)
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
        if (yield* g.yes('runner', 'Jack out to avoid 2 net damage?', p, 'jackOut')) yield* g.jackOut()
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
    when: { bypass: (g, p, t) => p === t },

    on: { bypass: oncePass(tag()), fullBreak: when((g, p) => g.run?.ice === p, tag()) },
    subs: [
      function* (g, p) {
        const q = yield* g.pick('corp', 'Move a card from Archives to R&D', g.corp.discard, true, p)
        if (q) {
          if (
            (yield* g.choose(
              'corp',
              'Where in R&D?',
              [
                { value: 'top', label: 'Top' },
                { value: 'bottom', label: 'Bottom' },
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
              label: 'Trash Event Horizon to end the run',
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
