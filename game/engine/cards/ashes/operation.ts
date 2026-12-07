import { after, follow, question, request } from '../../effects.ts'
import { joinMessages, labeled, msg, serverName } from '../../messages.ts'
import * as L from '../../logMessages.ts'
import { trashFromHand } from '../shared/selection.ts'
import { cards } from '../../../catalog.ts'
import { prevented, printed } from '../../pieces.ts'
import { choosePrint, orderAs } from '../../api.ts'
import type { Decision, Definition, Flow, Game, Piece } from '../../api.ts'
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
  defineModes,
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
      yield* fullyOperationalModes(g, p, 1, {
        first: msg('Choose once, then once per remote with ice and a card in its root'),
      })
    },
  },
  red_level_clearance: {
    play: function* (g, p) {
      yield* redLevelClearanceModes(g, p, 2)
    },
  },
  complete_image: {
    canPlay: canPlayCompleteImage,
    damageThreat: { applies: canPlayCompleteImage },
    play: function* (g, p) {
      return yield* nameRunnerCard(g, p)
    },
  },
  focus_group: {
    canPlay: (g) => !!g.flags.lastSuccess,
    play: function* (g, p) {
      return yield* follow(g.choose(C, msg('Choose a Runner card type'),
        types.map(value => ({ value, ...labeled(msg(value)) }))), focusGroupChooseAmount, { g, p })
    },
  },
  game_over: {
    canPlay: stolen,
    play: function* (g, p) {
      const groups = types.map(type => g.rig.filter(q => printed(q)?.type === type && !g.subtype(q, 'icebreaker')))
      return yield* follow(g.choose(C,
        msg('Game Over · Trash which type? Icebreakers are safe. The Runner can pay 3₡ per card to save it.'),
        types.map((type, i) => ({ value: type, mode: type, ...labeled(joinMessages([msg(type), msg('{0}', groups[i].length)])) })),
      ), gameOverChooseTargets, { g, p, groups })
    },
  },
  secure_and_protect: {
    play: function* (g) {
      return yield* follow(g.pick(C, msg('Search R&D for ice'), g.corp.deck.filter(ice), true, undefined, {
        verb: 'Reveal', hint: msg('Then choose a central server and install this ice for {0}₡ less.', 3),
      }), secureChooseCentral, { g })
    },
  },
  next_activation_command: {
    canPlay: lockdown,
    mod: { strength: (_g, _p, t) => (t && ice(t) ? 2 : 0), nonBreaker: () => 1 },
  },
  scapenet: {
    canPlay: (g) => !!g.flags.lastSuccess,
    play: function* (g, p) {
      return yield* follow(resolveTrace(g, p, 7, msg('Remove 1 installed chip or virtual card from the game')), scapenetChooseTarget, { g })
    },
  },
  hyoubu_precog_manifold: {
    choice: (g, p) => {
      const site = g.servers.find(s => p.marks[s.id])
      if (site) return { server: site.id, effect: msg('On success here, play a psi game. Different bids end the run.') }
    },
    canPlay: lockdown,
    play: function* (g, p) {
      return yield* follow(g.choose(
            C,
            msg('Choose a server'),
            g.servers.map((s) => ({ value: s.id, ...labeled(serverName(s.label)) })),
            undefined,
            'targetServer',
          ), manifoldMarkServer, { g, p })
    },
    when: { success: (g, p) => !!p.marks[g.run!.server] },
    on: {
      success: function* (g, p) {
        return yield* follow(psi(g, p, { match: msg('Run continues'), differ: msg('End the run before access') }), manifoldEndRun, { g })
      },
    },
  },
  kakurenbo: {
    ai: { advancedInstall: archiveInstall },
    play: function* (g, p) {
      return yield* follow(trashFromHand(g, p, Infinity, {
        optional: true,
        hint: msg('All of Archives turns facedown. Then you may install a card from there with 2 advancement counters.'),
      }), kakurenboInstall, { g, p })
    },
  },
  sync_rerouting: {
    canPlay: lockdown,
    on: {
      runStart: function* (g, p) {
        if (g.money(R) < 4) return yield* g.tag(1)
        return yield* follow(g.yes(R, msg('Pay 4 credits to avoid 1 tag?'), p), reroutingPayment, { g })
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
      return yield* follow(search(g, C, agenda), drmInstallRemote, { g })
    },
  },
}

