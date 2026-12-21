import creditPath from '../data/creditPath.json' with { type: 'json' }
export const clickFace = 'M4.2 19.8a11 8 -45 1 1 15.6-15.6 11 8 -45 1 1-15.6 15.6Z'
export const clickHands = 'M14 5l-2 7-5 4'
// Leave room for the return arrow above the recurring credit gem.
export const recurringGem = { d: creditPath, transform: 'translate(2 4) scale(.83)', fill: 'currentColor', stroke: 'none' }

export const printedGlyphs = {
  credits: creditPath,
  // Printed memory chip, with a clipped lower corner and five contacts.
  memory: 'M0 3.5h24v14.6h-4.6l-3.8 2.4H0Z M1.8 5.3v13.4h13.3l3.4-2.1V5.3Z' +
    [5, 7.6, 10.2, 12.8, 15.4].map(y => `M20.2 ${y}h2.2v1.25h-2.2Z`).join(''),
  click: clickFace + clickHands,
  recurringCredit: 'M22 6a15 15 0 0 0-20 0M3 2 2 6h4',
  link: 'M21 14h1V3H6v11h10M3 10H2v11h16V10H9',
  trash: 'M4 7l16-2v15h-6a5 5 0 0 0-8-4L4 7l3-3 10-2 3 3M2 11h6M9 18a2 2 0 1 1-.01 0',
  interrupt: 'M2 3h20L12 22ZM12 7v5m0 3v.2',
  branch: 'M5 4v11h15m-6-6 6 6-6 6',
}
