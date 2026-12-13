'use client'

import { type ReactNode, createContext, useContext, useEffect, useRef, useState } from 'react'

const SeenContext = createContext(true)

export function useSeen(): boolean {
  return useContext(SeenContext)
}

type Props = {
  children: ReactNode
  className: string
}

export function WhenSeen({ children, className }: Props) {
  const ref = useRef<HTMLDivElement>(null)
  const [seen, setSeen] = useState(false)

  useEffect(() => {
    const element = ref.current
    if (!element) return
    const observer = new IntersectionObserver(
      ([entry]) => {
        if (!entry?.isIntersecting) return
        setSeen(true)
        observer.disconnect()
      },
      { threshold: 0.2 },
    )
    observer.observe(element)
    return () => observer.disconnect()
  }, [])

  return (
    <div ref={ref} className={className}>
      <SeenContext.Provider value={seen}>{children}</SeenContext.Provider>
    </div>
  )
}
