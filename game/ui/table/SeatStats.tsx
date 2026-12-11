import { useLanguage } from '../i18n/language.tsx'
import type { ReactNode } from 'react'
import { Readout } from './Readout.tsx'
import { maxMemoryBanks } from './memoryMotion.ts'
import type { Player, Side } from '../../types.ts'
import { Icon } from '../shared.tsx'
import './seatStats.css'

const help = {
  tags: 'While the Runner has a tag, the Corp can spend a click and 2 credits to trash an installed resource. The Runner can spend a click and 2 credits to remove one tag.',
  badPub: 'For each point of bad publicity the Corp has, the Runner gets 1 extra credit to spend during each run. Unspent run credits expire when the run ends.',
  memory: 'The number inside a program’s chip shows how much memory it uses. A console with +1 beside the chip gives you one more unit. When installing a program, you can trash other programs to make room.',
}

function Badge({ stat, children, label, warning, open }: {
  open?: () => void
  stat: keyof typeof help
  children: ReactNode
  label: string
  warning?: boolean
}) {
  return (
    <div className="statBadge">
      <Readout open={open} className="seatStat bare" icon={stat} localizedLabel label={label} help={help[stat]}
        data-stat={stat} data-warning={warning || undefined}>
        {children}
      </Readout>
    </div>
  )
}

function Memory({ used, limit }: { used: number; limit: number }) {
  const { t } = useLanguage()
  const banks = limit > 0 && limit <= maxMemoryBanks && used >= 0
  return <Badge stat="memory" label={t('{0} of {1} memory units used', { 0: used, 1: limit })}>
    <span className="memoryChip" aria-hidden="true">
      <Icon name="memory" />
      {banks && <span className="memoryBanks">
        <span className="memoryCells">
          {Array.from({ length: limit }, (_, i) =>
            <span key={i}><i data-used={i < used || undefined} /></span>)}
        </span>
      </span>}
      {used === limit && limit > 0 && <span className="memoryFull" />}
    </span>
    <span className="memoryValue" data-over={used > limit || undefined}>{used}/{limit}</span>
  </Badge>
}

export function SeatStats({ player, side, editTags }: { player: Player; side: Side; editTags?: () => void }) {
  const { t } = useLanguage()
  const { memory = 0, maxMemory = 0, tags = 0, badPub = 0 } = player
  return <div className="seatStats">
    {side === 'corp' ? (
      <Badge stat="badPub" label={t('{0} bad publicity', { 0: badPub })} warning={badPub > 0}>
        <Icon name="badPub" />{badPub}
      </Badge>
    ) : (
      <>
        <Memory used={memory} limit={maxMemory} />
        <Badge open={editTags} stat="tags" label={t(tags === 1 ? '{n} tag' : '{n} tags', { n: tags })} warning={tags > 0}>
          <Icon name="tags" />{tags}
        </Badge>
      </>
    )}
  </div>
}
