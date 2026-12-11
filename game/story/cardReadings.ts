// Regions on the upright System Gateway printings in the game's library.
// [left, top, width, height] in percent. These notes never decide a move.
type Box = [number, number, number, number]
export type Note = {
  label: string
  boxes: Box[]
  help: string
  cue?: string
  excerpt?: { line: number } | { quote: string } | 'all' | 'zoom'
}
const price: Box = [4, 2, 20, 15]
const programCost: Box = [4, 2, 20, 20]

export const cardReadings = {
  hedge_fund: {
    cost: {
      label: 'Cost', cue: 'Pay 5[credit] · Gain 9[credit]', boxes: [[3, 1, 19, 15], [11, 60, 19, 5]],
      help: 'The circled 5 is the cost. You need 5 credits to play Hedge Fund. Then you gain 9. You come out 4 credits ahead.',
    },
    type: {
      label: 'Type', boxes: [[11, 54, 26, 5]],
      help: 'An operation is a one-use Corp card. Spend a click to play it. After it takes effect it goes to Archives, the Corp’s discard pile.',
    },
  },
  sure_gamble: {
    cost: {
      label: 'Cost', boxes: [price, [8, 66, 20, 5]], cue: 'Pay 5[credit] · Gain 9[credit]',
      help: 'The top-left 5 is the play cost in credits. You need all 5 up front. Playing the card from your hand also takes 1 click.',
    },
    type: {
      label: 'Type', boxes: [[8, 60, 16, 5]],
      help: 'Event tells you how to use this card. Follow its instructions once, then put it in your discard pile, the heap.',
    },
    effect: {
      label: 'Effect', boxes: [[8, 66, 20, 5]], excerpt: 'zoom',
      help: '“Gain 9” followed by the gem means take 9 credits. Start with 5, pay 5, then take 9. You finish with 9, a profit of 4.',
    },
    flavor: {
      label: 'Story', boxes: [[8, 72, 80, 11]],
      help: 'The italic passage below the rules adds a little story. You’re done as soon as you’ve taken the credits.',
    },
  },
  offworld_office: {
    agenda: {
      label: 'Agenda', boxes: [[10, 54, 21, 5.5], [2, 37, 21, 16]],
      help: 'Look for “Agenda” under the picture. Only the Corp has these cards in its deck. Either player can claim the points on the left. The first to 7 wins a standard game.',
    },
    advance: {
      label: 'To score', cue: '4 counters to score', boxes: [[79, 1, 18, 14]],
      help: 'The top-right 4 is how many advancement counters the Corp needs to score this agenda. The Runner can steal it with no counters at all.',
    },
    points: {
      label: 'Points', cue: '2 agenda points', boxes: [[2, 37, 21, 16]],
      help: 'The three hexagons on the left match the symbol on your score bar. Score or steal Offworld Office to add 2 agenda points.',
    },
    trigger: {
      label: 'When', cue: '“When you score” · Gain 7[credit]', boxes: [[11, 60, 71, 6]], excerpt: 'all',
      help: 'Read the condition first. “When you score” gives the Corp 7 credits for scoring. Stealing is a different action, so the Runner gets just the 2 points.',
    },
  },
  superconducting_hub: {
    points: {
      label: 'Points', boxes: [[2, 37, 21, 16]], cue: 'Look for the three hexagons',
      help: 'The 1 on the left is the point value. The top-right 3 tells the Corp how many counters it needs to score. As Runner, you can steal this for 1 point without any counters.',
    },
    effect: {
      label: 'Effect', boxes: [[10, 59, 82, 14]], excerpt: 'all',
      help: 'The Corp can draw 2 cards when it scores this agenda. In the Corp’s score area, this card also lets the Corp keep 2 extra cards in hand. Stealing it gives the Runner the point alone.',
    },
  },
  cleaver: {
    type: {
      label: 'Type', cue: 'Icebreaker · Fracter', boxes: [[8, 54, 61, 6]],
      help: 'Read the line under the art. An icebreaker can stop subroutines on ice for one encounter. A fracter like Cleaver works on barriers.',
    },
    install: {
      label: 'Install', cue: '3[credit] · Program · Fracter', boxes: [programCost, [8, 54, 61, 6]],
      help: 'Cleaver is a program. Pay 3 credits to install it in your rig. The chip below the 3 means it uses 1 memory unit. “Fracter” is your clue to look for barriers.',
    },
    strength: {
      label: 'Strength', boxes: [[0, 89, 22, 11], [8, 70.5, 33, 5]],
      excerpt: { line: 1 },
      help: 'The bottom-left 3 is Cleaver’s strength. Against a strength 4 barrier, pay 2 credits for +1 this encounter. Against a strength 2 barrier, skip the boost.',
    },
    break: {
      label: 'Break', cue: '1[credit] · Break up to 2', boxes: [[8, 62, 71, 8], [0, 89, 22, 11]],
      excerpt: { line: 0 },
      help: '“Interface” requires strength at least equal to the ice. Pay the cost before the colon (1 credit) to break up to 2 subroutines on a barrier.',
    },
  },
  carmen: {
    type: {
      label: 'Type', cue: 'Icebreaker · Killer', boxes: [[8, 54, 56, 6]],
      help: 'Read the line under the art. “Program” tells you Carmen stays in your rig. “Icebreaker – Killer” is your clue to look for “Sentry” on the ice.',
    },
    install: {
      label: 'Install', boxes: [programCost, [8, 62, 80, 8]],
      excerpt: { line: 0 },
      help: 'The circled 5 is the install cost in credits. Make a successful run first and pay just 3 credits to install Carmen that turn. It uses 1 memory unit either way.',
    },
    strength: {
      label: 'Strength', boxes: [[0, 89, 22, 11], [8, 74.5, 33, 5]],
      excerpt: { line: 2 },
      help: 'Carmen starts at strength 2. Pay 2 credits to reach 5 for this encounter. That’s enough for a strength 4 sentry. You still pay to break its subroutines.',
    },
    break: {
      label: 'Break', cue: '1[credit] per subroutine', boxes: [[8, 70, 81, 4.5]],
      excerpt: { line: 1 },
      help: '“Interface” means Carmen must be at least as strong as the ice. If it’s a sentry, pay 1 credit per subroutine you want to break. Two cost 2 credits.',
    },
  },
  palisade: {
    rez: {
      label: 'Rez', cue: 'Install facedown · 3[credit] to turn on later', boxes: [[1, 0, 19, 14]],
      help: 'Palisade starts facedown and off. On a run, the Corp can pay 3 credits to turn it on as the Runner approaches.',
    },
    stop: {
      label: 'Arrow', cue: 'Barrier · [subroutine] End the run', boxes: [[4, 14, 7, 18], [17, 20, 31, 6]],
      excerpt: { line: 1 },
      help: 'Palisade is a barrier. The arrow marks its one subroutine. If it fires, the run ends here. A breaker for barriers can cancel it for this encounter.',
    },
    strength: {
      label: 'Strength', boxes: [[0, 86, 16, 14], [17, 11, 68, 9]], excerpt: { line: 0 },
      help: 'The 2 at the bottom is Palisade’s usual strength. Guarding a remote server, it has 4 instead. Check the strength badge on the table before you pay to break.',
    },
  },
  whitespace: {
    rez: {
      label: 'Rez', cue: 'Install facedown · 2[credit] to rez', boxes: [[1, 0, 19, 14]],
      help: 'On ice, the top-left number is the rez cost. The Corp pays 2 credits to switch Whitespace on. It stays on for future runs.',
    },
    type: {
      label: 'Type', boxes: [[3, 15, 8, 21], [0, 86, 16, 14]],
      help: 'This is a code gate with strength 0. A decoder like Unity can break it. Cleaver only breaks barriers, no matter how strong it gets.',
    },
    lines: {
      label: 'Arrows', cue: '[subroutine] Read from top to bottom', boxes: [[17, 11, 70, 14]],
      excerpt: 'all',
      help: 'Each arrow begins a subroutine. Read the unbroken ones in order. Start with 9 credits and the first leaves you at 6. The second now ends your run.',
    },
  },
  conduit: {
    install: {
      label: 'Install', cue: '4[credit] · 1[mu]', boxes: [programCost, [8, 54, 34, 6]],
      help: 'Conduit is a Virus program. Pay 4 credits once to install it. The chip below the 4 means it uses 1 memory unit. Its two paragraphs work separately.',
    },
    counter: {
      label: 'Counter', cue: '“Whenever … you may”', boxes: [[8, 62, 82, 8]],
      excerpt: { line: 0 },
      help: '“Whenever” includes any successful R&D run. “Ends” means after access. “May” means you choose. Take a virus counter for free, even if you ran from the server.',
    },
    run: {
      label: 'Run', cue: '[click]: Run R&D', boxes: [[8.5, 70.5, 26, 4.5]], excerpt: 'zoom',
      help: 'The clock before the colon costs 1 click. “If successful” in that same paragraph refers only to the run you start by selecting Conduit.',
    },
    extra: {
      label: 'Extra cards', cue: '“Access X additional cards”', boxes: [[8, 70.5, 84, 11.5]],
      excerpt: { quote: 'X is equal to the number of hosted virus counters.' },
      help: '“Hosted” means on this copy. Count at breach. With 1 counter, access 1 + 1 = 2 cards. With 2, access 1 + 2 = 3. You keep the counters.',
    },
  },
} satisfies Record<string, Record<string, Note>>

export type Reading = {
  [K in keyof typeof cardReadings]: { card: K; part: keyof typeof cardReadings[K] }
}[keyof typeof cardReadings]
