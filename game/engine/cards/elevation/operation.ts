import type { Definition, Game, Piece } from '../../api.ts'
import { prevented, priced } from '../../pieces.ts'
import { choosePrints } from '../../api.ts'
import {
  C,
  R,
  advance,
  advanceable,
  amounts,
  drawWarning,
  gain,
  hasTag,
  ice,
  install,
  installRemote,
  modes,
  number,
  reveal,
  threat,
  types,
} from '../shared/events.ts'

const canPlayMeasuredResponse = (g: Game) => threat(g) >= 4 && !!g.flags.lastSuccess
const preventionCost = 8

export const operationCards: Record<string, Definition> = {
  nanomanagement: {
    play: function* (g, p) {
      g.changeClicks('corp', 2, p)
    },
  },
  top_down_solutions: {
    play: function* (g) {
      yield* g.draw(C, 2)
      if (yield* install(g, C, g.corp.hand)) yield* install(g, C, g.corp.hand)
    },
  },
  peer_review: {
    play: function* (g, p) {
      const q = yield* g.pick(C, 'Keep one card hidden', g.corp.hand)
      reveal(
        g,
        g.corp.hand.filter((t) => t !== q),
      )
      yield* g.gainFrom(p, 7)
      yield* installRemote(g, g.corp.hand)
    },
  },
  bigger_picture: {
    canPlay: hasTag,
    play: function* (g, p) {
      if (
        !(yield* g.choose(
          C,
          'Add a tag or take credits from the Runner?',
          [
            { value: 'tag', label: 'Give 1 tag' },
            { value: 'take', label: 'Remove tags · take up to 5₡ each' },
          ],
          p,
          'mode',
        ))
      )
        yield* g.tag(1)
      else {
        const choices = amounts(g.runner.tags).map(a => ({
          ...a, label: a.mode === 0 ? 'Keep all tags'
            : 'Remove ' + a.mode + ' · take ' + Math.min(g.runner.credits, 5 * a.mode) + '₡',
        }))
        const n = yield* g.choose(C, 'How many tags will you remove?', choices, undefined, 'removeTags')
        yield* g.removeTags(n, p)
        const before = g.runner.credits
        g.gain(R, -5 * n)
        yield* g.gainFrom(p, before - g.runner.credits)
      }
    },
  },
  ip_enforcement: {
    variableCost: (g, p, mod) =>
      number(
        g,
        C,
        'Pay X credits and remove X tags',
        Math.min(g.runner.tags, g.money(C, 'play', p) - mod),
        'recoverAgenda',
      ),
    payExtra: function* (g, p) {
      yield* g.removeTags(p.marks.x, p)
    },
    play: function* (g, p) {
      const n = p.marks.x
      const q = yield* g.pick(
        C,
        'Install a stolen agenda',
        g.runner.scored.filter((t) => t.card.points === n),
        false,
        undefined,
        { purpose: 'install' },
      )
      if (q) {
        yield* g.uninstall(q, 'other')
        yield* g.install(q)
        if (g.runner.tags) g.placeAdvancement(q, 1, p)
      }
    },
  },
  touch_ups: {
    play: function* (g, p) {
      const q = yield* g.pick(
        C,
        'Place 2 advancement counters',
        g.installed(C).filter(advanceable),
        false,
        undefined,
        { purpose: 'advance' },
      )
      if (!q) return
      g.placeAdvancement(q, 2, p)
      const type = types[yield* g.choose(C, 'Choose a Runner card type', types)]
      reveal(g, g.runner.hand)
      // Revealed cards are known for this choice, without making the grip public afterwards.
      const candidates = g.runner.hand.filter((c) => c.card.type === type)
      const chosen: Piece[] = []
      while (chosen.length < 2 && candidates.length) {
        const hint = chosen.length ? chosen[0].card.title + ' selected. Choose one more or finish.' : undefined
        const i = yield* choosePrints(C, 'Shuffle up to 2 cards into the stack?', candidates, undefined,
          chosen.length ? 'Shuffle 1' : 'Shuffle none', { hint })
        if (i === candidates.length) break
        chosen.push(candidates.splice(i, 1)[0])
      }
      for (const card of chosen) g.move(card, 'deck')
      if (chosen.length) g.shuffle(R, { from: 'hand', count: chosen.length })
    },
  },
  key_performance_indicators: {
    play: function* (g, p) {
      yield* modes(g, p, 2, {
        'draw-and-shuffle': {
          label: 'Draw 1, then shuffle 1 from HQ into R&D',
          warning: drawWarning(g, 1),
          effect: function* (g) {
            yield* g.draw(C, 1)
            const q = yield* g.pick(C, 'Choose 1 card in HQ to shuffle into R&D', g.corp.hand, false, undefined, { purpose: 'recycle', verb: 'Shuffle in' })
            if (q) {
              g.move(q, 'deck')
              g.shuffle(C, { from: 'hand', count: 1 })
            }
          },
        },
        'install-ice-for-free': {
          label: 'Install ice from HQ for free',
          warning: () => g.corp.hand.some(t => ice(t) && g.canInstall(t, Infinity)) ? undefined : 'No eligible ice',
          effect: function* (g) {
            yield* install(g, C, g.corp.hand.filter(ice), Infinity, false)
          },
        },
        'place-1-advancement-counter': {
          label: 'Place 1 advancement',
          warning: () => g.installed(C).some(advanceable) ? undefined : 'No target',
          effect: advance(1),
        },
        'gain-2-credits': { label: 'Gain 2₡', effect: gain(C, 2) },
      })
    },
  },
  measured_response: {
    canPlay: canPlayMeasuredResponse,
    damageThreat: {
      applies: g => canPlayMeasuredResponse(g) && g.runner.hand.length < 4,
      preventCost: preventionCost,
    },
    play: function* (g, p) {
      if (g.money(R) >= preventionCost && (yield* g.yes(R, {
        prompt: 'Prevent 4 meat damage? You have ' + g.runner.hand.length + ' in grip.',
        yes: 'Pay ' + preventionCost + '₡', no: g.runner.hand.length < 4 ? 'Take 4 · flatline' : 'Take 4',
      }, p))) {
        yield* g.fund(R, preventionCost)
        prevented(g, p, 'Prevented 4 meat damage', R)
      } else yield* g.damage(4, 'meat', p)
    },
  },
  petty_cash: {
    canPlay: (g) => !g.flags.acted,
    play: function* (g, p) {
      yield* g.gainFrom(p, 5)
      if (p.marks.replay) g.changeClicks('corp', 1, p)
    },
    discardAbilities: (g, p) =>
      g.canPlay(p) && g.corp.clicks > 0
        ? [
            priced({
              kind: 'play',
              card: p.uid,
              id: p.id,
              dynamic: 'discard-action',
              label: 'Play Petty Cash from Archives',
              exec: function* () {
                g.spendClicks('corp', 1, p)
                yield* g.play(p, true)
              },
            }, g.playCost(p)),
          ]
        : [],
  },
}
