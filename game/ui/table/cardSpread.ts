import { midX } from './motionElements.ts'

// Draws and reveals share their backdrop and title margins, even when
// they choose different limits for the number and size of the cards.
export function spreadShade(layer: HTMLElement, mat: DOMRect, layout: ReturnType<typeof spreadLayout>) {
  const { cell, caption, font, span, top, height } = layout
  layer.style.setProperty('--caption-width', cell + 'px')
  layer.style.setProperty('--caption-height', caption + 'px')
  layer.style.setProperty('--caption-font', font + 'px')
  const shade = document.createElement('i')
  shade.className = 'spreadShade'
  Object.assign(shade.style, {
    left: midX(mat) - span / 2 + 'px', top: top + 'px', width: span + 'px', height: height + 'px',
  })
  layer.prepend(shade)
  return shade
}

// Only spread into more rows if the extra height buys larger cards.
// Reserve title space separately so the flight rotates about the card.
export function spreadLayout(mat: DOMRect, n: number, center: number, limit = 162, maxRows = 2) {
  const gap = mat.width / n < 70 ? 6 : 10
  function fit(rows: number) {
    const columns = Math.ceil(n / rows)
    const cell = Math.min(limit, (mat.width - 12 - gap * (columns - 1)) / columns)
    const font = Math.max(12, Math.min(20, Math.round(cell * .135)))
    const lines = cell < 56 ? 5 : cell < 88 ? 3 : 2
    const caption = n === 1 ? 0 : 5 + Math.ceil(font * 1.1 * lines)
    const room = (mat.height - 12 - gap * (rows - 1)) / rows
    const width = Math.floor(Math.min(cell, (room - caption) / 1.4))
    return { rows, columns, cell, font, caption, width }
  }
  let layout = fit(1)
  if (n >= 3 && layout.width < 115) {
    for (let rows = 2; rows <= Math.min(maxRows, n); rows++) {
      const candidate = fit(rows)
      if (candidate.width > layout.width) layout = candidate
    }
  }
  const { rows, columns, cell, font, caption, width } = layout
  const rowHeight = width * 1.4 + caption
  const height = rows * rowHeight + (rows - 1) * gap
  const top = Math.max(mat.top + 6, Math.min(mat.bottom - height - 6, center - height / 2))
  const stages = Array.from({ length: n }, (_, i) => {
    const row = Math.floor(i / columns)
    const count = Math.min(columns, n - row * columns)
    return {
      x: midX(mat) + (i % columns - (count - 1) / 2) * (cell + gap),
      y: top + row * (rowHeight + gap) + width * .7,
    }
  })
  return { width, cell, caption, font, stages, top, height, span: columns * cell + (columns - 1) * gap }
}
