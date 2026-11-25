import type { Definition, Effect } from '../../api.ts'
import {
  adv,
  attacked,
  chain,
  click,
  core,
  counter,
  defenses,
  eSub,
  eSubs,
  eligible,
  end,
  expend,
  gain,
  is,
  loss,
  mayDraw,
  net,
  oncePass,
  payOr,
  spendOr,
  strengthAll,
  tag,
  threat,
  trash,
  trashHandFor,
  trashNonSpecialist,
  upAll,
  when,
} from '../shared/ice.ts'

const liability: Definition['additionalRezCost'] = function* (g, p) {
  if (
    g.runner.tags &&
    (yield* g.choose(
      'corp',
      p.card.title,
      [
        { value: 'publicity', label: 'Take 1 bad publicity' },
        { value: 'tag', label: 'Remove 1 tag' },
      ],
      p,
    )) === 1
  )
    return () => g.removeTags(1, p, 'to rez ice')
  return () => g.badPublicity(1)
}

const trashForEnd = trashHandFor('Trash a card from HQ to end the run', end)

const attini: Effect = function* (g, p) {
  if (threat(g) >= 3) {
    g.flags.noSpend = 1
    yield* g.damage(1, 'net', p)
    g.flags.noSpend = 0
  } else yield* payOr(2, 'Suffer 1 net damage', net(1))(g, p)
}

const sorocaban = (type: string): Effect =>
  function* (g, p) {
    if (g.run?.boosts['spent:' + p.uid]) return
    const q = yield* g.pick('corp', `Trash one installed ${type}`, eligible(g, type), false, p)
    if (q) {
      if (g.run) g.run.boosts['spent:' + p.uid] = 1
      yield* g.trash(q)
    }
  }

const iceTypes = ['barrier', 'sentry', 'code gate']

const multi = (t: string, fx: Effect) => when((g, p) => g.subtype(p, t), fx)

