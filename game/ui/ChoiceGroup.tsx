import { type NativeControl } from './disabled.ts'
import { useLayoutEffect, useRef, type ComponentPropsWithoutRef } from 'react'
import { useMotionPreferences } from './motionPreferences.tsx'

// The underline travels between the real buttons, including unequal widths.
// Read both positions after the choice so a resize never leaves stale geometry.
export function ChoiceGroup({ value, children, ...props }: NativeControl<ComponentPropsWithoutRef<'div'>> & {
  value: string | number | boolean | undefined
}) {
  const group = useRef<HTMLDivElement>(null)
  const line = useRef<HTMLElement>(null)
  const previous = useRef<HTMLElement | null>(null)
  const { reduce } = useMotionPreferences()
  useLayoutEffect(() => {
    const row = group.current!
    const mark = line.current!
    const from = previous.current
    const to = row.querySelector<HTMLElement>(':scope > :is([aria-pressed=true], [aria-current=true], label:has(:checked))')
    previous.current = to
    if (reduce || !from || !to || from === to || from.parentElement !== row) return
    const a = from.getBoundingClientRect(), b = to.getBoundingClientRect()
    if (!a.width || !b.width || Math.abs(a.bottom - b.bottom) > 3) return
    const bounds = row.getBoundingClientRect()
    Object.assign(mark.style, {
      display: 'block',
      left: b.left - bounds.left + row.scrollLeft + 'px', width: b.width + 'px',
      top: b.bottom - bounds.top + row.scrollTop - 3 + 'px', color: getComputedStyle(to).getPropertyValue('--c'),
    })
    const light = mark.animate([
      { transform: 'translateX(' + (a.left - b.left) + 'px) scaleX(' + a.width / b.width + ')', opacity: .35 },
      { transform: 'none', opacity: 1, offset: .58 },
      { transform: 'none', opacity: 0 },
    ], { duration: 310, easing: 'cubic-bezier(.28,.72,.3,1)' })
    // A rotation can replace the whole row with a compact picker. Never
    // let the old marker extend beyond the new pane, even for one more slide.
    const clear = () => {
      window.removeEventListener('resize', clear)
      light.onfinish = null
      light.cancel()
      mark.style.display = ''
    }
    window.addEventListener('resize', clear)
    light.onfinish = clear
    return clear
  }, [value, reduce])
  return <div {...props} data-choices="" ref={group}>
    {children}
    <i className="choiceLine" aria-hidden="true" ref={line} />
  </div>
}
