// Roving focus keeps segmented controls to one tab stop.
export function moveSegment(event: KeyboardEvent) {
  if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
  const group = event.currentTarget as HTMLElement
  const buttons = Array.from(group.querySelectorAll('button:not(:disabled)')) as HTMLButtonElement[]
  const i = buttons.indexOf(event.target as HTMLButtonElement)
  if (i < 0) return
  const n = buttons.length
  const next = new Map([['ArrowLeft', (i+n-1)%n], ['ArrowRight', (i+1)%n], ['Home', 0], ['End', n-1]]).get(event.key)
  if (next == null) return
  event.preventDefault()
  buttons[next].focus()
  buttons[next].click()
}
