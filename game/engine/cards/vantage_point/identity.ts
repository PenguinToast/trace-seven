import { publicQuestion } from '../../publicQuestion.ts'
import { ask, cardRule } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, joinMessages, msg } from '../../messages.ts'
import { describe } from '../../actionTerms.ts'
import { publicCard } from '../../projection.ts'
import { orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { C, R, central, first, identityAbility, look, type } from '../shared/characters.ts'

const inspectTop: Effect = orderAs(g => g.corp.deck.length ? 'soloChoice' : 'noTargets', function* (g, p, hardware) {
  look(g, p, g.corp.deck.slice(0, 1), publicCard(hardware) ? { publicCount: true } : undefined)
})

const drawAndUntag: Effect = function* (g, p) {
  return yield* virtualIntelligencePIYouCanCallMeVicRule.resolve({ g, p }, g.draw(R, 1))
}

const chooseCampus = publicQuestion({ card: 'melies_u_only_the_brightest', choose: 'secret-campus' }, {
  order: g => g.active === C ? 'assignment' : 'fixed',
  canAsk: g => g.active === C,
  otherwise: function* (_g, p) {
    p.marks.face = 0
    delete p.marks.secret
  },
  offer: ({ g, p }) => g.choose(
    C,
    msg('Secretly choose a campus'),
    p.card.faces.map((f, i) => {
      const effect = cardName({ id: p.id, title: f.title, face: i + 1 })
      const detail = msg((['HQ', 'R&D', 'Archives'] as const)[i])
      return { value: i, mode: central[i], ...describe(joinMessages([effect, detail]), { effect, detail }) }
    }),
    p,
  ),
  resolve: function* ({ p }, campus): Flow { p.marks.secret = campus + 1 },
})

export const identityCards: Record<string, Definition> = {
  virtual_intelligence_p_i_you_can_call_me_vic: {
    runnerPayoff: { draw: true },
    paidIdentity: { face: 0, effect: drawAndUntag },
    ...identityAbility(
      'virtual_intelligence_p_i_you_can_call_me_vic',
      { caption: 'Draw 1 · −1 tag', clickCost: 1, creditCost: 1, oncePerTurn: true },
      { effect: msg('Draw 1 · −1 tag') },
      drawAndUntag,
    ),
  },
  hiram_0mission_svensson_shadow_of_the_past: {
    ai: { rdTop: 'look' },
    when: {
      install: (g, p, t) => type(t, 'hardware'),
      trash: (g, p, t) => !t?.marks.byCorp && !t?.marks.byGame && type(t, 'hardware'),
    },
    on: { install: inspectTop, trash: inspectTop },
  },
  melies_u_only_the_brightest: {
    choice: (_g, p) => {
      if (p.marks.secret && !p.marks.face) return {
        server: central[p.marks.secret - 1], secret: true,
        effect: msg('Secret campus. If the first successful central run is here, you may trash the top of R&D to recover a card.'),
      }
    },
    when: {
      success: (g, p) => !p.marks.face && central.includes(g.run!.server),
      actionEnd: (g, p) => g.active === R && !p.marks.face,
    },
    on: {
      turnEnd: chooseCampus,
      success: function* (g, p) {
        p.marks.face = p.marks.secret || 1
        g.disclose()
        g.logBoard({ kind: 'flip', uid: p.uid }, L.event(L.text('Méliès flips to {card}', { card: L.card(p) })))
        if (g.run!.server !== central[p.marks.face - 1] || !g.corp.deck.length) return
        const top = g.corp.deck[0]
        return yield* meliesTrash({ g, p, top })
      },
      actionEnd: orderAs('fixed', function* (g) {
        g.gain(C, 1)
      }),
    },
  },
  editorial_division_ad_nihilum: first('R&D search', 'badPub', function* (g, p) {
    return yield* editorialSearch({ g, p })
  }),
}

const virtualIntelligencePIYouCanCallMeVicRule = cardRule('virtual_intelligence_p_i_you_can_call_me_vic', function* ({ g, p }: { g: Game; p: Piece }): Flow {
  yield* g.removeTags(1, p)
}, { owns: child => child.draw })

const meliesTrash = ask({ card: 'melies_u_only_the_brightest', choose: 'trash-top-card-of-rd' },
  ({ g, top }: { g: Game; p: Piece; top: Piece }) => g.yes(C, msg('Trash {0} from R&D?', cardName(top)), top),
  function* ({ g, p, top }, answer): Flow {
    if (answer) {
      return yield* meliesUOnlyTheBrightestRule.resolve({ g, p }, g.trash(top))
    }
  })

const editorialSearch = ask({ card: 'editorial_division_ad_nihilum', choose: 'search-rd' },
  ({ g, p }: CardContext) => g.yes(C, msg('Search R&D?'), p),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      return yield* editorialReveal({ g, p })
    }
  })

const meliesUOnlyTheBrightestRule = cardRule('melies_u_only_the_brightest', function* ({ g, p }: CardContext): Flow {
    return yield* meliesRecoveryTarget({ g, p })
  }, child => child.trash)

const editorialReveal = ask({ card: 'editorial_division_ad_nihilum', choose: 'card-to-reveal-from-rd' },
  ({ g, p }: CardContext) => g.pick(
    C,
    msg('Reveal a card'),
    g.corp.deck.filter(
      (c) => !type(c, 'agenda') && (type(c, 'black ops') || type(c, 'gray ops') || type(c, 'liability')),
    ),
    true,
    p,
  ),
  function* ({ g }, c): Flow {
    if (c) {
      g.revealCards('corp', [c])
      g.move(c, 'hand')
    }
    g.shuffle(C)
  })

const meliesRecoveryTarget = ask({ card: 'melies_u_only_the_brightest', choose: 'card-to-return-to-hq' },
  ({ g, p }: CardContext) => g.pick(C, msg('Return a card to HQ'), g.corp.discard, false, p, { purpose: 'recover' }),
  function* ({ g }, t): Flow {
    if (t) g.move(t, 'hand')
  })
