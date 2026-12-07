import * as L from '../../logMessages.ts'
import { cardName, joinMessages, labeled, msg, serverName } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { orderAs, type Definition, type Effect, type Game, type Piece } from '../../api.ts'
import { psi } from '../shared/events.ts'
import { selectCards } from '../shared/selection.ts'
import * as corpTiming from '../shared/corpTiming.ts'
import { advance, agendaLimit, both, count, derez, free, iceAt, installRez, isCorp, once, paid } from '../shared/extras.ts'

const outsideHQBonus = { counters: 1, credits: 2 }

const take: Effect = function* (g, p) {
  const t = yield* g.pick('corp', msg('Add a card to HQ'), g.corp.discard, false, p, { purpose: 'recover' })
  if (t) g.move(t, 'hand')
}

const rezzedElsewhere = (g: Game) =>
  g.installed('corp').filter(t => t.rezzed && t.server !== g.run!.server && t.card.type === 'ice')

const laboratorySite = (g: Game, p: Piece) => g.servers.find(s => p.marks['ice:' + s.id] === g.serial)

const handAbility =
  (effect: Effect): Definition['handAbilities'] =>
  (g, p, s, phase) =>
    phase === 'action' && s === 'corp' && g.corp.clicks && g.corp.credits > 0
      ? [
          {
            kind: 'expend',
            card: p.uid,
            ...labeled(joinMessages([msg('Reveal and trash {0}', cardName(p.card.title)), msg('{0}₡', 1)])),
            exec: function* () {
              yield* g.fund(s, 1, { clicks: 1, reason: 'expend' })
              g.revealCards('corp', [p])
              yield* g.trash(p, true)
              yield* effect(g, p)
            },
          },
        ]
      : []

const bruise: Effect = function* (g, p) {
  yield* g.tag(1)
  const different = yield* psi(g, p, { match: msg('Do 1 net damage'), differ: msg('Do 1 core damage') })
  yield* g.damage(1, different ? 'core' : 'net', p)
}

const fujiiDamage = 2

