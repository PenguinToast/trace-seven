import { cardLabel } from '../cards/names.ts'
import { catalogKey } from '../i18n/messages.ts'
import { serverName } from '../../engine/messages.ts'
import type { Card } from '../../catalog.ts'
import type { Side } from '../../types.ts'
import { useCardArt } from '../cards/artwork.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Icon, type IconName } from '../icons.tsx'
import type { Location } from './deckInventory.ts'
import { extraPiles, pileName } from './piles.ts'
import { Readout } from './Readout.tsx'

type Zone = Location['zone'] | 'unknown'

function symbols(side: Side) {
  return {
    installed: { icon: 'grid', short: 'Installed' },
    hosted: { icon: 'link', short: 'Hosted' },
    hand: { icon: 'hand', short: pileName(side, 'hand') },
    discard: { icon: 'archives', short: pileName(side, 'discard') },
    scored: { icon: 'trophy', short: 'Scored' },
    stolen: { icon: 'flag', short: side === 'runner' ? 'Runner score area' : 'Stolen' },
    ...extraPiles,
    unknown: { icon: undefined, short: 'Unknown' },
  } satisfies Record<Zone, { icon?: IconName; short: string; title?: string; help?: string }>
}

function Mark({ zone, icon }: { zone: Zone; icon?: IconName }) {
  return <span className="copyMark" data-zone={zone} aria-hidden="true">{icon && <Icon name={icon} />}</span>
}

export function LocationKey({ side, found }: { side: Side; found: Map<string, Location[]> }) {
  const { t } = useLanguage()
  const present = new Set<Zone>(['installed', 'discard', 'unknown'])
  for (const copies of found.values()) for (const { zone } of copies) present.add(zone)
  return <div className="locationKey">
    {Object.entries(symbols(side)).map(([zone, { icon, short }]) => present.has(zone as Zone) &&
      <span key={zone}><Mark zone={zone as Zone} icon={icon} />{t(catalogKey(short))}</span>)}
  </div>
}

export function CopyLocations({ side, card, count, copies }: {
  side: Side; card: Card; count: number; copies: Location[]
}) {
  const { t, title, translate, card: localize } = useLanguage()
  const name = cardLabel(localize(card).title)
  const art = useCardArt()
  const marks = symbols(side)
  function describe(place: Location) {
    switch (place.zone) {
      case 'installed': return place.server
        ? t(place.ice ? 'Ice protecting {0}' : 'Root of {0}', { 0: translate(serverName(place.server)) })
        : t('Runner’s rig')
      case 'hosted': return place.host.id ? t('Hosted on {0}', { 0: title(place.host) }) : t('Hosted')
      case 'scored': return t('Corp score area')
      case 'stolen': return t('Runner score area')
      case 'hand': case 'discard': return t(catalogKey(marks[place.zone].short))
      default: return t(extraPiles[place.zone].title)
    }
  }
  // Group duplicates in the explanation but keep one mark per starting copy.
  const groups: { zone: Zone; label: string; n: number }[] = []
  for (const copy of copies) {
    const label = describe(copy)
    const group = groups.find(g => g.zone === copy.zone && g.label === label)
    if (group) group.n++
    else groups.push({ zone: copy.zone, label, n: 1 })
  }
  if (count > copies.length) groups.push({ zone: 'unknown', label: t('Location unknown'), n: count - copies.length })
  const mark = (zone: Zone, i: number) => <Mark key={i} zone={zone} icon={marks[zone].icon} />
  return <Readout className="bare copyLocations" localizedLabel label={name + ' ×' + count}
    heading={<><img loading="lazy" src={art(card.art)} alt="" />{name}<b>×{count}</b></>}
    help={groups.map(({ zone, label, n }, i) =>
      <span key={i} className="copyPlace">{mark(zone, i)}<span>{label}</span><b>×{n}</b></span>)}>
    {groups.flatMap(({ zone, n }) => Array<Zone>(n).fill(zone)).map(mark)}
  </Readout>
}