const focusGroupChooseAmount = after('focus_group', 'choose-amount',
  function* ({ g, p }: { g: Game; p: Piece }, answer: number): Flow {
    const type = types[answer]
    reveal(g, g.runner.hand)
    return yield* follow(number(
      g,
      C,
      msg('Pay for how many advancements?'),
      Math.min(g.corp.credits, g.runner.hand.filter((q) => q.card.type === type).length),
    ), focusGroupChooseTarget, { g, p })
  })

const gameOverChooseTargets = after('game_over', 'choose-targets',
  function* ({ g, p, groups }: { g: Game; p: Piece; groups: Piece[][] }, index: number): Flow {
    const type = types[index]
    const group = type === 'hardware' ? msg('hardware') : type === 'resource' ? msg('resources')
      : type === 'event' ? msg('events') : msg('programs')
    return yield* saveGameOverCards({ g, p, group, targets: groups[index], spared: [] })
  })

type GameOver = { g: Game; p: Piece; group: L.Message; targets: Piece[]; spared: Piece[] }

function* saveGameOverCards(state: GameOver): Flow {
  const { g, group, targets, spared } = state
  if (g.money(R) < 3) return yield* trashGameOverCards(state)
  return yield* follow(g.pick(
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
  ), gameOverSave, state)
}

const gameOverSave = after('game_over', 'pay-to-save',
  function* (state: GameOver, q?: Piece): Flow {
    if (!q) return yield* trashGameOverCards(state)
    return yield* follow(state.g.fund(R, 3, { receipt: 'included' }), gameOverPaid, { state, q })
  })

const gameOverPaid = after('game_over', 'save-card',
  function* ({ state, q }: { state: GameOver; q: Piece }): Flow {
    state.spared.push(q)
    prevented(state.g, state.p, L.text('Runner saved {card} for {credits}', { card: L.card(q.card.title), credits: L.credits(3) }), R)
    return yield* saveGameOverCards(state)
  })

function* trashGameOverCards({ g, targets, spared }: GameOver): Flow {
  return yield* follow(g.trashMany(
    targets.filter((t) => !spared.includes(t) && t.zone === 'installed'),
    C,
  ), gameOverTakePublicity, { g })
}

const secureChooseCentral = after('secure_and_protect', 'choose-central',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) g.move(q, 'other')
    g.shuffle(C)
    if (q) {
      g.revealCards(C, [q])
      const sites = central.map((id) => g.servers.find((s) => s.id === id)!)
      return yield* follow(g.installDestination(q, msg('Protect a central'), sites, 3), secureInstall, { g, q })
    }
  })

const scapenetChooseTarget = after('scapenet', 'choose-target',
  function* ({ g }: { g: Game }, answer: boolean): Flow {
    if (!answer) return
    return yield* follow(g.pick(
      C,
      msg('Remove a chip or virtual card'),
      g.rig.filter((t) => g.subtype(t, 'chip') || g.subtype(t, 'virtual')),
    ), scapenetRemoveCard, { g })
  })

const manifoldMarkServer = after('hyoubu_precog_manifold', 'mark-server',
  function* ({ g, p }: { g: Game; p: Piece }, answer: number): Flow {
    const s = g.servers[answer]
    p.marks[s.id] = 1
    g.log(L.corp(L.text('Corp selects {server}', { server: L.server(s) })))
  })

const manifoldEndRun = after('hyoubu_precog_manifold', 'end-run',
  function* ({ g }: { g: Game }, answer: boolean): Flow {
    if (answer) g.endRun()
  })

