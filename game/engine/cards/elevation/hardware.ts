import { previewTerms } from '../shared/abilityDisplay.ts'
import { activated, needUnused, needHosted } from '../../activated.ts'
import { publicQuestion } from '../../publicQuestion.ts'
import { ask, cardRule } from '../../effects.ts'
import { cardAlias, cardName, msg } from '../../messages.ts'
import { abilityOffer, describe } from '../../actionTerms.ts'
import { selectCards } from '../shared/selection.ts'
import { hostedInstallChoices, hostedInstallOffer, hostedInstallTerms } from '../../installPlan.ts'
import { printed } from '../../pieces.ts'
import { turnLimit } from '../../turnLimits.ts'
import { abilityMode, optionalWhen, orderAs } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import { at, both, click, derez, firstHQ, is, mu, own, paid } from '../shared/rig.ts'
import * as runnerTiming from '../shared/runnerTiming.ts'

const detenteReturn = 2, detenteClicks = 1
const returnToHQ = msg('Return {0} hosted cards to HQ', detenteReturn)
const dragonHost = (card?: Piece['card']) => !!card && card.subtypes.includes('icebreaker') && !card.subtypes.includes('ai')
const newHost = (p: Piece, t: Piece) => t !== p.host && dragonHost(printed(t))
const hostBreaker = publicQuestion({ card: 'gamedragon_pro', choose: 'icebreaker-host' }, {
  publicTargets: true,
  order: (g, p) => g.rig.some(t => newHost(p, t)) ? 'assignment' : 'unavailable',
  offer: ({ g, p }) => g.pick(
    'runner',
    msg('Give a non-AI icebreaker +1 strength and keep its boosts for the run?'),
    g.rig.filter(t => newHost(p, t)),
    true,
    p,
    { verb: 'Host here', declineLabel: p.host ? msg('Keep on {0}', cardName(p.host)) : 'Decline' },
  ),
  resolve: function* ({ g, p }, q): Flow {
    if (q) g.rehost(q, p)
  },
})

const detenteOffer = abilityOffer({ cost: returnToHQ, effect: msg('Runner may access 1 random card from HQ') }, detenteClicks)

export const hardwareCards: Record<string, Definition> = {
  bling: {
    hosts: { side: 'runner', installed: false },
    mod: { mu, hostedAsHand: () => 1 },
    when: {
      install: (g, p, t) => t?.owner === 'runner' && !t.marks.installFee && g.runner.deck.length > 0,
      turnEnd: own,
    },
    on: {
      install: orderAs(g => g.runner.deck.length ? 'soloChoice' : 'unavailable', function* (g, p) {
        if (g.runner.deck.length)
          return yield* blingHostConfirm({ g, p })
      }),
      turnEnd: orderAs((g, p) => g.hosted(p).length ? undefined : 'noTargets', function* (g, p) {
        yield* g.trashMany(g.hosted(p))
      }),
    },
  },
  detente: {
    hosts: { side: 'corp', installed: false },
    turnLimits: [turnLimit('HQ capture', g => g.flags['success:hq'])],
    mod: { mu },
    when: { success: firstHQ },
    on: {
      success: optionalWhen(g => g.corp.hand.length > 0, function* (g, p) {
        return yield* detenteHostCardConfirm({ g, p })
      }),
    },
    abilities: activated({
      terms: detenteOffer.terms!,
      side: 'both', clicks: detenteClicks, need: (g, p) => needHosted(g, p, detenteReturn),
    }, (g, p, side) => [
      {
        kind: 'ability',
        ...detenteOffer,
        pickVerb: 'Return',
        exec: function* () {
          g.spendClicks(side, detenteClicks, p)
          return yield* detenteCards({ g, p, side })
        },
      },
    ]),
  },
  maglectric_rapid_748_mod: {
    when: { success: at('hq') },
    on: {
      success: function* (g, p) {
        return yield* maglectricTrashHardwareConfirm({ g, p })
      },
    },
  },
  gamedragon_pro: {
    attachesTo: dragonHost,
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
    hosts: { side: 'runner', installed: false, accepts: c => c.type === 'program' },
    quickAbility: { mode: 'install', badge: msg('Install') },
    ai: { batchPrograms: true },
    turnLimits: [turnLimit('Hosted install')],
    responseInstall: (g, p) => ({ targets: hostedInstallChoices(g, p, 0) }),
    smartStop: runnerTiming.installWindow,

    abilities: both(
      abilityMode(
        'host',
        click(
          describe(msg('Spend 1 click to host programs from your grip'), {
            effect: msg('Host programs faceup'), cue: 'host',
            detail: msg('Choose any number from your grip. They stay uninstalled.'),
          }),
          msg('Host'),
          function* (g, p) {
            return yield* hostOnMadani(g, p, [])
          },
          g => g.runner.hand.some(t => is(t, 'program')) ? undefined : msg('No eligible program'),
        ),
      ),
      abilityMode(
        'install',
        paid(
          previewTerms(hostedInstallTerms(), (g, p) => hostedInstallOffer(g, p, 0, { oncePerTurn: true })),
          function* (g, p) {
            p.marks.used = g.serial
            return yield* madaniInstallTarget({ g, p })
          },
          (g, p) => needUnused(g, p) ?? needHosted(g, p)
            ?? (g.hosted(p).some(t => g.canInstall(t)) ? undefined : msg('No card can be installed now')),
        ),
      ),
    ),
  },
}

