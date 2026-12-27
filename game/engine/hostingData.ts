import { cards, type Card } from '../catalog.ts'
import type { Side } from '../types.ts'

export type HostingRule = {
  installed: boolean
  side: Side
  face?: 'down' | 'either'
  limit?: number
  distinct?: boolean
  cards?: string[]
}

// The editor offers possible starting positions. The server checks the
// submitted position and any in-play host selection.
export function editorHosting(prints: string[]) {
  const hosts: Partial<Record<string, HostingRule>> = Object.create(null)
  const ice = { side: 'runner', installed: true, cards: ["chisel","botulus","tranquilizer","hush","flux_capacitor","monkeywrench","saci","living_mural","pichacao","slap_vandal","physarum_entangler","chromatophores","stowaway","kyuban","trypano","parasite","egret","reboot_parasite"] } satisfies HostingRule
  const noHost = ["tithonium"]
  function allow(id: string, rule: HostingRule, accepts?: (card: Card) => boolean) {
    hosts[id] = accepts
      ? { ...rule, cards: prints.filter(key => cards[key].side === rule.side && accepts(cards[key])) }
      : rule
  }
  const program = (c: Card) => c.type === 'program'
  const equipment = (c: Card) => program(c) || c.type === 'hardware'
  const subtype = (c: Card, t: string) => c.subtypes.includes(t)
  const nonAi = (c: Card) => subtype(c, 'icebreaker') && !subtype(c, 'ai')
  const small = (c: Card) => (c.memory ?? 0) <= 1
  allow('paules_cafe', { side: 'runner', installed: false }, equipment)
  allow('matryoshka', { side: 'runner', installed: false, face: 'either' }, c => c.id === 'matryoshka')
  allow('asmund_pudlat', { side: 'runner', installed: false, distinct: true, limit: 2 }, c => subtype(c, 'virus') || subtype(c, 'weapon'))
  allow('heliamphora', { side: 'corp', installed: false })
  allow('cupellation', { side: 'corp', installed: false, limit: 1 }, c => c.type !== 'agenda')
  allow('muse', { side: 'runner', installed: true, limit: 1 }, c => program(c) && !subtype(c, 'daemon') && !subtype(c, 'trojan'))
  allow('bling', { side: 'runner', installed: false })
  allow('detente', { side: 'corp', installed: false })
  allow('madani', { side: 'runner', installed: false }, program)
  allow('read_write_share', { side: 'runner', installed: false, face: 'down', limit: 4 })
  allow('hackerspace', { side: 'runner', installed: true, distinct: true }, c => c.type === 'resource' && !!c.unique && (subtype(c, 'companion') || subtype(c, 'connection')))
  allow('flame_out', { side: 'runner', installed: true, limit: 1 }, program)
  allow('baba_yaga', { side: 'runner', installed: true }, c => program(c) && nonAi(c))
  allow('worlds_plaza', { installed: true, side: 'corp', limit: 3 }, c => c.type === 'asset')
  allow('full_immersion_recstudio', { side: 'corp', installed: true, limit: 2, face: 'either' }, c => c.type === 'asset' || c.type === 'agenda')
  allow('djinn', { installed: true, side: 'runner' }, c => program(c) && !subtype(c, 'icebreaker'))
  allow('omni_drive', { side: 'runner', installed: true, limit: 1 }, c => program(c) && small(c))
  allow('scheherazade', { side: 'runner', installed: true }, program)
  allow('leprechaun', { side: 'runner', installed: true, limit: 2 }, program)
  allow('the_supplier', { side: 'runner', installed: false }, c => c.type === 'resource' || c.type === 'hardware')
  allow('progenitor', { side: 'runner', installed: true, limit: 1 }, c => program(c) && subtype(c, 'virus'))
  allow('off_campus_apartment', { side: 'runner', installed: true }, c => subtype(c, 'connection'))
  allow('london_library', { side: 'runner', installed: true }, c => program(c) && !subtype(c, 'virus'))
  allow('street_peddler', { side: 'runner', installed: false, limit: 3 })
  allow('film_critic', { side: 'corp', installed: false, limit: 1 }, c => c.type === 'agenda')
  allow('bookmark', { side: 'runner', installed: false })
  allow('customized_secretary', { side: 'runner', installed: false }, program)
  allow('ayla_bios_rahim_simulant_specialist', { side: 'runner', installed: false, face: 'down', limit: 6 })
  allow('dinosaurus', { side: 'runner', installed: true, limit: 1 }, nonAi)
  allow('personal_workshop', { side: 'runner', installed: false }, equipment)
  allow('reboot_consolidation', { side: 'corp', installed: true, limit: 2, face: 'either' }, c => c.type === 'asset' && !subtype(c, 'ambush') && !subtype(c, 'executive'))
  allow('reboot_progenitor', { side: 'runner', installed: true, limit: 1 }, c => program(c) && subtype(c, 'virus') && small(c))
  allow('reboot_djinn', { installed: true, side: 'runner' }, c => program(c) && !subtype(c, 'icebreaker'))
  allow('reboot_dinosaurus', { side: 'runner', installed: true, limit: 1 }, nonAi)
  allow('reboot_omni_drive', { side: 'runner', installed: true, limit: 1 }, c => program(c) && small(c))
  allow('reboot_leprechaun', { side: 'runner', installed: true, limit: 2 }, program)
  allow('reboot_london_library', { side: 'runner', installed: true }, c => program(c) && !subtype(c, 'virus'))
  allow('reboot_film_critic', { side: 'corp', installed: false, limit: 1 }, c => c.type === 'agenda')
  allow('reboot_worlds_plaza', { installed: true, side: 'corp', limit: 3 }, c => c.type === 'asset')

  for (const id of prints) {
    if (!subtype(cards[id], 'icebreaker')) continue
    const host = hosts[id] ??= { side: 'runner', installed: true, cards: [] }
    // The editor has one child zone. A card which stores inactive
    // copies keeps that zone even if attachments could be installed later.
    if (!host.installed) continue
    if (nonAi(cards[id])) host.cards?.push('gamedragon_pro')
    host.cards?.push('the_personal_touch', 'adjusted_matrix')
    if (nonAi(cards[id])) host.cards?.push('dedicated_processor')
    host.cards?.push('reboot_the_personal_touch')
  }
  return { ice, noHost, hosts }
}
