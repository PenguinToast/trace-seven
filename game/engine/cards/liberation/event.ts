import type { Definition } from '../../api.ts'
import { choosePrints, duringRun, orderAs } from '../../api.ts'
import {
  C,
  R,
  agenda,
  bottom,
  centralSite,
  counter,
  draw,
  freeRun,
  gain,
  hasTag,
  hwProg,
  install,
  modes,
  prog,
  rehostTrojan,
  remote,
  remove,
  reveal,
  run,
  runAt,
  sample,
  search,
  select,
  site,
  threat,
  trashHand,
} from '../shared/events.ts'

export const eventCards: Record<string, Definition> = {
  strike_fund: {
    when: { selfTrash: (_g, p) => !!p.marks.trashedFromHandOrDeck },
    play: gain(R, 4),
    trash: trashHand(gain(R, 2)),
  },
  the_price: {
    play: function* (g, p) {
      const set = g.runner.deck.slice(0, 4)
      yield* g.trashMany(set, R)
      yield* install(
        g,
        R,
        set.filter((t) => t.zone === 'discard'),
        3,
        true,
        undefined,
        p,
      )
    },
  },
  chrysopoeian_skimming: {
    play: function* (g) {
      const q = yield* g.pick(C, 'Reveal an agenda?', g.corp.hand.filter(agenda), true)
      if (q) {
        g.revealCards(C, [q])
        g.runner.clicks++
        yield* g.draw(R, 1)
      } else
        g.log(
          'Top of R&D · ' +
            g.corp.deck
              .slice(0, 3)
              .map((c) => c.card.title)
              .join(', '),
          R,
        )
    },
  },
  s_dobrado: {
    play: function* (g, p) {
      yield* run(g, p, centralSite)
    },
    on: {
      encounter: function* (g, p) {
        p.marks.encounters = (p.marks.encounters || 0) + 1
        if (p.marks.encounters === 1) g.run!.flags.bypass = 1
        if (
          p.marks.encounters === 2 &&
          threat(g) >= 4 &&
          g.runner.clicks &&
          (yield* g.yes(R, 'Spend 1 click to bypass?', p))
        ) {
          g.runner.clicks--
          g.run!.flags.bypass = 1
        }
      },
    },
  },
  joy_ride: {
    when: { success: (g) => g.run?.server === 'rd' },
    play: runAt('rd'),
    on: { success: orderAs('runnerDraw', draw(R, 5)) },
  },
  bahia_bands: {
    creditFor: (_g, _p, k) => k === 'trash',
    play: freeRun,
    on: {
      success: function* (g, p) {
        yield* modes(g, p, 2, {
          'draw-2-cards': { label: 'Draw 2 cards', effect: draw(R, 2) },
          'install-at-a-1-credit-discount': {
            label: 'Install at a 1-credit discount',
            effect: function* (g) {
              yield* install(g, R, g.runner.hand, 1, false)
            },
          },
          'remove-1-tag': {
            label: 'Remove 1 tag',
            effect: function* (g, p) {
              yield* g.removeTags(1, p)
            },
          },
          'get-4-credits-for-trashing': {
            label: 'Get 4 credits for trashing',
            effect: function* (g, p) {
              g.store(p, 4)
            },
          },
        })
      },
    },
  },
  eye_for_an_eye: {
    when: { success: (g) => g.run?.server === 'hq' },
    canPlay: (g) => !hasTag(g),
    play: runAt('hq'),
    on: {
      success: function* (g) {
        yield* g.tag(1)
        if (g.run?.server === 'hq') g.run.extra++
      },
    },
    accessAbilities: (g, p, t) =>
      g.runner.hand.length > g.mod('trashGrip', t)
        ? [
            {
              kind: 'choice',
              label: 'Trash a card from your grip to trash this card',
              exec: function* () {
                const q = yield* g.pick(R, 'Trash from the grip', g.runner.hand, false, undefined, { purpose: 'trash' })
                if (q) {
                  yield* g.trash(q)
                  yield* g.trash(t, true)
                }
              },
            },
          ]
        : [],
  },
  privileged_access: {
    canPlay: (g) => !hasTag(g),
    play: runAt('archives'),
    when: { tag: (_g, p, source) => p === source },
    on: {
      replaceBreach: function* (g, p) {
        if (g.run?.server !== 'archives') return
        g.run.flags.noBreach = 1
        yield* g.tag(1, false, p)
      },
      tag: function* (g, p) {
        const options = {
          'install-a-resource': {
            label: 'Install a resource',
            effect: function* () {
              yield* install(
                g,
                R,
                g.runner.discard.filter((q) => q.card.type === 'resource'),
                2,
              )
            },
          },
          'install-a-program': {
            label: 'Install a program',
            effect: function* () {
              yield* install(g, R, g.runner.discard.filter(prog))
            },
          },
        }
        if (threat(g) >= 3) yield* modes(g, p, 2, options)
        else yield* options['install-a-resource'].effect()
      },
    },
  },
  meeting_of_minds: {
    play: function* (g, p) {
      const sub = (yield* g.choose(
        R,
        'Choose a subtype',
        [
          { value: 'connection', label: 'Connection' },
          { value: 'virtual', label: 'Virtual' },
        ],
        p,
      ))
        ? 'virtual'
        : 'connection'
      if (yield* g.yes(R, 'Search your stack?', p))
        yield* search(g, R, (q) => q.card.type === 'resource' && g.subtype(q, sub))
      const list = yield* select(
        g,
        R,
        'Reveal cards for credits',
        g.runner.hand.filter((q) => g.subtype(q, sub)),
        g.runner.hand.length,
      )
      reveal(g, list)
      g.gain(R, list.length)
    },
  },
  window_of_opportunity: {
    play: function* (g, p) {
      yield* install(g, R, g.runner.hand.filter(hwProg))
      yield* run(g, p)
    },
    on: {
      runStart: function* (g, p) {
        const q = yield* g.pick(R, 'Derez protecting ice', site(g)?.ice.filter((t) => t.rezzed) ?? [])
        if (q) {
          p.marks[q.uid] = 1
          q.rezzed = false
          yield* g.emit('derez', q)
        }
      },
      runEnd: function* (g, p) {
        const q = g.installed(C).find((t) => p.marks[t.uid] && !t.rezzed)
        if (q && (yield* g.yes(C, 'Rez ' + q.card.title + ' for free?', p))) yield* g.rez(q, Infinity)
      },
    },
  },
  burner: {
    play: runAt('hq'),
    on: {
      replaceBreach: function* (g) {
        if (g.run?.server !== 'hq') return
        g.run.flags.noBreach = 1
        const list = sample(g, g.corp.hand, 3)
        reveal(g, list)
        for (let i = 0; i < 2 && list.length; i++) {
          const idx = yield* choosePrints(R, 'Put a revealed card in R&D', list)
          const q = list.splice(idx, 1)[0]
          if (
            yield* g.choose(R, 'Place in R&D', [
              { value: 'top', label: 'Top' },
              { value: 'bottom', label: 'Bottom' },
            ])
          )
            bottom(g, q)
          else g.move(q, 'deck')
        }
      },
    },
  },
  spree: {
    smartStop: ({ game: g, window }) => {
      const ice = g.run?.ice
      return (
        window === 'approach-ice' &&
        !!ice &&
        g.rig.some(
          (p) =>
            g.subtype(p, 'trojan') &&
            p.host !== ice &&
            (ice.rezzed || p.id === 'saci' || p.id === 'pichacao'),
        )
      )
    },

    play: function* (g, p) {
      counter(p, 3, 'power')
      yield* run(g, p)
    },
    abilities: (g, p, s) =>
      s === R && p.counters.power > 0 && site(g)?.ice.length && g.rig.some((t) => g.subtype(t, 'trojan'))
        ? [
            {
              kind: 'ability',
              label: 'Move an installed trojan',
              exec: function* () {
                const q = yield* g.pick(
                  R,
                  'Choose a trojan',
                  g.rig.filter((t) => g.subtype(t, 'trojan')),
                )
                if (q) {
                  counter(p, -1, 'power')
                  const host = yield* g.pick(R, 'Host on ice', site(g)!.ice)
                  if (host) rehostTrojan(q, host)
                }
              },
            },
          ]
        : [],
  },
  trick_shot: {
    creditFor: duringRun,
    play: function* (g, p) {
      g.store(p, 4)
      yield* g.makeRun('rd', p)
    },
    when: { runEnd: (g, p) => g.run?.source === p && !p.marks.again && g.servers.some(remote) },
    on: {
      runEnd: function* (g, p) {
        if (yield* g.yes(R, 'Run a remote server?', p)) {
          p.marks.again = 1
          yield* run(g, p, remote)
        }
      },
      success: orderAs((g, p) => !p.marks.again && g.run!.server === 'rd' ? 'fixed' : 'noTargets', function* (g, p) {
        if (!p.marks.again && g.run!.server === 'rd') {
          g.store(p, 2)
          g.run!.extra++
        }
      }),
    },
  },
  ashen_epilogue: {
    play: function* (g, p) {
      for (const q of [...g.runner.hand, ...g.runner.discard]) g.move(q, 'deck')
      g.shuffle(R)
      for (const q of g.runner.deck.slice(0, 5)) remove(g, q)
      yield* g.draw(R, 5)
      remove(g, p)
    },
  },
}
