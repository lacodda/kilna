import { useLayoutEffect, useRef } from 'react'
import { sampleStyle } from '@/lib/styleBrick'

/** The smallest a sample is drawn before it is let run past its edge. */
const SMALLEST = 0.35

/** The most of a title a sample is written in: the letters are looked at,
 *  not the words read. */
const MOST_LETTERS = 26

/** A title cut to a sample's length, at the end of a word where it has one. */
export function sampleWords(title: string): string {
  const words = title.trim()
  if (words.length <= MOST_LETTERS) return words
  const cut = words.slice(0, MOST_LETTERS + 1)
  const space = cut.lastIndexOf(' ')
  return space > MOST_LETTERS / 2 ? cut.slice(0, space) : cut.slice(0, MOST_LETTERS)
}

/**
 * A lettering's sample on one line, drawn smaller where its box is too narrow
 * for it (v1.6). A sample of the publication's own title is as long as the
 * title, and most samples set their letters' size themselves. Measured again
 * when the box or the letters change: a typeface arrives after the words.
 */
export function FittedSample({ words, css }: { words: string; css: string | null }) {
  const box = useRef<HTMLSpanElement>(null)
  const line = useRef<HTMLSpanElement>(null)

  useLayoutEffect(() => {
    const outer = box.current
    const inner = line.current
    if (outer === null || inner === null || typeof ResizeObserver === 'undefined') return
    const fit = () => {
      const width = inner.offsetWidth
      if (width === 0) return
      const scale = Math.max(SMALLEST, Math.min(1, outer.clientWidth / width))
      inner.style.scale = scale === 1 ? '' : String(scale)
    }
    const watch = new ResizeObserver(fit)
    watch.observe(outer)
    watch.observe(inner)
    return () => watch.disconnect()
  }, [words, css])

  return (
    <span ref={box} className="flex w-full min-w-0 justify-center">
      <span ref={line} className="shrink-0" style={sampleStyle(css)}>
        {words}
      </span>
    </span>
  )
}
