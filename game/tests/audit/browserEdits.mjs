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