export const iceCards: Record<string, Definition> = {
  ablative_barrier: {
    rez: when(
      (g, p) => attacked(g, p) && threat(g) >= 3,
      function* (g, p) {
        const q = yield* g.pick(
          'corp',
          'Install a non-agenda card',
          [...g.corp.hand, ...g.corp.discard].filter((t) => !is(t, 'agenda') && g.canInstall(t)),
          true,
          p,
          { installDiscount: 0 },
        )
        if (!q) return
        const sites = g.destinations(q).filter((s) => s.id !== p.server)
        if (sites.length) yield* g.install(q, yield* g.installDestination(q, 'Choose another server', sites))
      },
    ),
    subs: [end],
  },
  jaguarundi: {
    encounter: when((g) => threat(g) >= 4, spendOr('Take 1 tag', tag())),
    subs: [tag(), when((g) => g.runner.tags > 0, core())],
  },
  m_i_c: {
    smartStop: ({ game, window }) => {
      // Demand a click after the Runner spends on a break and before other subs resolve.
      return (
        window === 'approach-server' || (window === 'encounter-ice' && !!game.run?.subs.some((s) => s.broken))
      )
    },

    abilities: (g, p, side) =>
      side === 'corp' && attacked(g, p)
        ? [
            {
              kind: 'ability',
              card: p.uid,
              label: 'Trash M.I.C. to demand a click',
              exec: function* () {
                yield* g.trash(p)
                yield* spendOr('End the run', end)(g, p)
              },
            },
          ]
        : [],
    subs: [click, click, end],
  },
  attini: { subs: [attini, attini, attini] },
  phoneutria: {
    when: { passIce: (g, p, t) => p === t },

    on: { passIce: oncePass(when((g) => g.runner.hand.length >= 4, tag())) },
    subs: [net(1), net(1)],
  },
  tatu_bola: {
    when: { passIce: (g, p, t) => p === t },

    on: {
      passIce: oncePass(function* (g, p) {
        const q = yield* g.pick(
          'corp',
          'Swap this ice with one from HQ to gain 4 credits',
          g.corp.hand.filter((t) => is(t, 'ice')),
          true,
          p,
        )
        if (!q) return
        const s = g.servers.find((s) => s.id === p.server)!
        const pos = s.ice.indexOf(p)
        for (const t of g.hosted(p)) yield* g.trash(t)
        g.move(p, 'hand')
        // The swap skips install costs and trashing, but meets install triggers.
        g.move(q, 'hand')
        g.corp.hand.splice(g.corp.hand.indexOf(q), 1)
        q.zone = 'installed'
        q.server = s.id
        q.installed = g.serial
        s.ice.splice(pos, 0, q)
        g.flags.installedHQ = 1
        g.flags['install:ice'] = (g.flags['install:ice'] || 0) + 1
        g.log('Corp swaps Tatu-Bola with ice from HQ')
        yield* g.emit('install', q)
        g.gain('corp', 4)
      }),
    },
    subs: [end],
  },
  starlit_knight: {
    printedSubs: () => [
      { label: 'Give the Runner 1 tag.', effect: tag() },
      { label: 'Give the Runner 1 tag.', effect: tag() },
    ],

    encounter: function* (g, p) {
      if (threat(g) < 4) return
      const r = g.run!
      r.flags[p.uid] = (r.flags[p.uid] ?? 0) + g.runner.tags
      for (let i = 0; i < g.runner.tags; i++) r.subs.push({ ...eSub, broken: false, fired: false })
    },
    subs: (g, p) => [
      { label: 'Give the Runner 1 tag.', effect: tag() },
      { label: 'Give the Runner 1 tag.', effect: tag() },
      ...eSubs(g.run?.flags[p.uid] ?? 0),
    ],
  },
  virtual_service_agent: {
    when: { passIce: (g, p, t) => p === t },

    on: {
      passIce: oncePass(function* (g, p) {
        if (g.run?.ice === p && g.run.subs.length && !is(g.run.subs.find((s) => s.native)?.by, 'decoder'))
          yield* g.tag(1)
      }),
    },
    subs: [loss(1)],
  },
  tree_line: {
    ...expend(function* (g, p) {
      const q = yield* g.pick('corp', 'Place 3 advancements on ice', defenses(g), false, p)
      if (q) counter(q, 'advancement', 3)
    }),
    advanceable: true,
    strength: (g, p) => adv(p),
    subs: [chain(gain(1), end)],
  },
  valentao: {
    additionalRezCost: liability,
    subs: [gain(2), loss(2), when((g) => g.corp.credits > g.runner.credits, end)],
  },
  lycian_multi_munition: {
    rez: function* (g, p) {
      const sets = Array.from({ length: 7 }, (_, i) => iceTypes.filter((_, j) => (1 + i) & (1 << j)))
      const types =
        sets[
          yield* g.choose(
            'corp',
            'Choose ice subtypes',
            sets.map((t) => ({ value: [...t].sort().join('/'), label: t.join(' + ') })),
            p,
          )
        ]
      g.log(p.card.title + ' gains ' + types.join(', '))
      for (const name of iceTypes) p.marks['gained:' + name] = Number(types.includes(name))
    },
    on: {
      turnEnd: function* (g, p) {
        p.rezzed = false
        yield* g.emit('derez', p)
      },
    },
    subs: [
      multi('code gate', chain(click, loss(1))),
      multi('sentry', trash('program')),
      multi('barrier', chain(gain(1), end)),
    ],
  },
  sorocaban_blade: { subs: ['resource', 'hardware', 'program'].map(sorocaban) },
  boto: { strength: (g) => (threat(g) >= 4 ? 2 : 0), subs: [net(2), trashForEnd, trashForEnd] },
  cloud_eater: {
    when: { encounterEnd: (g, p, t) => p === t },

    rez: function* (g, p) {
      p.marks.rez = g.serial
    },
    on: {
      encounterEnd: oncePass(function* (g, p) {
        if (p.marks.rez !== g.serial) return
        const n = yield* g.choose(
          'runner',
          p.card.title,
          [
            { value: 'trash', label: 'Let the Corp trash a card' },
            { value: 'tags', label: 'Take 2 tags' },
            { value: 'net', label: 'Suffer 3 net damage' },
          ],
          p,
        )
        yield* [trash(), tag(2), net(3)][n](g, p)
      }),
    },
    subs: [trash(), tag(2), net(3)],
  },
  tributary: {
    mod: { strength: strengthAll },
    when: { runStart: (g, p) => g.flags.runs === 1 },
    on: {
      runStart: function* (g, p) {
        const r = g.run!
        if (!(yield* g.yes('corp', 'Move Tributary to protect the attacked server?', p))) return
        const a = g.servers.find((s) => s.id === p.server)!,
          b = g.servers.find((s) => s.id === r.server)!
        a.ice.splice(a.ice.indexOf(p), 1)
        b.ice.push(p)
        p.server = b.id
        r.position = b.ice.length
      },
    },
    subs: [
      chain(mayDraw(), function* (g, p) {
        const q = yield* g.pick(
          'corp',
          'Install ice protecting another server',
          g.corp.hand.filter((t) => is(t, 'ice')),
          true,
          p,
          { installDiscount: Infinity },
        )
        if (!q) return
        const sites = g.destinations(q).filter((s) => s.id !== p.server)
        if (sites.length)
          yield* g.install(
            q,
            yield* g.installDestination(q, 'Choose another server', sites, Infinity),
            Infinity,
          )
      }),
      upAll(2),
    ],
  },
  capacitor: {
    strength: (g) => (g.runner.tags ? 2 : 0),
    subs: [
      function* (g) {
        g.gain('corp', g.runner.tags)
      },
      end,
    ],
  },
  piranhas: {
    additionalRezCost: liability,
    subs: [mayDraw(), net(1), when((g) => g.corp.hand.length > g.runner.hand.length, end)],
  },
  seraph: {
    encounter: function* (g, p) {
      const n = yield* g.choose(
        'runner',
        p.card.title,
        [
          { value: 'credits', label: 'Lose 3 credits' },
          { value: 'net', label: 'Suffer 2 net damage' },
          { value: 'tag', label: 'Take 1 tag' },
        ],
        p,
      )
      yield* [loss(3), net(2), tag()][n](g, p)
    },
    subs: [loss(3), net(2), tag()],
  },
  descent: {
    ...expend(function* (g, p) {
      yield* g.draw('corp', 1)
      let moved = false
      for (let i = 0; i < 2; i++) {
        const q = yield* g.pick(
          'corp',
          'Reveal an agenda to shuffle into R&D',
          [...g.corp.hand, ...g.corp.discard].filter((t) => is(t, 'agenda')),
          true,
          p,
        )
        if (!q) break
        g.revealCards('corp', [q])
        g.move(q, 'deck')
        moved = true
      }
      if (moved) g.shuffle('corp')
    }),
    on: {
      turnStart: function* (g, p) {
        if (g.active === 'corp' && (yield* g.yes('corp', 'Add Descent to HQ?', p))) {
          for (const t of g.hosted(p)) yield* g.trash(t)
          g.move(p, 'hand')
        }
      },
    },
    subs: [end],
  },
  hammer: {
    maxPrintedBreak: (g, p, t) =>
      is(t, 'killer')
        ? Infinity
        : 1 + g.run!.subs.filter((s) => s.native && s.broken && is(s.by, 'killer')).length,
    subs: [tag(), trash('', false, (q) => is(q, 'resource') || is(q, 'hardware')), trashNonSpecialist],
  },
  logjam: {
    advanceable: true,
    strength: (g, p) => adv(p),
    rez: function* (g, p) {
      counter(
        p,
        'advancement',
        1 + new Set(g.corp.discard.filter((q) => q.faceup).map((q) => q.card.type)).size,
      )
    },
    subs: [chain(gain(2), end), end, end],
  },
}
