// Art can be traced in any units. The crop, SVG viewBox and CSS regions
// must agree even when the map is stretched to keep its pins aligned.
export function painting(width: number, height: number) {
  return {
    width, height, viewBox: '0 0 ' + width + ' ' + height,
    box(x: number, y: number, w: number, h: number) {
      return { left: 100 * x / width + '%', top: 100 * y / height + '%',
        width: 100 * w / width + '%', height: 100 * h / height + '%' }
    },
    // CSS positions the image within the space left after sizing it.
    sample(x: number, y: number, w: number, h: number) {
      const offset = (start: number, space: number) => (space ? 100 * start / space : 0) + '%'
      return {
        backgroundSize: 100 * width / w + '% ' + 100 * height / h + '%',
        backgroundPosition: offset(x, width - w) + ' ' + offset(y, height - h),
      }
    },
  }
}

export const landscape = painting(836, 470)
export const districtArt = painting(768, 512)
export const tallSiteArt = painting(360, 240)
export const siteArt = painting(360, 360 * 419 / 1152)
