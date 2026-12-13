'use client'

import { clsx } from 'clsx'
import { type Dispatch, type RefObject, useCallback, useEffect, useLayoutEffect, useRef } from 'react'
import { PageBar, Sidebar, Statusbar, Titlebar } from './chrome'
import { type Box, keyAction } from './keys'
import { Duplicates, EmptyList, Explorer, History, ItemList, rowDomId } from './lists'
import { type State, cursorOf, isSection } from './model'
import { Projects, SpaceMap, Summary } from './overview'
import { Confirm, Palette, SelectionBar, Shortcuts, ToastLine } from './panels'
import type { Action } from './reducer'
import { SettingsPage, StartPage } from './settings'

type Props = {
  state: State
  dispatch: Dispatch<Action>
}

type DesktopProps = Props & {
  rootRef: RefObject<HTMLDivElement | null>
}

const windowKeys = ['k', ',', 'b']
const navKeys = ['ArrowDown', 'ArrowUp', 'j', 'k']
const deletingFor = 650
const leavingFor = 150
const scanStepFor = 110
const toastFor = 6000

type PageProps = Props & {
  onMeasure: (box: Box) => void
}

function Page({ state, dispatch, onMeasure }: PageProps) {
  if (state.settingsOpen) return <SettingsPage state={state} dispatch={dispatch} />
  const { view, mode } = state
  if (isSection(view)) return <ItemList key={view} state={state} dispatch={dispatch} section={view} />
  if (view === 'overview') {
    if (mode === 'map') return <SpaceMap state={state} dispatch={dispatch} onMeasure={onMeasure} />
    if (mode === 'projects') return <Projects state={state} dispatch={dispatch} />
    return <Summary state={state} dispatch={dispatch} />
  }
  if (view === 'explorer') return <Explorer state={state} dispatch={dispatch} />
  if (view === 'duplicates') return <Duplicates state={state} dispatch={dispatch} />
  if (view === 'history') return <History state={state} dispatch={dispatch} />
  return <EmptyList key={view} state={state} dispatch={dispatch} />
}

function useTimers(state: State, dispatch: Dispatch<Action>) {
  const phase = state.cleaning?.phase
  const step = state.scan?.step
  const { toast } = state

  useEffect(() => {
    if (!phase) return
    const timer = window.setTimeout(
      () => dispatch(phase === 'deleting' ? { type: 'cleaned' } : { type: 'left', at: Date.now() }),
      phase === 'deleting' ? deletingFor : leavingFor,
    )
    return () => window.clearTimeout(timer)
  }, [phase, dispatch])

  useEffect(() => {
    if (step === undefined) return
    const timer = window.setTimeout(() => dispatch({ type: 'scan-step' }), scanStepFor)
    return () => window.clearTimeout(timer)
  }, [step, dispatch])

  useEffect(() => {
    if (!toast || toast.busy) return
    const timer = window.setTimeout(() => dispatch({ type: 'toast-dismiss' }), toastFor)
    return () => window.clearTimeout(timer)
  }, [toast, dispatch])
}

