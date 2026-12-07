import { after, follow } from '../../effects.ts'
import { cardName, joinMessages, labeled, msg } from '../../messages.ts'
import { selectCards } from '../shared/selection.ts'
import { hostedInstallChoices, hostedInstallLabel } from '../../installPlan.ts'
import { once, turnLimit } from '../../turnLimits.ts'
import { abilityMode, optionalWhen, orderAs } from '../../api.ts'
import type { Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { at, both, click, derez, firstHQ, is, mu, own, paid } from '../shared/rig.ts'
import * as runnerTiming from '../shared/runnerTiming.ts'

const newHost = (p: Piece, t: Piece) => t !== p.host && is(t, 'icebreaker') && !is(t, 'ai')
const hostBreaker: Effect = orderAs(
  (g, p) => g.rig.some(t => newHost(p, t)) ? 'assignment' : 'unavailable',
  function* (g, p) {
    return yield* follow(g.pick(
      'runner',
      msg('Give a non-AI icebreaker +1 strength and keep its boosts for the run?'),
      g.rig.filter(t => newHost(p, t)),
      true,
      p,
      { verb: 'Host on', declineLabel: p.host ? msg('Keep on {0}', cardName(p.host.card.title)) : 'Decline' },
    ), gameDragonHostBreaker, { p })
  },
)

export const hardwareCards: Record<string, Definition> = {
  bling: {
    mod: { mu, hostedAsHand: () => 1 },
    when: {
      install: (g, p, t) => t?.owner === 'runner' && !t.marks.installFee && g.runner.deck.length > 0,
      turnEnd: own,
    },
    on: {
      install: orderAs(g => g.runner.deck.length ? 'soloChoice' : 'unavailable', function* (g, p) {
        if (g.runner.deck.length)
          return yield* follow(g.yes('runner', msg('Host the top stack card on Bling?'), p), blingHost, { g, p })
      }),
      turnEnd: orderAs((g, p) => g.hosted(p).length ? undefined : 'noTargets', function* (g, p) {
        yield* g.trashMany(g.hosted(p))
      }),
    },
  },
  detente: {
    turnLimits: [turnLimit('HQ capture', g => g.flags['success:hq'])],
    mod: { mu },
    when: { success: firstHQ },
    on: {
      success: optionalWhen(g => g.corp.hand.length > 0, function* (g, p) {
        const h = g.corp.hand
        return yield* follow(g.yes('runner', msg('Host a random HQ card faceup on Détente?'), p), detenteHostCard, { g, p, h })
      }),
    },
    abilities: (g, p, s, phase) =>
      phase === 'action' && g[s].clicks && g.hosted(p).length >= 2
        ? [
            {
              kind: 'ability',
              ...labeled(msg('Spend 1 click to return 2 cards to HQ · Runner may access 1')), pickVerb: 'Return',
              exec: function* () {
                g.spendClicks(s, 1, p)
                return yield* follow(selectCards(g, s, msg('Return 2 hosted cards to HQ'), g.hosted(p), 2, {
                  focus: p, verb: 'Return', hint: msg('Then the Runner may access 1 random card from HQ.'),
                }), detenteReturnCards, { g, p })
              },
            },
          ]
        : [],
  },
  maglectric_rapid_748_mod: {
    when: { success: at('hq') },
    on: {
      success: function* (g, p) {
        return yield* follow(g.yes('runner', msg('Trash this hardware to derez a Corp card?'), p), maglectricTrashHardware, { g, p })
      },
    },
  },
  gamedragon_pro: {
    install: hostBreaker,
    mod: {
      strength: (g, p, t) => Number(!!t && t === p.host),
      retainBoost: (g, p, t) => Number(!!t && t === p.host),
    },
    when: { turnStart: own, encounterEnd: (g, p) => !!p.host && !!g.run?.boosts[p.host.uid] },
    on: {
      turnStart: hostBreaker,
      encounterEnd: function* (g, p) {
        if (!p.host) return
        const uid = p.host.uid,
          key = 'retained:' + uid,
          r = g.run!
        r.flags[key] = (r.flags[key] ?? 0) + (r.boosts[uid] ?? 0)
        delete r.boosts[uid]
      },
    },
  },
  madani: {
    turnLimits: [turnLimit('Hosted install')],
    responseInstall: (g, p) => ({ targets: hostedInstallChoices(g, p, 0) }),
    smartStop: runnerTiming.installWindow,

    abilities: both(
      abilityMode(
        'host',
        click(
          'Spend 1 click to host programs from your grip',
          msg('Host'),
          function* (g, p) {
            return yield* hostOnMadani(g, p, [])
          },
          (g) => g.runner.hand.some((t) => is(t, 'program')),
        ),
      ),
      abilityMode(
        'install',
        paid(
          (g, p) => joinMessages([hostedInstallLabel(g, p, 0), msg('once per turn')]),
          function* (g, p) {
            p.marks.used = g.serial
            return yield* follow(g.pick(
              'runner',
              msg('Install one this turn'),
              g.hosted(p).filter((t) => g.canInstall(t)),
              false,
              p,
              { installDiscount: 0, installQuoted: true },
            ), madaniInstall, { g })
          },
          (g, p) => once(g, p) && g.hosted(p).some((t) => g.canInstall(t)),
        ),
      ),
    ),
  },
}

const gameDragonHostBreaker = after('gamedragon_pro', 'host-breaker',
  function* ({ p }: { p: Piece }, q: Piece | undefined): Flow {
    if (q) p.host = q
  })

const detenteHostCard = after('detente', 'host-card',
  function* ({ g, p, h }: { g: Game; p: Piece; h: Piece[] }, answer: boolean): Flow {
    if (answer)
      g.host(p, h[g.random(h.length)])
  })

const detenteReturnCards = after('detente', 'return-cards',
  function* ({ g, p }: { g: Game; p: Piece }, returned: Piece[]): Flow {
    for (const q of returned) g.move(q, 'hand')
    return yield* follow(g.yes('runner', msg('Access a card from HQ at random?'), p), detenteAccess, { g })
  })

const maglectricTrashHardware = after('maglectric_rapid_748_mod', 'trash-hardware',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (!answer) return
    return yield* follow(g.trash(p), maglectricChooseTarget, { g, p })
  })

