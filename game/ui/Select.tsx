import { createElement, type ComponentProps } from 'react'

// The browser mirrors the current option into selectedcontent. An explicit
// button lets the label ellipsize without clipping the chevron or the picker.
export function Select({ children, ...props }: ComponentProps<'select'>) {
  return <select {...props}>
    <button type="button" className="selectValue">{createElement('selectedcontent')}</button>
    {children}
  </select>
}
