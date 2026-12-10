import { cards, type Card } from '../../catalog.ts'

// Highlight the printed traits named by these abilities. Legality and
// conditions during play (such as rezzing ice mid-run) are separate.
export function identityMatch(identity: string, card: Card): string[] {
  const { type, subtypes } = card
  if (cards[identity]?.side !== card.side || type === 'identity') return []
  const match = (...traits: string[]) => subtypes.filter(s => traits.includes(s))
  switch (identity) {
    case 'editorial_division_ad_nihilum':
      return type === 'agenda' ? [] : match('black ops', 'gray ops', 'liability')
    case 'leo_construction_labor_solutions':
      return ['ice', 'asset', 'upgrade'].includes(type) ? match('bioroid') : []
    case 'thunderbolt_armaments_peace_through_power':
      return type === 'ice' ? match('ap', 'destroyer') : []
    case 'nebula_talent_management_making_stars':
      return type === 'operation' ? [type] : []
    case 'nuvem_sa_law_of_the_land':
      return type === 'operation' ? [type] : match('expendable')
    case 'arissana_rocha_nahu_street_artist':
      return type === 'program' ? [type, ...match('trojan')] : []
    case 'az_mccaffrey_mechanical_prodigy':
      return type === 'hardware' ? [type] : type === 'resource' ? match('job', 'connection') : []
    case 'barry_baz_wong_tri_maf_veteran':
      return type === 'hardware' || type === 'resource' ? [type] : []
    case 'hiram_0mission_svensson_shadow_of_the_past':
      return type === 'hardware' ? [type] : []
    case 'magdalene_keino_chemutai_cryptarchitect':
      return type === 'hardware' || type === 'program' ? [type] : []
    case 'sebastiao_souza_pessoa_activist_organizer':
      return type === 'resource' ? match('connection') : []
    case 'muslihat_multifarious_marketeer':
      return type === 'event' ? match('run', 'icebreaker') : match('icebreaker')
    default:
      return []
  }
}
