import { joinMessages, labeled, msg, serverName } from '../../messages.ts'
import * as L from '../../logMessages.ts'
import { trashFromHand } from '../shared/selection.ts'
import { cards } from '../../../catalog.ts'
import { prevented, printed } from '../../pieces.ts'
import type { Definition, Game, Piece } from '../../api.ts'
import { orderAs, choosePrints } from '../../api.ts'
import {
  C,
  R,
  agenda,
  central,
  defended,
  draw,
  drawWarning,
  gain,
  ice,
  install,
  installRemote,
  modes,
  number,
  remove,
  psi,
  resolveTrace,
  reveal,
  search,
  site,
  stolen,
  types,
} from '../shared/events.ts'

const archiveInstall = { from: 'archives', counters: 2, trashFromHQ: true } as const
const lockdown = (g: Game) => !g.activeCards(C).some((c) => c.card.subtypes.includes('lockdown'))
const canPlayCompleteImage = (g: Game) => g.runner.points >= 3 && !!g.flags.lastSuccess

export const operationCards: Record<string, Definition> = {
  fully_operational: {
    ai: { protectedRemotePayoff: 'economy' },
    play: function* (g, p) {
      const options = {
        'gain-2-credits': { ...labeled(msg('Gain 2₡')), effect: gain(C, 2) },
        'draw-2-cards': { ...labeled(msg('Draw 2 cards')), warning: drawWarning(g, 2), effect: draw(C, 2) },
      }
      yield* modes(g, p, 1, options, {
        first: msg('Choose once, then once per remote with ice and a card in its root'),
        repeatAfterFirst: () => defended(g),
      })
    },
  },
  red_level_clearance: {
    play: function* (g, p) {
      yield* modes(g, p, 2, {
        'gain-2-credits': { ...labeled(msg('Gain 2₡')), effect: gain(C, 2) },
        'draw-2-cards': { ...labeled(msg('Draw 2 cards')), warning: drawWarning(g, 2), effect: draw(C, 2) },
        'gain-1-click': {
          ...labeled(msg('Gain 1 click')),
          effect: function* (g) {
            g.changeClicks('corp', 1, p)
          },
        },
        'install-a-non-agenda': {
          ...labeled(msg('Install a non-agenda from HQ')),
          warning: () => g.corp.hand.some(t => !agenda(t) && g.canInstall(t)) ? undefined : msg('Nothing to install'),
          effect: function* (g) {
            yield* install(
              g,
              C,
              g.corp.hand.filter((t) => !agenda(t)),
              0,
              false,
            )
          },
        },
      })
    },
  },
  complete_image: {
    canPlay: canPlayCompleteImage,
    damageThreat: { applies: canPlayCompleteImage },
    play: function* (g, p) {
      // The menu comes from the public library, never the actual opponent list.
      const all = Object.values(cards).filter((c) => c.side === R && c.type !== 'identity')
      for (;;) {
        const c = all[yield* choosePrints(C, msg('Name a card'), all, p)]
        g.log(L.corp(L.text('Corp names {card}', { card: L.card(c.title) })))
        if (!(yield* g.damage(1, 'net', p)).some((q) => q.id === c.id)) break
      }
    },
  },
  focus_group: {
    canPlay: (g) => !!g.flags.lastSuccess,
    play: function* (g, p) {
      const type = types[yield* g.choose(C, msg('Choose a Runner card type'),
        types.map(value => ({ value, ...labeled(msg(value)) })))]
      reveal(g, g.runner.hand)
      const n = yield* number(
        g,
        C,
        msg('Pay for how many advancements?'),
        Math.min(g.corp.credits, g.runner.hand.filter((q) => q.card.type === type).length),
      )
      if (!n) return
      const q = yield* g.pick(
        C,
        msg('Place {0} advancement counters', n),
        [...g.installed(C), ...g.rig],
        false,
        undefined,
        { purpose: 'advance' },
      )
      if (q) {
        yield* g.fund(C, n)
        g.placeAdvancement(q, n, p)
      }
    },
  },
  game_over: {
    canPlay: stolen,
    play: function* (g, p) {
      const groups = types.map(type => g.rig.filter(q => printed(q)?.type === type && !g.subtype(q, 'icebreaker')))
      const index = yield* g.choose(C,
        msg('Game Over · Trash which type? Icebreakers are safe. The Runner can pay 3₡ per card to save it.'),
        types.map((type, i) => ({ value: type, mode: type, ...labeled(joinMessages([msg(type), msg('{0}', groups[i].length)])) })),
      )
      const type = types[index]
      const group = type === 'hardware' ? msg('hardware') : type === 'resource' ? msg('resources')
        : type === 'event' ? msg('events') : msg('programs')
      const targets = groups[index]
      const spared: Piece[] = []
      while (g.money(R) >= 3) {
        const q = yield* g.pick(
          R,
          msg('Game Over · Save any {0} for 3₡ each?', group),
          targets.filter((t) => !spared.includes(t)),
          true,
          undefined,
          {
            verb: 'Pay 3₡',
            hint: msg('Pay as you choose. Any you don’t save are trashed. Icebreakers are safe.'),
            progress: { picked: spared.map(t => t.uid), limit: targets.length },
            declineLabel: msg('Trash {0} remaining', targets.length - spared.length),
          },
        )
        if (!q) break
        yield* g.fund(R, 3, { receipt: 'included' })
        spared.push(q)
        prevented(g, p, L.text('Runner saved {card} for {credits}', { card: L.card(q.card.title), credits: L.credits(3) }), R)
      }
      yield* g.trashMany(
        targets.filter((t) => !spared.includes(t) && t.zone === 'installed'),
        C,
      )
      yield* g.badPublicity(1)
    },
  },
  secure_and_protect: {
    play: function* (g) {
      const q = yield* g.pick(C, msg('Search R&D for ice'), g.corp.deck.filter(ice), true, undefined, {
        verb: 'Reveal', hint: msg('Then choose a central server and install this ice for {0}₡ less.', 3),
      })
      if (q) g.move(q, 'other')
      g.shuffle(C)
      if (q) {
        g.revealCards(C, [q])
        const sites = central.map((id) => g.servers.find((s) => s.id === id)!)
        yield* g.install(q, yield* g.installDestination(q, msg('Protect a central'), sites, 3), 3)
      }
    },
  },
  next_activation_command: {
    canPlay: lockdown,
    mod: { strength: (_g, _p, t) => (t && ice(t) ? 2 : 0), nonBreaker: () => 1 },
  },
  scapenet: {
    canPlay: (g) => !!g.flags.lastSuccess,
    play: function* (g, p) {
      if (!(yield* resolveTrace(g, p, 7, msg('Remove 1 installed chip or virtual card from the game')))) return
      const q = yield* g.pick(
        C,
        msg('Remove a chip or virtual card'),
        g.rig.filter((t) => g.subtype(t, 'chip') || g.subtype(t, 'virtual')),
      )
      if (q) yield* g.uninstall(q, 'removed')
    },
  },
  hyoubu_precog_manifold: {
    choice: (g, p) => {
      const site = g.servers.find(s => p.marks[s.id])
      if (site) return { server: site.id, effect: msg('On success here, play a psi game. Different bids end the run.') }
    },
    canPlay: lockdown,
    play: function* (g, p) {
      const s =
        g.servers[
          yield* g.choose(
            C,
            msg('Choose a server'),
            g.servers.map((s) => ({ value: s.id, ...labeled(serverName(s.label)) })),
            undefined,
            'targetServer',
          )
        ]
      p.marks[s.id] = 1
      g.log(L.corp(L.text('Corp selects {server}', { server: L.server(s) })))
    },
    when: { success: (g, p) => !!p.marks[g.run!.server] },
    on: {
      success: function* (g, p) {
        if (yield* psi(g, p, { match: msg('Run continues'), differ: msg('End the run before access') })) g.endRun()
      },
    },
  },
  kakurenbo: {
    ai: { advancedInstall: archiveInstall },
    play: function* (g, p) {
      yield* trashFromHand(g, p, Infinity, {
        optional: true,
        hint: msg('All of Archives turns facedown. Then you may install a card from there with 2 advancement counters.'),
      })
      for (const t of g.corp.discard.slice()) {
        t.faceup = false
        g.move(t, 'discard')
      }
      const q = yield* installRemote(g, g.corp.discard, msg('The card gets 2 advancement counters. Then Kakurenbo leaves the game.'))
      if (q) g.placeAdvancement(q, archiveInstall.counters, p)
      remove(g, p)
    },
  },
  sync_rerouting: {
    canPlay: lockdown,
    on: {
      runStart: function* (g, p) {
        if (g.money(R) >= 4 && (yield* g.yes(R, msg('Pay 4 credits to avoid 1 tag?'), p)))
          yield* g.fund(R, 4, { reason: 'avoidTag' })
        else yield* g.tag(1)
      },
    },
  },
  argus_crackdown: {
    canPlay: lockdown,
    on: {
      success: orderAs(g => site(g)?.ice.length ? undefined : 'noTargets', function* (g, p) {
        if (site(g)?.ice.length) yield* g.damage(2, 'meat', p)
      }),
    },
  },
  napd_cordon: {
    canPlay: lockdown,
    mod: { stealCost: (_g, _p, t) => 4 + 2 * (t?.counters.advancement ?? 0) },
  },
  digital_rights_management: {
    canPlay: (g) => g.serial > 1 && !g.flags.lastHQ,
    play: function* (g) {
      g.flags.noScore = 1
      yield* search(g, C, agenda)
      yield* installRemote(g, g.corp.hand)
    },
  },
}
