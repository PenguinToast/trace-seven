import { useId, useRef } from 'react'
import type { Player, Side } from '../../types.ts'
import { Icon } from '../shared.tsx'
import './seatStats.css'

const help = {
  tags: 'While the Runner has a tag, the Corp can spend a click and 2 credits to trash an installed resource. The Runner can spend a click and 2 credits to remove one tag.',
  badPub: 'For each point of bad publicity the Corp has, the Runner gets 1 extra credit to spend during each run. Unspent run credits expire when the run ends.',
  memory: 'Installed programs use memory units (MU). When installing a program, you can trash other programs to make room.',
}

// Use the top layer to escape the clipped player panel and its scrollport.
// Keep the tip against the badge so the pointer can enter it to read.
function placeTip(tip: HTMLElement, anchor: HTMLElement) {
  const { top, bottom, right } = anchor.getBoundingClientRect()
  const { width, height } = tip.getBoundingClientRect()
  tip.style.left = Math.max(8, Math.min(innerWidth - width - 8, right - width)) + 'px'
  tip.style.top = (bottom + height < innerHeight - 8 || top < height ? bottom : top - height) + 'px'
}

function Badge({ stat, value, label, warning }: {
  stat: keyof typeof help
  value: string | number
  label: string
  warning?: boolean
}) {
  const id = useId()
  const tip = useRef<HTMLDivElement>(null)
  function show() {
    const el = tip.current!
    el.showPopover()
    placeTip(el, el.parentElement!)
  }
  return (
    <div className="statBadge"
      onPointerEnter={e => { if (e.pointerType === 'mouse') show() }}
      onPointerLeave={e => { if (e.pointerType === 'mouse') tip.current?.hidePopover() }}>
      <button className="seatStat bare" data-stat={stat} data-warning={warning || undefined}
        aria-label={label} aria-describedby={id + '-help'} popoverTarget={id}
        onFocus={e => { if (e.target.matches(':focus-visible')) show() }}
        onBlur={() => tip.current?.hidePopover()}>
        <Icon name={stat} />{value}
      </button>
      <div className="statTip" role="tooltip" ref={tip} id={id} popover="auto"
        onToggle={e => { if (e.newState === 'open') placeTip(e.currentTarget, e.currentTarget.parentElement!) }}>
        <strong><Icon name={stat} />{label}</strong>
        <span id={id + '-help'}>{help[stat]}</span>
      </div>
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
        <Badge stat="memory" value={memory + '/' + maxMemory} label={'Memory · ' + memory + ' of ' + maxMemory + ' MU used'} />
        <Badge stat="tags" value={tags} label={tags + (tags === 1 ? ' tag' : ' tags')} warning={tags > 0} />
      </>
    )}
  </div>
}
