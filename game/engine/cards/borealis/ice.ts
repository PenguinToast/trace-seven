import type { Definition, Game, Piece, Value } from '../../api.ts'
import {
  adv,
  advanceable,
  attacked,
  chain,
  click,
  core,
  counter,
  defenses,
  eSubs,
  eligible,
  end,
  gain,
  is,
  loss,
  mayDraw,
  net,
  selfTrash,
  spendOr,
  tag,
  trash,
  trashHandFor,
  when,
} from '../shared/ice.ts'

const harmonic = (g: Game) => defenses(g).filter((q) => q.rezzed && g.subtype(q, 'harmonic'))

const oneLeft = (g: Game) => Math.max(0, 1 - (g.run?.subs.filter((s) => s.broken).length ?? 0))

const oneBreakIf =
  (test: (g: Game, p: Piece) => boolean): Value =>
  (g, p) =>
    test(g, p) ? oneLeft(g) : Infinity

export const iceCards: Record<string, Definition> = {
  echo: {
    printedSubs: [],

    on: {
      rez: function* (g, p, t) {
        if (is(t, 'harmonic')) counter(p, 'power', 1)
      },
    },
    subs: (g, p) => eSubs(p.counters.power ?? 0),
  },
  hakarl_1_0: {
    iceBreakCost: -1,
    rez: when(attacked, function* (g, p) {
      const q = yield* g.pick(
        'corp',
        'Derez a card to prevent bioroid click breaks',
        g.installed('corp').filter((t) => t !== p && t.rezzed),
        true,
        p,
      )
      if (q) {
        q.rezzed = false
        g.flags.noBioroid = 1
        yield* g.emit('derez', q)
      }
    }),
    subs: [core(), end],
  },
  wave: {
    rez: when(attacked, function* (g, p) {
      if (!(yield* g.yes('corp', 'Search R&D for ice?', p))) return
      const q = yield* g.pick(
        'corp',
        'Reveal ice and add it to HQ',
        g.corp.deck.filter((t) => is(t, 'ice')),
        true,
        p,
      )
      if (q) {
        g.revealCards('corp', [q])
        g.move(q, 'hand')
      }
      g.shuffle('corp')
    }),
    subs: [
      function* (g) {
        g.gain('corp', harmonic(g).length)
      },
    ],
  },
  anemone: {
    rez: when(attacked, trashHandFor('Trash a card from HQ to do 2 net damage', net(2))),
    subs: [net(1)],
  },
  bathynomus: { strength: (g, p) => (p.server === 'archives' ? 3 : 0), subs: [net(3)] },
  ivik: {
    cost: (g) => -defenses(g).filter((t) => t.rezzed && g.subtype(t, 'code gate')).length,
    subs: [net(2), end],
  },
  mestnichestvo: {
    advanceable: true,
    encounter: function* (g, p) {
      if (adv(p) && (yield* g.yes('corp', 'Remove 1 advancement to drain 3 credits?', p))) {
        counter(p, 'advancement', -1)
        yield* loss(3)(g, p)
      }
    },
    subs: [loss(3), end],
  },
  vasilisa: {
    encounter: function* (g, p) {
      if (g.money('corp') < 1) return
      const q = yield* g.pick(
        'corp',
        'Pay 1 credit to place an advancement counter',
        g.installed('corp').filter(advanceable),
        true,
        p,
      )
      if (q) {
        yield* g.fund('corp', 1)
        counter(q, 'advancement', 1)
      }
    },
    subs: [tag()],
  },
  envelopment: {
    printedSubs: () => [{ label: 'Trash this ice.', effect: selfTrash }],

    rez: function* (g, p) {
      counter(p, 'power', 4)
    },
    on: {
      turnStart: when(
        (g) => g.active === 'corp',
        function* (g, p) {
          counter(p, 'power', -1)
        },
      ),
    },
    subs: (g, p) => [...eSubs(p.counters.power ?? 0), { label: 'Trash this ice.', effect: selfTrash }],
  },
  maskirovka: { subs: [gain(2), end] },
  stavka: {
    rez: function* (g, p) {
      const q = yield* g.pick(
        'corp',
        'Trash another installed card for +5 strength this run',
        g.installed('corp').filter((t) => t !== p),
        true,
        p,
      )
      if (q) {
        yield* g.trash(q)
        if (g.run) g.run.flags[p.uid] = 5
      }
    },
    strength: (g, p) => g.run?.flags[p.uid] ?? 0,
    subs: [trash('program'), trash('program')],
  },
  bloop: {
    canRez: (g) => harmonic(g).length > 0,
    payRez: function* (g, p, cost) {
      const q = yield* g.pick('corp', 'Derez another harmonic ice', harmonic(g), false, p)
      if (q) {
        q.rezzed = false
        g.log('Corp derezzes ' + q.card.title)
        yield* g.emit('derez', q)
      }
      return cost
    },
    subs: [core(), trash('program'), trash('program')],
  },
  pulse: {
    rez: when(attacked, click),
    subs: [
      function* (g, p) {
        yield* loss(harmonic(g).length)(g, p)
      },
      spendOr('End the run', end),
    ],
  },
  hafrun: {
    rez: when(
      attacked,
      trashHandFor('Trash a card to disable a breaker during this run', function* (g, p) {
        const q = yield* g.pick(
          'corp',
          'Prevent this card from breaking subroutines',
          g.installed('runner'),
          false,
          p,
        )
        if (q) {
          g.flags['noBreak' + q.uid] = 1
          g.run!.flags['noBreak' + q.uid] = 1
        }
      }),
    ),
    on: {
      runEnd: function* (g) {
        for (const key of Object.keys(g.run!.flags)) if (key.startsWith('noBreak')) delete g.flags[key]
      },
    },
    subs: [end],
  },
  vampyronassa: {
    subs: [
      loss(2),
      gain(2),
      net(2),
      function* (g, p) {
        const n = yield* g.choose(
          'corp',
          'How many cards?',
          [
            { value: 'none', label: 'None' },
            { value: 'draw-1', label: 'Draw 1' },
            { value: 'draw-2', label: 'Draw 2' },
          ],
          p,
        )
        if (n) yield* g.draw('corp', n)
      },
    ],
  },
  klevetnik: {
    rez: when(attacked, function* (g, p) {
      const t = yield* g.pick(
        'corp',
        'Give the Runner 2 credits to blank a resource',
        eligible(g, 'resource'),
        true,
        p,
      )
      if (t) {
        g.gain('runner', 2)
        t.marks.muted = g.serial + (g.active === 'runner' ? 1 : 2)
        g.log(t.card.title + ' loses its abilities until the end of the next Corp turn')
      }
    }),
    subs: [end],
  },
  unsmiling_tsarevna: {
    rez: when(attacked, function* (g, p) {
      if (yield* g.yes('corp', 'Give the Runner 2 credits to limit them to breaking 1 subroutine?', p)) {
        g.gain('runner', 2)
        g.run!.flags[p.uid] = 1
      }
    }),
    maxBreak: oneBreakIf((g, p) => !!g.run?.flags[p.uid]),
    subs: [tag(), net(2), mayDraw(2)],
  },
  anvil: {
    encounter: function* (g, p) {
      const q = yield* g.pick(
        'corp',
        'Trash another installed card to stop the Runner breaking this ice',
        g.installed('corp').filter((t) => t !== p),
        true,
        p,
      )
      g.run!.boosts['lock:' + p.uid] = q ? 1 : 0
      if (q) yield* g.trash(q)
    },
    maxBreak: (g, p) => (g.run?.boosts['lock:' + p.uid] ? 0 : Infinity),
    subs: [
      chain(gain(1), loss(1)),
      function* (g, p) {
        const q = yield* g.pick('runner', 'Trash one installed card', g.installed('runner'), false, p)
        if (q) yield* g.trash(q)
      },
    ],
  },
}
