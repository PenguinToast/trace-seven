import type { MissionId, MissionSetup } from '../types.ts'
import type { Deck } from '../catalog.ts'

export const receiptRoute = ['hq', 'archives'] as const

export const goal = {
  terms: 3,
  license: 2,
  defense: 6,
  breaches: 3,
  photo: 7,
  fraud: 3,
  envelopes: 3,
  ballots: 2,
  renew: 3,
  seal: 4,
  renewTurns: 10,
  sealTurns: 8,
} as const

// These are opening positions, not installs or draws. Take only cards in the
// chosen list. The engine deals the rest of each grip as usual.
export function selectSetup(
  id: MissionId,
  corp: Deck,
  runner: Deck,
  random: (n: number) => number,
): MissionSetup {
  const ice = (id: string, card: string) => ({ id, ice: [card] })
  const hand = (...cards: string[]) => ({ hand: cards })
  const tool = runner.cards.conduit ? 'conduit' : 'docklands_pass'
  switch (id) {
    case 'theft':
      return {}
    case 'receipt':
      return {
        runner: hand('sure_gamble', 'cleaver', 'unity'),
        servers: [ice('archives', 'palisade')],
      }
    case 'terms':
      return {
        runner: hand('sure_gamble', 'unity', 'conduit'),
        servers: [ice('rd', 'whitespace')],
      }
    case 'license':
      return {
        runner: hand('sure_gamble', tool, 'marjanah'),
        servers: [ice('hq', 'ping')],
        corp: hand('tomorrows_headline'),
      }
    case 'line':
      return {
        corp: hand('offworld_office', 'hedge_fund', 'whitespace'),
        servers: [ice('remote1', 'palisade')],
      }
    case 'vault':
      return {
        corp: hand('hedge_fund', 'palisade', 'pharos'),
        servers: [ice('hq', 'whitespace')],
        runner: hand('sure_gamble', 'docklands_pass', 'tailgate'),
      }
    case 'clinic':
      return {
        corp: hand('hedge_fund', 'karuna', 'urtica_cipher'),
        servers: [ice('rd', 'bran_1_0')],
        runner: hand('sure_gamble', 'conduit', 'devadatta_drone'),
      }
    case 'photo':
      return {
        runner: hand('sure_gamble', 'marrow', 'chastushka'),
        corp: { discard: ['hansei_review', 'seamless_launch'] },
        servers: [ice('archives', 'palisade')],
      }
    case 'fraud':
      return {
        corp: hand('hedge_fund', 'public_trail', 'tomorrows_headline'),
        servers: [ice('hq', 'ping'), ice('rd', 'ping')],
        runner: hand('sure_gamble', tool, 'marjanah'),
      }
    case 'envelopes': {
      const clinic = corp.cards.cerebral_overwriter
      const roots = clinic
        ? ['urtica_cipher', 'nico_campaign', 'salvo_testing']
        : ['federal_fundraising', 'working_prototype', 'balanced_coverage']
      const walls = clinic ? ['hakarl_1_0', 'palisade'] : ['ping']
      return {
        runner: hand('sure_gamble', 'pinhole_threading', 'bravado'),
        servers: ['remote1', 'remote2', 'remote3'].map((id, i) => ({
          id,
          root: roots.splice(random(roots.length), 1),
          ice: walls[i] ? [walls[i]] : [],
        })),
      }
    }
    case 'ballots':
      return {
        corp: hand('hedge_fund', 'sericulture_expansion', 'project_yagi_uda'),
        servers: [ice('remote1', 'palisade'), ice('remote2', 'diviner')],
        runner: hand('sure_gamble', 'chastushka', 'marrow'),
      }
    case 'renew':
      return {
        runner: hand('sure_gamble', tool, 'mutual_favor'),
        servers: [
          ice('hq', 'palisade'),
          ice('rd', 'whitespace'),
          ice('archives', corp.cards.ping ? 'ping' : 'diviner'),
        ],
      }
    case 'seal':
      return {
        corp: hand('hedge_fund', 'offworld_office', 'seamless_launch'),
        // Mirror starts with a stronger archive. Built to Last starts
        // with a stronger scoring remote. Both have three unrezzed ice.
        servers: corp.cards.bran_1_0
          ? [{ id: 'archives', ice: ['palisade', 'whitespace'] }, ice('remote1', 'whitespace')]
          : [ice('archives', 'palisade'), { id: 'remote1', ice: ['whitespace', 'palisade'] }],
        runner: hand('sure_gamble', tool),
      }
  }
}
