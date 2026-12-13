import { useEffect, useState, useSyncExternalStore } from 'react'

const reducedMotionQuery = '(prefers-reduced-motion: reduce)'

function subscribeReducedMotion(onChange: () => void) {
  const query = window.matchMedia(reducedMotionQuery)
  query.addEventListener('change', onChange)
  return () => query.removeEventListener('change', onChange)
}

function readReducedMotion() {
  return window.matchMedia(reducedMotionQuery).matches
}

function serverReducedMotion() {
  return false
}

/**
 * @name useRotation
 * @description Steps an index through 0..length-1 on a fixed interval and
 * wraps around. It keeps its current index when paused, when the user prefers
 * reduced motion, or when there is nothing to rotate to.
 *
 * @example
 * const index = useRotation(commands.length, 5000, hovered)
 */
export function useRotation(length: number, interval: number, paused = false): number {
  const [index, setIndex] = useState(0)
  const reduced = useSyncExternalStore(subscribeReducedMotion, readReducedMotion, serverReducedMotion)

  useEffect(() => {
    if (paused || reduced || length < 2) return
    const timer = window.setInterval(() => setIndex((current) => (current + 1) % length), interval)
    return () => window.clearInterval(timer)
  }, [length, interval, paused, reduced])

  return index
}
