import type { Definition, Effect, Game } from '../../api.ts'
import { abilityMode, duringRun, orderAs } from '../../api.ts'
import {
  C,
  R,
  ability,
  both,
  breachMain,
  earned,
  gainNine,
  ice,
  increase,
  loaded,
  main,
  onStart,
  once,
  own,
  ownRun,
  power,
  remote,
  startCredit,
  thereIsRemote,
  threat,
  used,
} from '../shared/resources.ts'
import * as runnerTiming from '../shared/runnerTiming.ts'

const chooseSite: Effect = function* (g, p) {
  const options = g.servers.filter((s) => remote(s.id))
  if (options.length) {
    const s =
      options[
        yield* g.choose(
          R,
          'Run a remote',
          options.map((s) => ({ value: s.id, label: s.label })),
          p,
          'run',
        )
      ]
    yield* g.makeRun(s.id, p)
  }
}

const alternateRAndD = (bonus: (g: Game) => number): Effect =>
  function* (g) {
    g.run!.flags.noBreach = 1
    g.run!.extra += bonus(g)
    yield* g.breach('rd')
  }

export const resourceCards: Record<string, Definition> = {
  eru_ayase_pessoa: {
    abilities: ability(
      'Spend 1 click and take a tag to run Archives',
      function* (g, p) {
        used(g, p)
        yield* g.tag(1, true)
        yield* g.makeRun('archives', p)
      },
      1,
      once,
    ),
    when: {
      replaceBreach: (g, p) => ownRun(g, p) && g.run?.server === 'archives',
      breach: (g) => threat(g) >= 3 && g.run?.server === 'archives' && !!g.run.flags['breaching:rd'],
    },
    on: {
      replaceBreach: alternateRAndD(() => 0),
      breach: orderAs('fixed', function* (g) {
        g.run!.extra++
      }),
    },
  },
  hannah_wheels_pilintra: {
    abilities: both(
      abilityMode(
        'run',
        ability(
          'Spend and regain 1 click to run a remote',
          function* (g, p) {
            used(g, p)
            g.runner.clicks++
            yield* chooseSite(g, p)
          },
          1,
          (g, p) => once(g, p) && thereIsRemote(g),
        ),
      ),
      abilityMode(
        'extra-clicks',
        ability(
          'Spend 1 click and trash to gain 2 clicks and remove 1 tag',
          function* (g, p) {
            yield* g.trash(p)
            g.runner.clicks += 2
            yield* g.removeTags(1, p)
          },
          1,
        ),
      ),
    ),
    when: { runEnd: ownRun },
    on: {
      runEnd: orderAs(g => g.run?.successful ? 'inert' : undefined, function* (g) {
        if (!g.run!.successful && !g.run!.flags.noSuccess && !g.run!.flags.vanished) yield* g.tag(1)
      }),
    },
  },
  lago_paranoa_shelter: {
    when: { install: (g, p, t) => t?.owner === C && !!t.server && !ice(t) && g.flags.installedRoot === 1 },
    on: {
      install: function* (g, p) {
        if (g.runner.deck.length && (yield* g.yes(R, 'Trash the top of your stack to draw a card?', p))) {
          yield* g.trash(g.runner.deck[0])
          yield* g.draw(R, 1)
        }
      },
    },
  },
  debbie_downtown_moreira: {
    install: orderAs(g => threat(g) >= 4 ? 'fixed' : 'noTargets', function* (g, p) {
      if (threat(g) >= 4) g.store(p, 2)
    }),
    when: { played: (g, p, t) => t?.card.type === 'event' && g.subtype(t, 'run') },
    on: { played: startCredit },
    creditFor: (g, p) => duringRun(g) && ownRun(g, p),
    abilities: ability(
      'Spend 1 click to run with hosted credits',
      function* (g, p) {
        const s =
          g.servers[
            yield* g.choose(
              R,
              'Run a server',
              g.servers.map((s) => ({ value: s.id, label: s.label })),
              p,
              'run',
            )
          ]
        yield* g.makeRun(s.id, p)
      },
      1,
    ),
  },
  beatriz_friere_gonzalez: {
    abilities: ability(
      'Spend 2 clicks to run HQ and breach R&D',
      function* (g, p) {
        yield* g.makeRun('hq', p)
      },
      2,
    ),
    when: { replaceBreach: (g, p) => ownRun(g, p) && g.run?.server === 'hq' },
    on: { replaceBreach: alternateRAndD(() => 1) },
  },
  urban_art_vernissage: {
    creditFor: (_g, _p, k) => k === 'install',
    ...onStart(function* (g, p) {
      const q = yield* g.pick(
        R,
        'Return a non-virus trojan to the grip?',
        g.rig.filter((t) => g.subtype(t, 'trojan') && !g.subtype(t, 'virus')),
        true,
        p,
        { purpose: 'recover' },
      )
      if (q) {
        yield* g.uninstall(q, 'hand')
        g.store(p, 2)
      }
    }),
  },
  arruaceiras_crew: {
    smartStop: runnerTiming.canAffectIce,
    iceRemoval: (g, p, ice) => ({
      threshold: g.money('runner') >= 2 && !g.mod('cannotTrash', ice) ? 0 : undefined,
      reduction: once(g, p) ? 2 : 0,
    }),
    abilities: both(
      abilityMode(
        'weaken',
        ability(
          'Take 1 tag to give the ice −2 strength',
          function* (g, p) {
            used(g, p)
            yield* g.tag(1, true)
            const r = g.run!,
              id = r.ice!.uid
            r.boosts[id] = (r.boosts[id] || 0) - 2
          },
          0,
          (g, p) => g.run?.phase === 'encounter-ice' && once(g, p),
        ),
      ),
      abilityMode(
        'trash',
        ability(
          'Pay 2 credits and trash to trash the ice',
          function* (g, p) {
            const t = g.run!.ice!
            yield* g.fund(R, 2)
            yield* g.trash(p)
            yield* g.trash(t, true)
          },
          0,
          (g) => g.run?.phase === 'encounter-ice' && g.strength(g.run.ice!) <= 0 && g.money(R) >= 2,
        ),
      ),
    ),
  },
  friend_of_a_friend: {
    abilities: both(
      abilityMode(
        'remove-tag',
        ability(
          'Spend 1 click and trash to gain 5 credits and remove 1 tag',
          function* (g, p) {
            yield* g.trash(p)
            g.gain(R, 5)
            yield* g.removeTags(1, p)
          },
          1,
        ),
      ),
      abilityMode(
        'take-tag',
        ability(
          'Spend 1 click and trash to gain 9 credits and take 1 tag',
          function* (g, p) {
            yield* gainNine(g, p)
            yield* g.tag(1)
          },
          1,
          (g) => !g.runner.tags,
        ),
      ),
    ),
  },
  manuel_lattes_de_moura: {
    when: { breach: (g) => g.runner.tags > 0 && breachMain(g) },
    on: {
      breach: orderAs('fixed', function* (g) {
        g.run!.extra++
      }),
    },
    mod: {
      trashResource: (g, p, t) => (p === t && threat(g) >= 3 ? 1 : 0),
    },
  },
  amelia_earhart: {
    when: {
      runEnd: (g) => main(g.run!.server) && g.run!.accessed >= 3,
      turnStart: (g, p) => own(g, p) && power(p) >= 3,
    },
    on: {
      runEnd: earned,
      turnStart: function* (g, p) {
        if (yield* g.yes(R, 'Trash Amelia Earhart to drain 10 credits?', p)) {
          yield* g.trash(p)
          g.gain(C, -10)
        }
      },
    },
  },
  juli_moreira_lee: {
    install: loaded(4, 'power'),
    when: { action: (g, p) => own(g, p) && !!g.flags.resourceAction && g.flags.resourceActions === 1 },
    on: {
      action: function* (g, p) {
        increase(p, 'power', -1)
        g.runner.clicks++
        if (!power(p)) yield* g.trash(p)
      },
    },
  },
  pretty_mary_da_silva: {
    when: {
      accessCount: (g) => !!g.run?.flags['breaching:rd'] && g.run.extra + g.mod('access', undefined, R) >= 1,
    },
    on: {
      accessCount: function* (g, p) {
        if (yield* g.yes(R, 'Access an additional R&D card?', p)) g.run!.extra++
      },
    },
  },
  valentina_ferreira_carvalho: {
    when: { removeTag: (g) => !g.flags.corpRemovedTag },
    on: {
      removeTag: orderAs('fixed', function* (g) {
        g.gain(R, 1)
      }),
    },
    install: orderAs((g, p) => threat(g) >= 3 && own(g, p) ? undefined : 'noTargets', function* (g, p) {
      if (threat(g) >= 3 && own(g, p)) {
        const n = yield* g.choose(
          R,
          p.card.title,
          [
            { value: 'gain', label: 'Gain 2 credits' },
            { value: 'remove-tag', label: 'Remove 1 tag' },
            { value: 'decline', label: 'Decline' },
          ],
          p,
        )
        if (n === 0) g.gain(R, 2)
        if (n === 1) yield* g.removeTags(1, p)
      }
    }),
  },
}
