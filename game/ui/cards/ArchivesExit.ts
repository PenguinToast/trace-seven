import { Component, type RefObject } from 'react'
import { duration } from '../animationSpeed.ts'
import { appendEffect, trackFlight, type FlightStop } from '../table/motionLifecycle.ts'
import { pickMotion } from './pickMotion.ts'

type Props = {
  table: RefObject<HTMLElement | null>
  timeline: string
  step: number
  quote?: string
}

// Release the native modal and its focus trap as soon as the decision
// advances. Reuse the detached surface for the brief, inert dissolve.
export class ArchivesExit extends Component<Props> {
  private stop?: FlightStop

  getSnapshotBeforeUpdate(prev: Props) {
    const { table, timeline, step, quote } = this.props
    if (!prev.quote || quote || timeline !== prev.timeline || step <= prev.step) return null
    const sheet = table.current?.querySelector<HTMLDialogElement>('dialog[open]:has(> div > .quickArchives)')
    if (!sheet || !pickMotion(sheet) || sheet.querySelector('dialog[open]')) return null
    const scroll = [sheet, ...sheet.querySelectorAll<HTMLElement>('.quickCards, .quickSources')]
      .map(el => ({ el, top: el.scrollTop, left: el.scrollLeft }))
    return { sheet, box: sheet.getBoundingClientRect(), scroll }
  }

  componentDidUpdate(prev: Props, _: unknown, old?: ReturnType<ArchivesExit['getSnapshotBeforeUpdate']>) {
    if (prev.step !== this.props.step || prev.timeline !== this.props.timeline) this.stop?.()
    const table = this.props.table.current
    if (!old || !table || old.sheet.isConnected || table.querySelector('dialog[open]')) return
    const { sheet, box, scroll } = old
    const shade = document.createElement('div')
    shade.className = 'archivesExit'
    shade.inert = true
    shade.setAttribute('aria-hidden', 'true')
    sheet.classList.add('archivesLeaving')
    // Inert excludes native focus and clicks. Remove the bindings used
    // by board-wide shortcuts and card lookups as well.
    for (const el of sheet.querySelectorAll<HTMLElement>('button, li, [id]')) {
      el.removeAttribute('id')
      for (const key of Object.keys(el.dataset)) if (key !== 'verb') delete el.dataset[key]
    }
    Object.assign(sheet.style, { left: box.x + 'px', top: box.y + 'px',
      width: box.width + 'px', height: box.height + 'px', margin: '0' })
    shade.append(sheet)
    appendEffect(table, shade)
    for (const { el, top, left } of scroll) if (top || left) el.scrollTo(left, top)
    const fade = shade.animate([{ opacity: 1 }, { opacity: 0 }], {
      duration: duration(185), easing: 'ease-out', fill: 'forwards',
    })
    this.stop = trackFlight([fade], () => { shade.remove(); this.stop = undefined }, [table])
  }

  componentWillUnmount() { this.stop?.() }
  render() { return null }
}
