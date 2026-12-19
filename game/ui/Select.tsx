import { type NativeControl } from './disabled.ts'
import { createElement, useLayoutEffect, useRef, type ComponentProps } from 'react'

// The browser mirrors the current option into selectedcontent. An explicit
// button lets the label ellipsize without clipping the chevron or the picker.
export function Select({ children, ...props }: NativeControl<ComponentProps<'select'>>) {
  const label = useRef<HTMLElement>(null)
  useLayoutEffect(() => {
    // Chromium keeps the old clone when only the option text changes (e.g.
    // language or sort mode). Refresh it without replacing the focused select.
    if (!('HTMLSelectedContentElement' in window)) return
    const select = label.current!.closest('select')!
    const option = select.selectedOptions[0]
    if (option && option.textContent !== label.current!.textContent) select.selectedIndex = option.index
  }, [children])
  return <select {...props}>
    <button type="button" className="selectValue">{createElement('selectedcontent', { ref: label })}</button>
    {children}
  </select>
}
