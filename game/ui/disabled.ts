// Only a transient wait or an already-visible boundary should prevent
// focus. A restriction without visible context belongs on DisabledButton.
declare const explained: unique symbol
export type NativeDisabled = false | (true & { readonly [explained]: true })
type Evidence = 'position' | 'count' | 'selection' | 'input' | 'status' | 'unchanged'

// Preserve the contract through components that forward DOM attributes.
export type NativeControl<Props> = Omit<Props, 'disabled' | 'aria-disabled'> & {
  disabled?: NativeDisabled
}

export function pending(waiting: boolean | undefined): NativeDisabled {
  return !!waiting as NativeDisabled
}

export function visibleLimit(reached: boolean | undefined, _evidence: Evidence): NativeDisabled {
  return !!reached as NativeDisabled
}
