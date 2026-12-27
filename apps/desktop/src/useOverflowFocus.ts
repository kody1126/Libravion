// A scroll surface that overflows has to be reachable with the keyboard: the
// user has to be able to read the rest of a long code block or a wide table.
// While it fits, it must not add a stop to the Tab order.

import { useEffect, useState, type RefObject } from 'react'

// The rule, kept apart from the measurement so it can be tested without a
// browser: one pixel of slack, so a rounding difference is not a scroll.
export function overflowsHorizontally(box: { scrollWidth: number; clientWidth: number }): boolean {
  return box.scrollWidth > box.clientWidth + 1
}

export function useOverflowFocus(ref: RefObject<HTMLElement | null>): boolean {
  const [overflows, setOverflows] = useState(false)
  useEffect(() => {
    const element = ref.current
    if (!element) return
    // The content is observed as well, so the answer that grows while it
    // streams in is measured again. React can replace that child, so the
    // observer follows whatever is inside at the moment.
    let observed: Element | null = null
    let observer: ResizeObserver | null = null
    const measure = () => {
      const content = element.firstElementChild
      if (content !== observed) {
        if (observed) observer?.unobserve(observed)
        observed = content
        if (observed) observer?.observe(observed)
      }
      const width = content instanceof HTMLElement
        ? Math.max(element.scrollWidth, content.scrollWidth)
        : element.scrollWidth
      setOverflows(overflowsHorizontally({ scrollWidth: width, clientWidth: element.clientWidth }))
    }
    // The content can grow while the answer streams in, so the box is
    // measured again whenever it changes.
    if (typeof ResizeObserver === 'undefined') {
      measure()
      return
    }
    observer = new ResizeObserver(measure)
    observer.observe(element)
    measure()
    return () => observer.disconnect()
  }, [ref])
  return overflows
}

// The focus contract of a scroll surface. An empty object while the content
// fits: a tab stop that does nothing is noise.
export function scrollSurfaceProps(overflows: boolean, label: string): {
  tabIndex?: number
  role?: string
  'aria-label'?: string
} {
  if (!overflows) return {}
  return { tabIndex: 0, role: 'group', 'aria-label': label }
}