export function Desktop({ state, dispatch, rootRef }: DesktopProps) {
  const boxRef = useRef<Box>({ w: 960, h: 540 })
  const stateRef = useRef(state)
  const insideRef = useRef(false)
  const { theme, accent } = state.settings
  const cursor = cursorOf(state)
  const typing = state.filtering || state.overlay !== null
  const place = `${state.screen} ${state.view} ${state.mode} ${state.settingsOpen} ${state.confirm === null} ${state.selection.length > 0}`
  const onMeasure = useCallback((box: Box) => {
    boxRef.current = box
  }, [])

  useTimers(state, dispatch)

  useLayoutEffect(() => {
    stateRef.current = state
  }, [state])

  useEffect(() => {
    const root = rootRef.current
    if (typing || !root || root === document.activeElement) return
    const active = document.activeElement
    const lost = active === document.body && insideRef.current
    if (lost || root.contains(active)) root.focus({ preventScroll: true })
  }, [typing, place, rootRef])

  useEffect(() => {
    const root = rootRef.current
    if (!root) return

    function onKeyDown(event: KeyboardEvent) {
      const target = event.target as HTMLElement
      const ctrl = event.ctrlKey || event.metaKey
      if (event.altKey || target.closest('dialog')) return
      if (target.matches('input') && !(ctrl && windowKeys.includes(event.key))) return
      if (target.closest('button') && [' ', 'Enter'].includes(event.key)) return
      if (target.matches('[data-nav]') && !ctrl && navKeys.includes(event.key)) return
      const answer = keyAction(
        stateRef.current,
        { key: event.key, code: event.code, ctrl, shift: event.shiftKey, repeat: event.repeat },
        boxRef.current,
      )
      if (!answer) return
      event.preventDefault()
      if (answer === 'leave') {
        insideRef.current = false
        target.blur()
        return
      }
      dispatch(answer)
    }

    function onClick(event: MouseEvent) {
      const target = event.target as HTMLElement
      if (event.detail === 0 || target.closest('input, label, dialog')) return
      root?.focus({ preventScroll: true })
    }

    function onFocusIn() {
      insideRef.current = true
    }

    function onFocusOut(event: FocusEvent) {
      if (event.relatedTarget && !root?.contains(event.relatedTarget as Node)) insideRef.current = false
    }

    function onPointerDown(event: PointerEvent) {
      if (!root?.contains(event.target as Node)) insideRef.current = false
    }

    root.addEventListener('focusin', onFocusIn)
    root.addEventListener('focusout', onFocusOut)
    document.addEventListener('pointerdown', onPointerDown)
    root.addEventListener('keydown', onKeyDown)
    root.addEventListener('click', onClick)
    return () => {
      root.removeEventListener('focusin', onFocusIn)
      root.removeEventListener('focusout', onFocusOut)
      document.removeEventListener('pointerdown', onPointerDown)
      root.removeEventListener('keydown', onKeyDown)
      root.removeEventListener('click', onClick)
    }
  }, [dispatch, rootRef])

  return (
    <div
      ref={rootRef}
      role="application"
      tabIndex={-1}
      aria-label="Working copy of the kuizer desktop app with sample data"
      aria-activedescendant={cursor ? rowDomId(cursor) : undefined}
      data-accent={accent}
      className={clsx(
        'desktop group/app @container/app relative flex h-desktop w-full flex-col overflow-hidden rounded-window border border-app-line bg-app-bg text-left font-sans text-app-body text-app-fg shadow-[0_30px_60px_-20px_rgb(0_0_0/0.5)] outline-none select-none focus-visible:border-app-action-line md:h-desktop-wide [&_:focus-visible]:outline-none',
        theme === 'dark' && 'scheme-dark',
        theme === 'light' && 'scheme-light',
      )}
    >
      <Titlebar state={state} dispatch={dispatch} />
      {state.screen === 'start' ? (
        <StartPage state={state} dispatch={dispatch} />
      ) : (
        <div className="flex min-h-0 flex-1">
          <Sidebar state={state} dispatch={dispatch} />
          <div className="relative flex min-w-0 flex-1 flex-col">
            <PageBar state={state} dispatch={dispatch} />
            <Page state={state} dispatch={dispatch} onMeasure={onMeasure} />
            <div className="pointer-events-none relative z-5 h-0">
              <div className="absolute inset-x-3 bottom-3 flex flex-col items-center gap-2">
                <ToastLine state={state} dispatch={dispatch} />
                <Confirm state={state} dispatch={dispatch} />
              </div>
            </div>
            <SelectionBar state={state} dispatch={dispatch} />
          </div>
        </div>
      )}
      <Statusbar state={state} />
      {state.overlay === 'palette' ? <Palette state={state} dispatch={dispatch} /> : null}
      {state.overlay === 'shortcuts' ? <Shortcuts dispatch={dispatch} /> : null}
    </div>
  )
}
