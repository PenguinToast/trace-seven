// Regions on the upright System Gateway printings in the game's library.
// [left, top, width, height] in percent. These notes never decide a move.
type Box = [number, number, number, number]
export type Note = {
  label: string
  boxes: Box[]
  help: string
  excerpt?: { line: number } | { quote: string } | 'all' | 'zoom'
}
const price: Box = [4, 2, 20, 15]
const programCost: Box = [4, 2, 20, 20]

export const cardReadings = {
  sure_gamble: {
    cost: {
      label: 'Cost', boxes: [price],
      help: 'The top-left 5 is the play cost in credits. You need all 5 up front. Playing the card from your hand also takes 1 click.',
    },
    type: {
      label: 'Type', boxes: [[8, 60, 16, 5]],
      help: 'Event tells you how to use this card. Follow its instructions once, then put it in the heap. A program stays in your rig.',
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
    advance: {
      label: 'To score', boxes: [[79, 1, 18, 14]],
      help: 'The top-right 4 is how many advancement counters the Corp needs to score this agenda. The Runner can steal it with no counters at all.',
    },
    points: {
      label: 'Points', boxes: [[2, 37, 21, 16]],
      help: 'The three hexagons on the left match the symbol on your score bar. Score or steal Offworld Office to add 2 agenda points.',
    },
    trigger: {
      label: 'When', boxes: [[11, 60, 71, 6]], excerpt: 'all',
      help: 'Read the condition first. “When you score” gives the Corp 7 credits for scoring. Stealing is a different action, so the Runner gets just the 2 points.',
    },
  },
  cleaver: {
    install: {
      label: 'Install', boxes: [programCost, [8, 54, 61, 6]],
      help: 'Cleaver is a program. Pay 3 credits to install it in your rig. The chip below the 3 means it uses 1 memory unit. “Fracter” is your clue to look for barriers.',
    },
    strength: {
      label: 'Strength', boxes: [[0, 89, 22, 11], [8, 70.5, 33, 5]],
      excerpt: { line: 1 },
      help: 'The bottom-left 3 is Cleaver’s strength. Against a strength 4 barrier, pay 2 credits for +1 this encounter. Against a strength 2 barrier, skip the boost.',
    },
    break: {
      label: 'Break', boxes: [[8, 62, 71, 8]],
      excerpt: { line: 0 },
      help: '“Interface” requires strength at least equal to the ice. Pay the cost before the colon (1 credit) to break up to 2 subroutines on a barrier.',
    },
  },
  carmen: {
    type: {
      label: 'Type', boxes: [[8, 54, 56, 6]],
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
      label: 'Break', boxes: [[8, 70, 81, 4.5]],
      excerpt: { line: 1 },
      help: '“Interface” means Carmen must be at least as strong as the ice. If it’s a sentry, pay 1 credit per subroutine you want to break. Two cost 2 credits.',
    },
  },
  whitespace: {
    rez: {
      label: 'Rez', boxes: [[1, 0, 19, 14]],
      help: 'On ice, the top-left number is the rez cost. The Corp pays 2 credits to switch Whitespace on. It stays on for future runs.',
    },
    type: {
      label: 'Type', boxes: [[3, 15, 8, 21], [0, 86, 16, 14]],
      help: 'This is a code gate with strength 0. A decoder like Unity can break it. Cleaver only breaks barriers, no matter how strong it gets.',
    },
    lines: {
      label: 'Arrows', boxes: [[17, 11, 70, 14]],
      excerpt: 'all',
      help: 'Each arrow begins a subroutine. Read the unbroken ones in order. Start with 9 credits and the first leaves you at 6. The second now ends your run.',
    },
  },
  conduit: {
    install: {
      label: 'Install', boxes: [programCost, [8, 54, 34, 6]],
      help: 'Conduit is a Virus program. Pay 4 credits once to install it. The chip below the 4 means it uses 1 memory unit. Its two paragraphs work separately.',
    },
    counter: {
      label: 'Counter', boxes: [[8, 62, 82, 8]],
      excerpt: { line: 0 },
      help: '“Whenever” includes any successful R&D run. “Ends” means after access. “May” means you choose. Take a virus counter for free, even if you ran from the server.',
    },
    run: {
      label: 'Run', boxes: [[8.5, 70.5, 26, 4.5]], excerpt: 'zoom',
      help: 'The clock before the colon costs 1 click (one diamond). “If successful” in that same paragraph refers only to the run you start by selecting Conduit.',
    },
    extra: {
      label: 'Extra cards', boxes: [[8, 70.5, 84, 11.5]],
      excerpt: { quote: 'X is equal to the number of hosted virus counters.' },
      help: '“Hosted” means on this copy. Count at breach. With 1 counter, access 1 + 1 = 2 cards. With 2, access 1 + 2 = 3. You keep the counters.',
    },
  },
} satisfies Record<string, Record<string, Note>>

export type Reading = {
  [K in keyof typeof cardReadings]: { card: K; part: keyof typeof cardReadings[K] }
}[keyof typeof cardReadings]
