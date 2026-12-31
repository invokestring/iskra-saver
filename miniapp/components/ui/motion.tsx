import { useLayoutEffect, useRef } from 'react'
import { animate, useReducedMotion } from 'motion/react'
import { formatCount } from '@/lib/format'

import { timing } from '@/lib/motion'
export { timing, rubberBand } from '@/lib/motion'
const settle = (duration: number) => ({ type: 'spring', duration, bounce: 0 }) as const
export const spring = settle(timing.page)
export const controlSpring = settle(timing.control)
export const fade = { duration: timing.fade }

export function Counter({ value, from }: { value: number; from?: number }) {
  const reduce = useReducedMotion()
  const shown = useRef(reduce ? value : (from ?? value))
  const counter = useRef<HTMLSpanElement>(null)
  useLayoutEffect(() => {
    if (reduce || value === shown.current) {
      shown.current = value
      return
    }
    if (counter.current) counter.current.textContent = formatCount(shown.current)
    const effect = animate(shown.current, value, {
      duration: timing.page,
      ease: 'easeOut',
      onUpdate: (n) => {
        shown.current = Math.round(n)
        if (counter.current) counter.current.textContent = formatCount(shown.current)
      },
    })
    return () => effect.stop()
  }, [value, reduce])
  return (
    <>
      <span className="sr-only">{formatCount(value)}</span>
      <span aria-hidden ref={counter}>
        {formatCount(value)}
      </span>
    </>
  )
}
