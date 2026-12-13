'use client'

import Image from 'next/image'
import { type KeyboardEvent, useId, useRef, useState } from 'react'
import { type TourView, tourViews } from '@/content/tour'
import { SweepStage } from './sweep/sweep-stage'

type ShotProps = {
  view: TourView
  first: boolean
}

function Shot({ view, first }: ShotProps) {
  return (
    <>
      {(['light', 'dark'] as const).map((theme) => (
        <picture key={theme} className={theme === 'light' ? 'block dark:hidden' : 'hidden dark:block'}>
          {first ? (
            <source
              srcSet={`/screenshots/tour/${view.id}-${theme}-960.webp 960w, /screenshots/tour/${view.id}-${theme}.webp 1950w`}
              sizes="(max-width: 1024px) calc(100vw - 40px), 974px"
              type="image/webp"
            />
          ) : null}
          <Image
            src={`/screenshots/tour/${view.id}-${theme}.webp`}
            alt={view.alt}
            width={1950}
            height={1260}
            loading={first ? 'eager' : 'lazy'}
            fetchPriority={first ? 'high' : undefined}
            className="h-auto w-full"
          />
        </picture>
      ))}
    </>
  )
}

export function AppTour() {
  const [current, setCurrent] = useState(0)
  const [visited, setVisited] = useState<number[]>([0])
  const baseId = useId()
  const tabRefs = useRef<Array<HTMLButtonElement | null>>([])

  function selectTab(index: number) {
    setCurrent(index)
    setVisited((previous) => (previous.includes(index) ? previous : [...previous, index]))
  }

  function onKeyDown(event: KeyboardEvent<HTMLButtonElement>, index: number) {
    const last = tourViews.length - 1
    const keys: Record<string, number> = {
      ArrowRight: index === last ? 0 : index + 1,
      ArrowLeft: index === 0 ? last : index - 1,
      l: index === last ? 0 : index + 1,
      h: index === 0 ? last : index - 1,
      Home: 0,
      End: last,
    }
    const next = keys[event.key]
    if (next === undefined) return
    event.preventDefault()
    selectTab(next)
    tabRefs.current[next]?.focus()
  }

  return (
    <div className="flex flex-col-reverse">
      <div className="wrap relative z-20">
        <div className="mx-auto mt-5 w-full max-w-hero">
          <div
            role="tablist"
            aria-label="Views of the desktop app"
            className="flex gap-1 overflow-x-auto sm:justify-center"
          >
            {tourViews.map((view, index) => (
              <button
                key={view.id}
                ref={(node) => {
                  tabRefs.current[index] = node
                }}
                role="tab"
                type="button"
                id={`${baseId}-tab-${view.id}`}
                aria-selected={index === current}
                aria-controls={`${baseId}-panel-${view.id}`}
                tabIndex={index === current ? 0 : -1}
                onClick={() => selectTab(index)}
                onKeyDown={(event) => onKeyDown(event, index)}
                className="press shrink-0 rounded-panel px-3 py-2 text-feature text-muted hover:text-fg focus-visible:text-brand aria-selected:bg-tile aria-selected:text-fg aria-selected:focus-visible:text-brand"
              >
                {view.label}
              </button>
            ))}
          </div>
          <p aria-live="polite" className="mt-3 text-feature text-muted sm:text-center">
            {tourViews[current]?.caption}
          </p>
        </div>
      </div>
      <SweepStage>
        <div className="window grid">
          {tourViews.map((view, index) => (
            <div
              key={view.id}
              role="tabpanel"
              id={`${baseId}-panel-${view.id}`}
              aria-labelledby={`${baseId}-tab-${view.id}`}
              aria-hidden={index !== current}
              tabIndex={index === current ? 0 : -1}
              className={`col-start-1 row-start-1 transition-opacity duration-150 ease-out ${index === current ? 'opacity-100' : 'invisible opacity-0'}`}
            >
              {index === 0 || visited.includes(index) ? <Shot view={view} first={index === 0} /> : null}
            </div>
          ))}
        </div>
      </SweepStage>
    </div>
  )
}
