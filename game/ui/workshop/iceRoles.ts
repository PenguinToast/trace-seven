import type { Card } from '../../catalog.ts'

// One printed effect per piece of ice. Its subtypes alone don't tell us
// whether it can end the run or which kind of damage it deals.
const ice = new Map(Object.entries({
  'End the run': [
    'capacitor', 'descent', 'echo', 'envelopment', 'event_horizon', 'hagen', 'kessleroid',
    'klevetnik', 'logjam', 'maskirovka', 'n_pot', 'palisade', 'pharos', 'reverb', 'sandstone', 'sleipnir',
  ],
  'Runner pays or run ends': ['gold_farmer', 'grubber', 'loot_box', 'paywall'],
  'Net damage': [
    'anemone', 'attini', 'bathynomus', 'boto', 'diviner', 'ivik', 'karuna', 'lionsmane',
    'piranhas', 'saisentan', 'semak_samun', 'tithe', 'vampyronassa',
  ],
  'Core damage': ['bloop', 'bumi_1_0', 'hakarl_1_0', 'tyr'],
  'Tags and damage': ['doomscroll', 'empiricist', 'jaguarundi', 'phoneutria', 'seraph', 'vicsek'],
  'Tag the Runner': ['f2p', 'funhouse', 'lamplighter', 'lethe', 'ping', 'starlit_knight', 'virtual_service_agent'],
  'Trash programs': ['ballista', 'biawak', 'colossus', 'stavka', 'winchester'],
  'Trash an installed Runner card': ['ansel_1_0', 'ansel_2_0', 'cloud_eater', 'sorocaban_blade', 'trebuchet'],
  'Restrict breaking': ['afshar', 'akhet', 'anvil', 'hafrun', 'hammer', 'unsmiling_tsarevna'],
  'Runner loses clicks': ['m_i_c', 'pulse', 'vertigo'],
  'Runner loses credits': ['mestnichestvo', 'valentao', 'whitespace'],
  'Add an advancement counter': ['syailendra', 'vasilisa'],
  'Advancement counters': ['tree_line'],
  'Install a card': ['ablative_barrier', 'bran_1_0', 'drafter', 'mycoweb', 'scatter_field'],
  'Move ice': ['ezam', 'tatu_bola', 'tributary'],
  'Search R&D for ice': ['tocsin', 'wave'],
  'Choose ice subtypes': ['lycian_multi_munition'],
  'Strengthen ice': ['rime'],
  'Reveal the grip.': ['engram_flush'],
  'Reorder R&D': ['knowledge_seeker'],
  'Purge virus counters': ['flyswatter'],
  'Psi game': ['konjin'],
  'Gain credits': ['congratulations', 'flywheel'],
}).flatMap(([effect, ids]) => ids.map(id => [id, effect] as const)))

// Dual roles, restricted targets and AI costs need more than the standard
// breaker family. Banner prevents an effect without breaking subroutines.
const breakers: Record<string, string> = {
  afterimage: 'Sentry bypass',
  audrey_v2: 'Spend virus counters to break',
  banner: 'Stop barriers ending the run',
  buzzsaw: '1₡ breaks up to 2 code gate subroutines',
  cats_cradle: 'Corp pays +1₡ to rez each code gate',
  cleaver: '1₡ breaks up to 2 barrier subroutines',
  curupira: 'Spend 3 power counters to bypass this barrier.',
  living_mural: 'Break sentries on this server',
  lobisomem: 'Code gates · Barriers with power counters',
  matryoshka: 'Break with hosted copies',
  mayfly: 'Any ice type · One run',
  nanuq: 'Break any ice type',
  odore: '2₡ breaks all sentry subroutines',
  orca: '2₡ breaks all sentry subroutines',
  penrose: 'Code gates · Barriers on install turn',
  slap_vandal: 'Host only · 1 break per encounter',
  tunnel_vision: 'Only ice protecting your mark',
  umbrella: 'Only code gates hosting trojans',
}

export function iceRole(card: Card): string | undefined {
  if (card.type === 'ice') return ice.get(card.id)
  if (card.side !== 'runner') return
  const roles = card.subtypes.filter(s => ['fracter', 'decoder', 'killer', 'ai'].includes(s))
  if (!roles.length) return
  if (Object.hasOwn(breakers, card.id)) return breakers[card.id]
  if (roles.length !== 1) return
  if (roles[0] === 'fracter') return 'Break barriers'
  if (roles[0] === 'decoder') return 'Break code gates'
  if (roles[0] === 'killer') return 'Break sentries'
}