export const agendaCards: Record<string, Definition> = {
  salvo_testing: {
    scoreEffect: 'corp',
    on: {
      score: function* (g, p) {
        if (yield* g.yes('corp', msg('Do 1 core damage?'), p)) yield* g.damage(1, 'core', p)
      },
    },
  },
  stegodon_mk_iv: {
    turnLimits: [turnLimit('Derez for 1 credit')],
    scoreEffect: 'corp',
    mod: {
      strength: (g, p, t) => (g.run?.flags.derezzedIce && t?.card.subtypes.includes('icebreaker') ? -2 : 0),
    },
    when: { runStart: (g, p) => once(g, p) },
    on: {
      runStart: orderAs(g => rezzedElsewhere(g).length ? undefined : 'unavailable', function* (g, p) {
        const q = yield* g.pick('corp', msg('Derez to gain 1 credit'), rezzedElsewhere(g), true, p)
        if (q) {
          p.marks.used = g.serial
          yield* derez(g, q)
          yield* g.gainFrom(p, 1)
        }
      }),
    },
  },
  fujii_asset_retrieval: {
    ai: { stealDamage: { base: fujiiDamage } },
    ...both(function* (g, p) {
      yield* g.damage(fujiiDamage, 'net', p)
    }),
  },
  oracle_thinktank: {
    stolenActive: true,
    scoreEffect: 'runner',
    steal: function* (g) {
      yield* g.tag(1)
    },
    abilities: (g, p, s, phase) =>
      s === 'corp' && phase === 'action' && g.corp.clicks > 0 && g.runner.tags > 0 && !isCorp(g, p)
        ? [
            {
              kind: 'ability',
              ...labeled(msg('Remove a tag to recover Oracle Thinktank')), pickVerb: 'Recover',
              exec: function* () {
                g.spendClicks('corp', 1, p)
                yield* g.removeTags(1, p)
                g.move(p, 'deck')
                g.shuffle('corp')
              },
            },
          ]
        : [],
  },
  slash_and_burn_agriculture: { handAbilities: handAbility(advance(2, true)) },
  lightning_laboratory: {
    choice: (g, p) => {
      const site = p.marks.used === g.serial && laboratorySite(g, p)
      if (site) return { server: site.id, effect: msg('Derez 2 ice here at the end of this turn.') }
    },
    scoreEffect: (g, p) => p.counters.agenda > 0 || p.marks.used === g.serial,
    score: count(1),
    when: { runStart: (g, p) => p.counters.agenda > 0, turnEnd: (g, p) => p.marks.used === g.serial },
    on: {
      runStart: function* (g, p) {
        const server = g.run!.server
        if (!(yield* g.yes('corp', msg('Spend 1 counter to rez up to 2 ice for free? Derez 2 here at turn end.'), p))) return
        p.counters.agenda--
        g.log(L.corp(L.text('Corp spends {counter} to rez ice for free', { counter: L.counter(1, 'agenda') }), L.card(p.card.title)))
        p.marks.used = g.serial
        p.marks['ice:' + server] = g.serial
        const ice = iceAt(g, server).filter(t => !t.rezzed)
        const picked = yield* selectCards(g, 'corp', msg('Rez up to 2 pieces of ice for free'), ice, 2, {
          focus: p, optional: true, verb: 'Rez',
          hint: msg('At turn end, choose any 2 pieces of ice on this server to derez.'),
        })
        yield* g.rezFreeGroup(picked)
      },
      turnEnd: orderAs((g, p) => laboratorySite(g, p)?.ice.some(t => t.rezzed) ? undefined : 'noTargets', function* (g, p) {
        const site = laboratorySite(g, p)
        if (!site) return
        const ice = site.ice.filter(t => t.rezzed)
        const picked = yield* selectCards(g, 'corp', msg('Derez ice protecting {0}', serverName(site.label)), ice, 2, {
          focus: p, purpose: 'derez', verb: 'Derez',
          hint: msg('Choose any 2 rezzed ice on this server.'),
        })
        for (const t of picked) yield* derez(g, t)
        delete p.marks.used
      }),
    },
  },
  see_how_they_run: { score: bruise },
  sisyphus_protocol: {
    turnLimits: [turnLimit('Repeat encounter')],
    scoreEffect: 'corp',
    when: {
      passIce: (g, p, t) =>
        !!t &&
        (t.rezzed || !!g.run?.flags['bypassedRezzed:' + t.uid]) &&
        (g.subtype(t, 'code gate') || g.subtype(t, 'sentry')) &&
        once(g, p),
    },
    on: {
      passIce: orderAs(g => g.money('corp') || g.corp.hand.length ? undefined : 'unavailable', function* (g, p, t) {
        p.marks.used = g.serial
        const opts = [
          { value: 'decline', ...labeled(msg('Decline')) },
          ...(g.money('corp') ? [{ value: 'pay', ...labeled(msg('Pay 1 credit')) }] : []),
          ...(g.corp.hand.length ? [{ value: 'trash', ...labeled(msg('Trash from HQ')) }] : []),
        ]
        if (opts.length === 1) return
        const choice = opts[yield* g.choose('corp', msg('Encounter {0} again?', cardName(t!.card.title)), opts, p, 'mode')]
        if (choice.value === 'decline') return
        if (choice.value === 'trash') yield* g.trash((yield* g.pick(
          'corp',
          msg('Trash from HQ'),
          g.corp.hand,
          false,
          undefined,
          { purpose: 'trash' },
        ))!)
        else yield* g.fund('corp', 1)
        if (t?.rezzed) yield* g.encounterIce(t)
      }),
    },
  },
  kingmaking: {
    score: function* (g, p) {
      yield* g.draw('corp', yield* g.choose('corp', msg('How many cards?'),
        ['0', '1', '2', '3'].map(value => ({ value, ...labeled(msg(value)) })), p, 'draw'))
      const t = yield* g.pick(
        'corp',
        msg('Add an agenda to your score area'),
        g.corp.hand.filter((t) => t.card.type === 'agenda' && (t.card.points ?? 0) <= 1),
        true,
        p,
      )
      if (t) g.addToScore(t)
    },
  },
  stoke_the_embers: {
    ai: { outsideHQBonus },
    score: function* (g, p) {
      yield* advance(1)(g, p)
      yield* g.gainFrom(p, 3)
    },
    install: orderAs((_g, p) => p.marks.notHQ ? undefined : 'inert', function* (g, p) {
      if (p.marks.notHQ && (yield* g.yes('corp', msg('Reveal Stoke the Embers?'), p))) {
        g.revealCards('corp', [p])
        yield* advance(outsideHQBonus.counters)(g, p)
        yield* g.gainFrom(p, outsideHQBonus.credits)
      }
    }),
  },
  eminent_domain: {
    handAbilities: handAbility(function* (g, p) {
      const t = yield* g.pick(
        'corp',
        msg('Install and rez with 5 credits off'),
        installRez(g, g.corp.hand),
        false,
        p,
        { purpose: 'install' },
      )
      if (t) yield* g.installAndRez(t, 5)
    }),
    score: function* (g, p) {
      if (yield* g.yes('corp', msg('Search R&D to install and rez a card?'), p)) {
        const t = yield* g.pick(
          'corp',
          msg('Install and rez for free'),
          installRez(g, g.corp.deck),
          true,
          p,
          { purpose: 'install' },
        )
        g.shuffle('corp')
        if (t) yield* free(g, t)
      }
    },
  },
  the_basalt_spire: {
    turnLimits: [agendaLimit('Archives recovery')],
    smartStop: ctx => ctx.window === 'end-window' || corpTiming.approachingCentral(ctx) ||
      corpTiming.approachShortfall(ctx, 'cards'),

    score: count(2),
    steal: orderAs(g => g.corp.discard.length ? 'recover' : 'unavailable', function* (g, p) {
      if (g.corp.discard.length && (yield* g.yes('corp', msg('Recover a card?'), p))) yield* take(g, p)
    }),
    abilities: paid(
      'Trash top of R&D and recover a card',
      msg('Trash top'),
      function* (g, p) {
        yield* g.trash(g.corp.deck[0])
        yield* take(g, p)
      },
      (g, p) => once(g, p) && g.corp.deck.length > 0,
    ),
  },
}