const detenteHostCardConfirm = ask({ card: 'detente', choose: 'host-random-hq-card' },
  ({ g, p }: CardContext) => g.yes('runner', msg('Host a random HQ card faceup on {0}?', cardAlias('Détente')), p),
  function* ({ g, p }, answer): Flow {
    const h = g.corp.hand
    if (answer)
      g.host(p, h[g.random(h.length)])
  })

const detenteCards = selectCards('detente',
  ({ g, p, side }: { g: Game; p: Piece; side: 'corp' | 'runner' }) => ({
    side, pieces: g.hosted(p), count: detenteReturn,
    prompt: returnToHQ,
    focus: p, verb: 'Return', hint: msg('Then the Runner may access 1 random card from HQ.'),
  }),
  function* ({ g, p }: CardContext, returned: Piece[]): Flow {
    for (const q of returned) g.move(q, 'hand')
    return yield* detenteAccessConfirm({ g, p })
  })

const maglectricTrashHardwareConfirm = ask({ card: 'maglectric_rapid_748_mod', choose: 'trash-to-derez' },
  ({ g, p }: CardContext) => g.yes('runner', msg('Trash this hardware to derez a Corp card?'), p),
  function* ({ g, p }, answer): Flow {
    if (!answer) return
    return yield* maglectricRapid748ModRule.resolve({ g, p }, g.trashAsCost(p))
  })

const madaniInstallTarget = ask({ card: 'madani', choose: 'hosted-program-to-install' },
  ({ g, p }: CardContext) => g.pick(
    'runner',
    msg('Install one this turn'),
    g.hosted(p).filter((t) => g.canInstall(t)),
    false,
    p,
    { installDiscount: 0, installQuoted: true },
  ),
  function* ({ g }, q): Flow {
    if (q) yield* g.install(q)
  })

const detenteAccessConfirm = ask({ card: 'detente', choose: 'access-random-hq-card' },
  ({ g, p }: CardContext) => g.yes('runner', msg('Access a card from HQ at random?'), p),
  function* ({ g }, answer): Flow {
    if (answer) yield* g.access(g.corp.hand[g.random(g.corp.hand.length)])
  })

const maglectricRapid748ModRule = cardRule('maglectric_rapid_748_mod', function* ({ g, p }: CardContext): Flow {
    return yield* maglectricDerezTarget({ g, p })
  }, child => child.trash)

const maglectricDerezTarget = ask({ card: 'maglectric_rapid_748_mod', choose: 'rezzed-card' },
  ({ g, p }: CardContext) => g.pick(
    'runner',
    msg('Derez a Corp card'),
    g.installed('corp').filter((t) => t.rezzed),
    false,
    p,
  ),
  function* ({ g }, q): Flow {
    if (q) yield* derez(g, q)
  })

const blingHostConfirm = ask({ card: 'bling', choose: 'host-top-of-stack' },
  ({ g, p }: CardContext) => g.yes('runner', msg('Host the top stack card on {0}?', cardName(p)), p),
  function* ({ g, p }, accepted): Flow {
    if (accepted) g.host(p, g.runner.deck[0])
  })

function* hostOnMadani(g: Game, p: Piece, picked: string[]): Flow {
  return yield* madaniProgramTarget({ g, p, picked })
}

const madaniProgramTarget = ask({ card: 'madani', choose: 'program-to-host' },
  ({ g, p, picked }: { g: Game; p: Piece; picked: string[] }) => {
    const programs = g.runner.hand.filter(t => is(t, 'program'))
    return g.pick(
      'runner',
      picked.length ? msg('Host another program?') : msg('Host programs on {0}', cardName(p)),
      programs,
      true,
      p,
      {
        purpose: 'host', declineLabel: picked.length ? undefined : 'Host none',
        hint: picked.length ? undefined : msg('They stay inactive. Once per turn you can pay to install one.'),
        progress: { picked: picked.slice(), limit: programs.length + picked.length },
      },
    )
  },
  function* ({ g, p, picked }, q?: Piece): Flow {
    if (!q) return
    g.host(p, q)
    picked.push(q.uid)
    return yield* hostOnMadani(g, p, picked)
  })
