import type { Puzzle } from './types.ts'

const zahya = 'zahya_sadeghi_versatile_smuggler'

export const corpExpert: Puzzle[] = [
  {
    id: 'closing-bell',
    title: 'Closing Bell',
    side: 'corp',
    difficulty: 4,
    art: 'myoshu',
    goal: 'Turn 11 credits and one card in HQ into 7 agenda points.',
    intel: 'Kakurenbo and Send a Message are on top of R&D, in that order. Only ice remains below them. You have not installed a card or played a mandate this turn.',
    hints: [
      'You can still get points after scoring Luminal Transubstantiation. How many do you need before you score it?',
      'The Holo Man cares where a card was installed from. Later, the two pieces of ice you cash in need to be worth 10 credits together.',
    ],
    insight: 'Luminal Transubstantiation shuts down scoring, but Myōshu can still enter your score area. Scoring an agenda installed on an earlier turn is what lets you play Myōshu.',
    solution: [
      'Rez Tranquility Home Grid. Play Sudden Commandment to draw two cards. Use it to play Kakurenbo.',
      'Trash Send a Message from HQ and install it from Archives in Server 2. Take 2 credits from Tranquility Home Grid. Pay 3 for the extra click from Sudden Commandment.',
      'Rez The Holo Man and use it to put three counters on Send a Message. Score it, rez Ansel 2.0 for free and retrieve realloc() with Precision Design.',
      'Score Luminal Transubstantiation and retrieve Myōshu. Play realloc() on Ansel 2.0 and Whitespace for 10 credits, then play Myōshu.',
    ],
    target: { kind: 'points' },
    clicks: 3,
    corp: {
      identity: 'haas_bioroid_precision_design',
      credits: 11,
      hand: ['sudden_commandment'],
      deck: ['kakurenbo', 'send_a_message', 'palisade', 'tithe'],
      discard: ['myoshu', 'project_vacheron', 'realloc'],
    },
    runner: { identity: zahya, credits: 3, hand: ['jailbreak', 'sure_gamble', 'carmen', 'side_hustle'], scored: ['send_a_message'] },
    servers: [
      { id: 'hq', ice: ['whitespace'] },
      { id: 'rd', ice: [{ id: 'ansel_2_0', rezzed: false }] },
      { id: 'remote1', ice: [{ id: 'ansel_1_0', rezzed: false }], root: [{ id: 'luminal_transubstantiation', counters: { advancement: 3 } }] },
      { id: 'remote2', root: ['tranquility_home_grid', 'the_holo_man'] },
    ],
  },
  {
    id: 'geometric-series',
    title: 'Geometric Series',
    side: 'corp',
    difficulty: 4,
    art: 'unleash',
    goal: 'Flatline a Runner holding seven cards. You start with 1 credit.',
    intel: 'The Runner holds seven cards and cannot prevent damage. No tags have been removed this turn. Vicsek is on the bottom of R&D. The four cards above it are Whitespace and Tithe.',
    hints: [
      'Freedom of Information can reach zero advancement requirement. Where else could you put all four counters?',
      'Malapert can find another copy of an installed card. Have it in HQ before you pay the first tag.',
    ],
    insight: 'A tag buys a free install just before Unleash picks its ice. Vicsek doubles the tags left after payment, so its second hit is bigger than its first.',
    solution: [
      'Play Shipment from Vladisibirsk. Put three counters on Drago Ivanov and one on Charlotte Caçador. Rez both assets.',
      'Use Drago Ivanov twice to reach four tags. Trash Charlotte Caçador for 3 credits. Rez Malapert Data Vault, score Freedom of Information and fetch Vicsek.',
      'Play Unleash. Removing a tag triggers Synapse Global. Install the second Vicsek, then rez either copy and fire its first subroutine. The Runner takes 3 net damage and now has six tags.',
      'Play Unleash on the other copy. Fire its first subroutine for 5 net damage against a four-card grip.',
    ],
    target: { kind: 'flatline' },
    clicks: 3,
    corp: {
      identity: 'synapse_global_faster_than_thought',
      credits: 1,
      hand: ['shipment_from_vladisibirsk', 'unleash', 'unleash'],
      deck: ['whitespace', 'whitespace', 'tithe', 'tithe', 'vicsek'],
    },
    runner: {
      identity: zahya, credits: 3, tags: 2,
      hand: ['jailbreak', 'jailbreak', 'sure_gamble', 'sure_gamble', 'carmen', 'side_hustle', 'side_hustle'],
    },
    rig: [{ id: 'hippocampic_mechanocytes', counters: { power: 2 } }],
    servers: [
      { id: 'hq', ice: [{ id: 'vicsek', rezzed: false }] },
      { id: 'remote1', root: ['freedom_of_information', 'malapert_data_vault'] },
      { id: 'remote2', root: [{ id: 'drago_ivanov', counters: { advancement: 1 } }] },
      { id: 'remote3', root: ['charlotte_cacador'] },
    ],
  },
]
