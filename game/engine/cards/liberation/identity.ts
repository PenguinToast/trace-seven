import { needRun, needCounter } from '../../activated.ts'
import { describe } from '../../actionTerms.ts'
import { grantAccess } from '../shared/runs.ts'
import { namedSub } from '../../encounterSubs.ts'
import { ask, cardRule } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, labeled, msg, serverName } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { risk } from '../../encounterData.ts'
import { turnChoice } from '../../persistentChoices.ts'
import { preventScore } from '../shared/extras.ts'
import { placePower } from '../shared/events.ts'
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
import type { CardContext, Definition, Effect, Flow, Game, Piece, Site } from '../../api.ts'
import { arrow, grantSub, changeRunStrength } from '../shared/ice.ts'
import * as runnerTiming from '../shared/runnerTiming.ts'

export const thunderboltSub: Effect = risk({ end: 'unless', trash: true }, function* (g, ice) {
  return yield* liberationIdentityThunderboltSubTarget({ g, ice })
})

const thunderbolt = namedSub(['thunderbolt_armaments_peace_through_power', 'granted'], {
  ...labeled(msg('End the run unless the Runner trashes an installed card')),
  native: false, origin: 'run',
  effect: arrow(thunderboltSub, (child, ice) =>
    child.trash || child.choice === 'trash-to-continue-run' && Reflect.get(child.selection, 'ice') === ice),
})

const nuvem: Effect = orderAs(g => g.corp.deck.length ? undefined : 'unavailable', function* (g, p) {
  const q = g.corp.deck[0]
  if (q) return yield* onNuvemConfirm({ g, q })
})

const epiphany = orderAs('fixed', placePower)

