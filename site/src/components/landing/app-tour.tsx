'use client'

import { type MouseEvent, useReducer, useRef } from 'react'
import { Desktop } from '@/components/desktop/desktop'
import { type State, initialState } from '@/components/desktop/model'
import { type TourStop, reduce } from '@/components/desktop/reducer'
import { tourFallback, tourStops } from '@/content/tour'
import { SweepStage } from './sweep/sweep-stage'

function stopOf(state: State): TourStop | null {
  if (state.settingsOpen || state.screen === 'start') return null
  if (state.view === 'overview') {
    if (state.mode === 'map') return 'map'
    return state.mode === 'summary' ? 'overview' : null
  }
  return tourStops.find((stop) => stop.id === state.view)?.id ?? null
}

export function AppTour() {
  const [state, dispatch] = useReducer(reduce, initialState)
  const windowRef = useRef<HTMLDivElement>(null)
  const current = stopOf(state)
  const caption = tourStops.find((stop) => stop.id === current)?.caption ?? tourFallback

  function open(event: MouseEvent, stop: TourStop) {
    dispatch({ type: 'tour', stop })
    if (event.detail > 0) windowRef.current?.focus({ preventScroll: true })
  }

  return (
    <div className="flex flex-col-reverse">
      <div className="wrap relative z-20">
        <div className="mx-auto mt-5 w-full max-w-hero">
          <fieldset
            aria-label="Views of the desktop app"
            className="flex min-w-0 gap-1 overflow-x-auto sm:justify-center"
          >
            {tourStops.map((stop) => (
              <button
                key={stop.id}
                type="button"
                aria-pressed={stop.id === current}
                onClick={(event) => open(event, stop.id)}
                className="press shrink-0 rounded-panel px-3 py-2 text-feature text-muted hover:text-fg focus-visible:text-brand aria-pressed:bg-tile aria-pressed:text-fg aria-pressed:focus-visible:text-brand"
              >
                {stop.label}
              </button>
            ))}
          </fieldset>
          <p aria-live="polite" className="mt-3 text-feature text-muted sm:text-center">
            {caption}
          </p>
        </div>
      </div>
      <SweepStage>
        <Desktop state={state} dispatch={dispatch} rootRef={windowRef} />
      </SweepStage>
    </div>
  )
}