const madaniInstall = after('madani', 'install',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) yield* g.install(q)
  })

const detenteAccess = after('detente', 'access',
  function* ({ g }: { g: Game }, answer: boolean): Flow {
    if (answer) yield* g.access(g.corp.hand[g.random(g.corp.hand.length)])
  })

const maglectricChooseTarget = after('maglectric_rapid_748_mod', 'choose-target',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    return yield* follow(g.pick(
      'runner',
      msg('Derez a Corp card'),
      g.installed('corp').filter((t) => t.rezzed),
      false,
      p,
    ), maglectricDerez, { g })
  })

const maglectricDerez = after('maglectric_rapid_748_mod', 'derez',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) yield* derez(g, q)
  })

const blingHost = after('bling', 'host-top-card',
  function* ({ g, p }: { g: Game; p: Piece }, accepted: boolean): Flow {
    if (accepted) g.host(p, g.runner.deck[0])
  })

function* hostOnMadani(g: Game, p: Piece, picked: string[]): Flow {
  const programs = g.runner.hand.filter(t => is(t, 'program'))
  return yield* follow(g.pick(
    'runner',
    picked.length ? msg('Host another program?') : msg('Host programs on Madani'),
    programs,
    true,
    p,
    {
      purpose: 'host', declineLabel: picked.length ? undefined : 'Host none',
      hint: picked.length ? undefined : msg('They stay inactive. Once per turn you can pay to install one.'),
      progress: { picked: picked.slice(), limit: programs.length + picked.length },
    },
  ), madaniProgram, { g, p, picked })
}

const madaniProgram = after('madani', 'host-program',
  function* ({ g, p, picked }: { g: Game; p: Piece; picked: string[] }, q?: Piece): Flow {
    if (!q) return
    g.host(p, q)
    picked.push(q.uid)
    return yield* hostOnMadani(g, p, picked)
  })
