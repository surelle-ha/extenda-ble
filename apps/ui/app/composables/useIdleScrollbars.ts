export function useIdleScrollbars() {
  let timer: ReturnType<typeof setTimeout> | undefined
  function reveal() {
    document.documentElement.classList.add('scrollbars-visible')
    if (timer) clearTimeout(timer)
    timer = setTimeout(
      () => document.documentElement.classList.remove('scrollbars-visible'),
      850,
    )
  }
  function edge(event: PointerEvent) {
    if (event.clientX > window.innerWidth - 14) reveal()
  }
  function keyboard(event: KeyboardEvent) {
    if (
      [
        'PageDown',
        'PageUp',
        'ArrowDown',
        'ArrowUp',
        'Home',
        'End',
        ' ',
      ].includes(event.key)
    )
      reveal()
  }
  onMounted(() => {
    document.addEventListener('scroll', reveal, {
      capture: true,
      passive: true,
    })
    window.addEventListener('wheel', reveal, { passive: true })
    window.addEventListener('pointermove', edge, { passive: true })
    window.addEventListener('keydown', keyboard)
  })
  onUnmounted(() => {
    if (timer) clearTimeout(timer)
    document.removeEventListener('scroll', reveal, true)
    window.removeEventListener('wheel', reveal)
    window.removeEventListener('pointermove', edge)
    window.removeEventListener('keydown', keyboard)
    document.documentElement.classList.remove('scrollbars-visible')
  })
}