const kakurenboInstall = after('kakurenbo', 'install',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    for (const t of g.corp.discard.slice()) {
      t.faceup = false
      g.move(t, 'discard')
    }
    return yield* follow(installRemote(g, g.corp.discard, msg('The card gets 2 advancement counters. Then Kakurenbo leaves the game.')), kakurenboAdvance, { g, p })
  })

const drmInstallRemote = after('digital_rights_management', 'install-remote',
  function* ({ g }: { g: Game }): Flow {
    yield* installRemote(g, g.corp.hand)
  })

const focusGroupChooseTarget = after('focus_group', 'choose-target',
  function* ({ g, p }: { g: Game; p: Piece }, n: number): Flow {
    if (!n) return
    return yield* follow(g.pick(
      C,
      msg('Place {0} advancement counters', n),
      [...g.installed(C), ...g.rig],
      false,
      undefined,
      { purpose: 'advance' },
    ), focusGroupPay, { g, p, n })
  })

const gameOverTakePublicity = after('game_over', 'take-publicity',
  function* ({ g }: { g: Game }): Flow {
    yield* g.badPublicity(1)
  })

const secureInstall = after('secure_and_protect', 'install',
  function* ({ g, q }: { g: Game; q: Piece }, answer: string): Flow {
    yield* g.install(q, answer, 3)
  })

const scapenetRemoveCard = after('scapenet', 'remove-card',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) yield* g.uninstall(q, 'removed')
  })

const kakurenboAdvance = after('kakurenbo', 'advance',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) g.placeAdvancement(q, archiveInstall.counters, p)
    remove(g, p)
  })

const focusGroupPay = after('focus_group', 'pay',
  function* ({ g, p, n }: { g: Game; p: Piece; n: number }, q: Piece | undefined): Flow {
    if (q) return yield* follow(g.fund(C, n), focusGroupAdvance, { g, p, q, n })
  })

const focusGroupAdvance = after('focus_group', 'advance',
  function* ({ g, p, q, n }: { g: Game; p: Piece; q: Piece; n: number }): Flow {
    g.placeAdvancement(q, n, p)
  })

// Rebuild the public catalogue at the question. Neither a deck list nor
// hundreds of print references belong to a pending naming effect.
const runnerLibrary = question('complete_image', 'name-card', ({ p }: { p: Piece }) =>
  choosePrint.open({
    side: C, prompt: msg('Name a card'), focus: p,
    prints: Object.values(cards).filter(c => c.side === R && c.type !== 'identity'),
  }), true)

function* nameRunnerCard(g: Game, p: Piece): Flow {
  return yield* follow(request(runnerLibrary, { p }), completeImageName, { g, p })
}

const completeImageName = after('complete_image', 'damage',
  function* ({ g, p }: { g: Game; p: Piece }, { decision, index }: { decision: Decision; index: number }): Flow {
    const id = decision.options[index].id!
    g.log(L.corp(L.text('Corp names {card}', { card: L.card(cards[id].title) })))
    return yield* follow(g.damage(1, 'net', p), completeImageHit, { g, p, id })
  })

const completeImageHit = after('complete_image', 'check-hit',
  function* ({ g, p, id }: { g: Game; p: Piece; id: string }, damaged: Piece[]): Flow {
    if (damaged.some(q => q.id === id)) return yield* nameRunnerCard(g, p)
  })

const reroutingPayment = after('sync_rerouting', 'avoid-tag',
  function* ({ g }: { g: Game }, pay: boolean): Flow {
    if (pay) yield* g.fund(R, 4, { reason: 'avoidTag' })
    else yield* g.tag(1)
  })

const fullyOperationalModes = defineModes('fully_operational', (g, p) => ({
  'gain-2-credits': { ...labeled(msg('Gain 2₡')), effect: gain(C, 2) },
  'draw-2-cards': { ...labeled(msg('Draw 2 cards')), warning: drawWarning(g, 2), effect: draw(C, 2) },
}), defended)

const redLevelClearanceModes = defineModes('red_level_clearance', (g, p) => ({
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
}))
