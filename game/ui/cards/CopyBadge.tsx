// Buttons name the copy for screen readers. The number on the art is
// separate from an editable position or a keyboard shortcut.
export function CopyBadge({ copy }: { copy?: number }) {
  return copy ? <span className="abilityCopy" aria-hidden="true">#{copy}</span> : null
}