export const identityCards: Record<string, Definition> = {
  mercury_chrome_libertador: {
    turnLimits: [turnLimit('Extra access')],
    accessBonus: (g, p, { followUp }) => !followUp && once(g, p) && !g.run?.flags.broken ? 1 : 0,
    ...trigger(
      'breach',
      function* (g, p) {
        return yield* mercuryChromeLibertadorConfirm({ g, p })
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
      'arissana_rocha_nahu_street_artist',
      { caption: 'Install a program', clickCost: 0, oncePerTurn: true },
      describe('Install a program during the run · Only trojans stay', {
        effect: msg('Install a program from your grip'), cue: 'install', cost: msg('Pay the program’s install cost.'),
        detail: msg('When that run ends, trash that program if it is not a trojan'),
      }),
      function* (g, p) {
        return yield* arissanaRochaNahuStreetArtistTarget({ g, p })
      },
      g => needRun(g) ?? (g.runner.hand.some(t => type(t, 'program') && g.canInstall(t)) ? undefined : msg('No eligible program')),
    ),
    when: { runEnd: (g, p) => !!p.marks.trashProgram },
    on: {
      runEnd: orderAs(g => g.rig.some(q => !!q.marks.arissana) ? undefined : 'inert', function* (g) {
        return yield* trashArissanaPrograms({ g, remaining: g.rig.slice() })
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
          return yield* aTeiaIpRecoveryTarget({ g, p, server })
        },
        (g, p, t) => t?.owner === C && !central.includes(t.server ?? ''),
      ),
    },
    function* (g, p) {
      const remotes = g.servers.filter((s) => !central.includes(s.id))
      if (remotes.length <= 2) return
      return yield* chooseRemote({ g, p, remotes, kept: 0 })
    },
  ),
  epiphany_analytica_nations_undivided: {
    ai: { installFromTop: true },
    turnLimits: [turnLimit('Power gain', g => g.flags.steal || g.flags.runnerTrash)],
    when: {
      steal: (g) => g.flags.steal === 1 && !g.flags.runnerTrash,
      trash: (g, _p, t) => t?.marks.runnerTrash === 1 && !g.flags.steal,
    },
    on: { steal: epiphany, trash: epiphany },
    ...identityAbility(
      'epiphany_analytica_nations_undivided',
      { caption: 'Top 3 · spend 1 power', clickCost: 1 },
      { effect: msg('Look at the top 3 cards of R&D'), cost: L.counter(1, 'power'),
        detail: msg('You may install 1 of those cards') },
      function* (g, p) {
        increase(p, 'power', -1)
        g.logBoard({ kind: 'counter', uid: p.uid, counter: 'power', amount: -1 }, L.corp(L.text('Corp spends {counter} to look at {server}', { counter: L.counter(1, 'power'), server: L.msg('R&D') }), L.card(p)))
        yield* topInstall(true)(g, p)
      },
      (_g, p) => needCounter(p, 'power'),
    ),
  },
  sebastiao_souza_pessoa_activist_organizer: {
    ai: { playsTagged: true },
    mod: { trashResource: (g, p, t) => +type(t, 'connection') },
    ...trigger(
      'tag',
      install('sebastiao_souza_pessoa_activist_organizer', (g, c) => type(c, 'connection'), 2),
      (g) => !g.flags.beforeTags,
    ),
  },
  thunderbolt_armaments_peace_through_power: trigger(
    'rez',
    function* (g, p, t) {
      changeRunStrength(g, p, t!, 1)
      grantSub(g, t!, thunderbolt)
      g.log(L.source(p, L.card(t!), L.msg('+{0} strength', 1), L.msg('Extra subroutine')))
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

const liberationIdentityThunderboltSubTarget = ask({ card: 'thunderbolt_armaments_peace_through_power', choose: 'trash-to-continue-run' },
  ({ g, ice }: { g: Game; ice: Piece }) => g.pick(R, msg('Trash to continue the run?'), g.rig, true, ice),
  function* ({ g }, q): Flow {
    if (q) yield* g.trashMany([q], R)
    else g.endRun()
  })

const mercuryChromeLibertadorConfirm = ask({ card: 'mercury_chrome_libertador', choose: 'extra-access' },
  ({ g, p }: CardContext) => g.yes(R, msg('Access 1 additional card this breach?'), p),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      stamp(g, p)
      grantAccess(g)
    }
  })

const arissanaRochaNahuStreetArtistTarget = ask({ card: 'arissana_rocha_nahu_street_artist', choose: 'program-from-grip' },
  ({ g, p }: CardContext) => g.pick(
    R,
    msg('Install a program from your grip'),
    g.runner.hand.filter((t) => type(t, 'program') && g.canInstall(t)),
    false,
    p,
    { installDiscount: 0, reviewTarget: true, hint: msg('When the run ends, trash it unless it’s a trojan.') },
  ),
  function* ({ g, p }, answer): Flow {
    const q = (answer)!
    const marks = q.marks
    return yield* arissanaRochaNahuStreetArtistRule.resolve({ event: 'install', g, p, q, marks }, g.install(q))
  })

const aTeiaIpRecoveryTarget = ask({ card: 'a_teia_ip_recovery', choose: 'install-in-other-remote' },
  ({ g, p, server }: { g: Game; p: Piece; server: string }) => g.pick(
    C,
    msg('Install in the other remote for free?'),
    g.corp.hand.filter(
      (c) => g.canInstall(c, Infinity) && g.destinations(c).some((s) => s.id === server),
    ),
    true,
    p,
    { installDiscount: Infinity, server },
  ),
  function* ({ g, p, server }, q): Flow {
    if (!q) return
    return yield* aTeiaIpRecoveryRule.resolve({ g, p, q }, g.install(q, server, Infinity))
  })

type ArissanaRochaNahuStreetArtistProgress =
  | { g: Game; p: Piece; q: Piece; marks: Record<string, number>; event: 'install' }
  | Arissana & { event: 'runEnd' }
const arissanaRochaNahuStreetArtistRule = cardRule('arissana_rocha_nahu_street_artist', function* (state: ArissanaRochaNahuStreetArtistProgress): Flow {
  switch (state.event) {
    case 'install': {
      const { g, p, q, marks } = state
      if (q.zone === 'installed' && q.marks === marks && !type(q, 'trojan')) {
        marks.arissana = 1
        // Another run can begin before this delayed trash resolves.
        turnChoice(g, p, { card: q, rule: 'trashOnRunEnd' })
        ;(g.run!.deferred ??= []).push(p.snapshot({ marks: { trashProgram: 1 } }))
      }
      return
    }
    case 'runEnd': {
      return yield* trashArissanaPrograms(state)
    }
  }
}, child =>
  child.install ? { event: 'install' } :
  child.trash ? { event: 'runEnd' } :
  false)

const aTeiaIpRecoveryRule = cardRule('a_teia_ip_recovery', function* ({ g, p, q }: { g: Game; p: Piece; q: Piece }): Flow {
    preventScore(g, p, q)
  }, child => child.install)

const onNuvemConfirm = ask({ card: 'nuvem_sa_law_of_the_land', choose: 'trash-top-of-rd' },
  ({ g, q }: { g: Game; q: Piece }) => g.yes(C, msg('Trash {0} from R&D?', cardName(q)), q),
  function* ({ g, q }, accepted): Flow {
    if (accepted) return yield* g.trash(q)
  })

type Arissana = { g: Game; remaining: Piece[] }

function* trashArissanaPrograms(data: Arissana): Flow {
  while (data.remaining.length) {
    const q = data.remaining.shift()!
    if (q.marks.arissana) return yield* arissanaRochaNahuStreetArtistRule.resolve({ ...data, event: 'runEnd' }, data.g.trash(q))
  }
}

type TeiaRemotes = { g: Game; p: Piece; remotes: Site[]; kept: number }
function* chooseRemote(data: TeiaRemotes): Flow {
  const { g, remotes, kept } = data
  if (kept === 2) return yield* g.trashMany(remotes.flatMap(s => [...s.root, ...s.ice]), 'game')
  return yield* onRemoteKeptChoice(data)
}

const onRemoteKeptChoice = ask({ card: 'a_teia_ip_recovery', choose: 'remote-to-keep' },
  ({ g, p, kept, remotes }: { g: Game; p: Piece; kept: number; remotes: Site[] }) => g.choose(C, msg('Keep remote {0} of 2', kept + 1),
    remotes.map(s => ({ value: s.id, ...labeled(serverName(s.label)) })), p, 'targetServer'),
  function* (data, keep): Flow {
    data.remotes.splice(keep, 1)
    data.kept++
    return yield* chooseRemote(data)
  })
