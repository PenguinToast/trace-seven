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

// Native tooltips and assistive labels can't render the credit gem.
export function creditWords(s: string) {
  return s.replace(/(\b\d+|X)?₡/g, (_, n) => n ? n + (n === '1' ? ' credit' : ' credits') : 'credits')
}
