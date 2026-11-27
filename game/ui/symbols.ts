const symbols: Record<string, string> = {
  credit: '₡',
  click: '◆',
  trash: 'Trash',
  subroutine: '↳',
  interrupt: '↯',
  mu: 'MU',
  recurring: '↻',
  link: 'Link',
}
export function text(s: string) {
  return s.replace(/\[([\w-]+)\]/g, (_, k) => symbols[k] || k)
}
