import { Readout } from './Readout.tsx'
import type { Player, Side } from '../../types.ts'
import { Icon } from '../shared.tsx'
import './seatStats.css'

const help = {
  tags: 'While the Runner has a tag, the Corp can spend a click and 2 credits to trash an installed resource. The Runner can spend a click and 2 credits to remove one tag.',
  badPub: 'For each point of bad publicity the Corp has, the Runner gets 1 extra credit to spend during each run. Unspent run credits expire when the run ends.',
  memory: 'The number inside a program’s chip shows how much memory it uses. A console with +1 beside the chip gives you one more unit. When installing a program, you can trash other programs to make room.',
}

function Badge({ stat, value, label, warning }: {
  stat: keyof typeof help
  value: string | number
  label: string
  warning?: boolean
}) {
  return (
    <div className="statBadge">
      <Readout className="seatStat bare" icon={stat} label={label} help={help[stat]}
        data-stat={stat} data-warning={warning || undefined}>
        <Icon name={stat} />{value}
      </Readout>
    </div>
  )
}

export function SeatStats({ player, side }: { player: Player; side: Side }) {
  const { memory = 0, maxMemory = 0, tags = 0, badPub = 0 } = player
  return <div className="seatStats">
    {side === 'corp' ? (
      <Badge stat="badPub" value={badPub} label={badPub + ' bad publicity'} warning={badPub > 0} />
    ) : (
      <>
        <Badge stat="memory" value={memory + '/' + maxMemory} label={memory + ' of ' + maxMemory + ' memory units used'} />
        <Badge stat="tags" value={tags} label={tags + (tags === 1 ? ' tag' : ' tags')} warning={tags > 0} />
      </>
    )}
  </div>
}
