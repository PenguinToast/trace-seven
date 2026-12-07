import * as L from '../../logMessages.ts'
import { cardName, labeled, msg, serverName } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { risk } from '../../encounterData.ts'
import { turnChoice } from '../../persistentChoices.ts'
import { preventScore } from '../shared/extras.ts'
import type { Definition, Effect } from '../../api.ts'
import {
  C,
  R,
  central,
  identityAbility,
  first,
  increase,
  install,
  once,
  own,
  stamp,
  topInstall,
  trigger,
  type,
  unblank,
} from '../shared/characters.ts'
import { duringRun, orderAs } from '../../api.ts'
import { grantSub, strengthen } from '../shared/ice.ts'
import * as runnerTiming from '../shared/runnerTiming.ts'

const nuvem: Effect = orderAs(g => g.corp.deck.length ? undefined : 'unavailable', function* (g, p) {
  const q = g.corp.deck[0]
  if (q && (yield* g.yes(C, msg('Trash {0} from R&D?', cardName(q.card.title)), q))) yield* g.trash(q)
})

const epiphany: Effect = orderAs('fixed', function* (_g, p) {
  increase(p)
})

export const identityCards: Record<string, Definition> = {
  mercury_chrome_libertador: {
    turnLimits: [turnLimit('Extra access')],
    accessBonus: (g, p, { followUp }) => !followUp && once(g, p) && !g.run?.flags.broken ? 1 : 0,
    ...trigger(
      'breach',
      function* (g, p) {
        if (yield* g.yes(R, msg('Access 1 additional card this breach?'), p)) {
          stamp(g, p)
          g.run!.extra++
        }
      },
      (g, p) =>
        once(g, p) &&
        !g.run!.flags.offRun &&
        !g.run!.flags.broken &&
        !!(g.run!.flags['breaching:rd'] || g.run!.flags['breaching:hq']),
    ),
    ai: { access: { when: 'uniced', once: true, cards: 1 } },
  },
  arissana_rocha_nahu_street_artist: {
    smartBluff: (g, p, window) => duringRun(g) && once(g, p) && !!g.runner.hand.length &&
      (window === 'approach-ice' || window === 'approach-server' || !!g.run!.flags.vanished),
    smartStop: (ctx) => {
      // Act before the Corp can pass on unrezzed ice, without disclosing what is in the grip.
      if (ctx.window === 'approach-ice' && ctx.game.run?.ice && !ctx.game.run.ice.rezzed) return true
      return runnerTiming.installWindow(ctx)
    },

    ...identityAbility(
      { caption: 'Install a program', clickCost: 0, oncePerTurn: true },
      'Install a program during the run · Only trojans stay',
      function* (g, p) {
        const q = (yield* g.pick(
          R,
          msg('Install a program from your grip'),
          g.runner.hand.filter((t) => type(t, 'program') && g.canInstall(t)),
          false,
          p,
          { installDiscount: 0, hint: msg('When the run ends, trash it unless it’s a trojan.') },
        ))!
        const marks = q.marks
        yield* g.install(q)
        if (q.zone === 'installed' && q.marks === marks && !type(q, 'trojan')) {
          marks.arissana = 1
          // Another run can begin before this delayed trash resolves.
          turnChoice(g, p, { card: q, effect: msg('Trash this program when the run ends.') })
          ;(g.run!.deferred ??= []).push({ ...p, marks: { trashProgram: 1 } })
        }
      },
      (g) => duringRun(g) && g.runner.hand.some((t) => type(t, 'program') && g.canInstall(t)),
    ),
    when: { runEnd: (g, p) => !!p.marks.trashProgram },
    on: {
      runEnd: orderAs(g => g.rig.some(q => !!q.marks.arissana) ? undefined : 'inert', function* (g) {
        for (const q of g.rig.slice()) if (q.marks.arissana) yield* g.trash(q)
      }),
    },
  },
  a_teia_ip_recovery: unblank(
    {
      mod: { remoteLimit: () => 2 },
      ...first(
        'Second install',
        'install',
        function* (g, p, t) {
          const server = g.servers.find((s) => !central.includes(s.id) && s.id !== t!.server)?.id ?? 'new'
          const q = yield* g.pick(
            C,
            msg('Install in the other remote for free?'),
            g.corp.hand.filter(
              (c) => g.canInstall(c, Infinity) && g.destinations(c).some((s) => s.id === server),
            ),
            true,
            p,
            { installDiscount: Infinity, server },
          )
          if (!q) return
          yield* g.install(q, server, Infinity)
          preventScore(g, p, q)
        },
        (g, p, t) => t?.owner === C && !central.includes(t.server ?? ''),
      ),
    },
    function* (g, p) {
      const remotes = g.servers.filter((s) => !central.includes(s.id))
      if (remotes.length <= 2) return
      for (let i = 0; i < 2; i++) {
        const keep = yield* g.choose(
          C,
          msg('Keep remote {0} of 2', i + 1),
          remotes.map((s) => ({ value: s.id, ...labeled(serverName(s.label)) })),
          p,
          'targetServer',
        )
        remotes.splice(keep, 1)
      }
      yield* g.trashMany(
        remotes.flatMap((s) => [...s.root, ...s.ice]),
        'game',
      )
    },
  ),
  epiphany_analytica_nations_undivided: {
    turnLimits: [turnLimit('Power gain', g => g.flags.steal || g.flags.runnerTrash)],
    when: {
      steal: (g) => g.flags.steal === 1 && !g.flags.runnerTrash,
      trash: (g, _p, t) => t?.marks.runnerTrash === 1 && !g.flags.steal,
    },
    on: { steal: epiphany, trash: epiphany },
    ...identityAbility(
      { caption: 'Top 3 · spend 1 power', clickCost: 1 },
      'Spend power · install from top 3 of R&D',
      function* (g, p) {
        increase(p, 'power', -1)
        g.log(L.corp(L.text('Corp spends {counter} to look at {server}', { counter: L.counter(1, 'power'), server: L.msg('R&D') }), L.card(p.card.title)))
        yield* topInstall(true)(g, p)
      },
      (g, p) => p.counters.power > 0,
    ),
  },
  sebastiao_souza_pessoa_activist_organizer: {
    mod: { trashResource: (g, p, t) => +type(t, 'connection') },
    ...trigger(
      'tag',
      install((g, c) => type(c, 'connection'), 2),
      (g) => !g.flags.beforeTags,
    ),
  },
  thunderbolt_armaments_peace_through_power: trigger(
    'rez',
    function* (g, p, t) {
      strengthen(g, t!, 1)
      grantSub(g, t!, {
        ...labeled(msg('End the run unless the Runner trashes an installed card')),
        effect: risk({ end: 'unless', trash: true }, function* (g, ice) {
          const q = yield* g.pick(R, msg('Trash to continue the run?'), g.rig, true, ice)
          if (q) yield* g.trashMany([q], R)
          else g.endRun()
        }),
      })
    },
    (g, p, t) => duringRun(g) && type(t, 'ice') && (type(t, 'ap') || type(t, 'destroyer')),
  ),
  nuvem_sa_law_of_the_land: {
    turnLimits: [turnLimit('R&D trash bonus', undefined, own)],
    oncePerTrash: true,
    when: {
      action: (g) => !!g.flags.expend,
      play: (g, p, t) => type(t, 'operation'),
      trash: (g, p, t) => own(g, p) && !!t?.marks.fromDeck && !!t.marks.byCorp && t.owner === C && once(g, p),
    },
    on: {
      action: nuvem,
      play: nuvem,
      trash: orderAs('fixed', function* (g, p) {
        stamp(g, p)
        g.gain(C, 2)
      }),
    },
  },
}
