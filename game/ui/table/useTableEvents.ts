import { useLayoutEffect, useMemo, useRef } from 'react'

// A mounted control can keep its event bindings across decisions. Forward
// to the last committed render, including its exact offer and pending guard.
// Only for events, never for computing labels or legality during render.
export function useTableEvents<T extends Record<string, (...args: never[]) => unknown>>(handlers: T): T {
  const current = useRef(handlers)
  useLayoutEffect(() => { current.current = handlers })
  return useMemo(() => Object.fromEntries(Object.keys(handlers).map(key =>
    [key, (...args: never[]) => current.current[key](...args)]
  )) as T, [])
}

// Fixed-shape records only. Adding a field also adds its dependency.
export function useShallowStable<T extends Record<string, unknown>>(fields: T): T {
  return useMemo(() => fields, Object.values(fields))
}
