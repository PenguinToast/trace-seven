import { useLanguage } from '../i18n/language.tsx'
import type { ReactNode } from 'react'
import { Readout } from './Readout.tsx'
import { maxMemoryBanks } from './memoryMotion.ts'
import type { Player, Side } from '../../types.ts'
import { Icon } from '../shared.tsx'
import { alwaysReviewPrograms } from '../../engine/timing.ts'
import { gameTips } from '../../gameTips.ts'
import type { BoardControls } from './useTableControls.ts'
import './seatStats.css'

const help = {
  tags: 'While the Runner has a tag, the Corp can spend a click and 2 credits to trash an installed resource. The Runner can spend a click and 2 credits to remove one tag.',
  badPub: 'For each point of bad publicity the Corp has, the Runner gets 1 extra credit to spend during each run. Unspent run credits expire when the run ends.',
  memory: gameTips['program-install'].message,
}

function Badge({ stat, children, label, warning, open, armed, detail }: {
  detail?: ReactNode
  open?: () => void
  armed?: boolean
  stat: keyof typeof help
  children: ReactNode
  label: string
  warning?: boolean
}) {
  return (
    <div className="statBadge">
      <Readout open={open} className="seatStat bare" icon={stat} localizedLabel label={label} help={detail ?? help[stat]}
        data-stat={stat} data-warning={warning || undefined} data-armed={armed || undefined}>
        {children}
      </Readout>
    </div>
  )
}

type MemoryControls = Pick<BoardControls, 'v' | 'open'>

function Memory({ used, limit, controls }: { used: number; limit: number; controls?: MemoryControls }) {
  const { t } = useLanguage()
  const banks = limit > 0 && limit <= maxMemoryBanks && used >= 0
  const armed = controls?.v.reviewPrograms
  const label = t('{0} of {1} memory units used', { 0: used, 1: limit })
  const hint = controls && (alwaysReviewPrograms(controls.v)
    ? 'Timing already reviews every install where you can trash programs.'
    : armed ? undefined : 'Tap the meter to review your next program install.')
  return <Badge stat="memory" armed={armed}
    detail={hint && <>{t(help.memory)} {t(hint)}</>}
    open={controls && (() => controls.open('memory'))}
    label={armed ? label + ' · ' + t('Review next program install') : label}>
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

export function SeatStats({ player, side, editTags, memoryControls }: {
  player: Player; side: Side; editTags?: () => void; memoryControls?: MemoryControls
}) {
  const { t } = useLanguage()
  const { memory = 0, maxMemory = 0, tags = 0, badPub = 0 } = player
  return <div className="seatStats">
    {side === 'corp' ? (
      <Badge stat="badPub" label={t('{0} bad publicity', { 0: badPub })} warning={badPub > 0}>
        <Icon name="badPub" />{badPub}
      </Badge>
    ) : (
      <>
        <Memory used={memory} limit={maxMemory} controls={memoryControls} />
        <Badge open={editTags} stat="tags" label={t(tags === 1 ? '{n} tag' : '{n} tags', { n: tags })} warning={tags > 0}>
          <Icon name="tags" />{tags}
        </Badge>
      </>
    )}
  </div>
}
