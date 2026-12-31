// Browser translation can move even a space between glossary links.
// Leave the browser's insertBefore and removeChild checks in force.
export function wrapText(element) {
  const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT)
  const nodes = []
  while (walker.nextNode()) nodes.push(walker.currentNode)
  for (const text of nodes) {
    const wrapper = document.createElement('font')
    text.replaceWith(wrapper)
    wrapper.append(text)
  }
  return element.textContent
}

// Some page tools also group the inline elements of a sentence. Moving
// the existing links exercises a different failure than wrapping text.
export function wrapPhrase(element) {
  const font = document.createElement('font')
  font.append(...element.childNodes)
  element.append(font)
}
