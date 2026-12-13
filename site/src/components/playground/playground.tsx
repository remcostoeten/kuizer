'use client'

import { useEffect, useLayoutEffect, useReducer, useRef, useState } from 'react'
import { useSeen } from '@/components/landing/when-seen'
import { demoCommand, discoveryOrder, scanTotals } from '@/content/demo'
import { TooltipLayer } from '@/components/ui/tooltip-layer'
import { formatBytes } from '@/shared/helpers/bytes'
import { DiskBar } from './disk-bar'
import { foundIds, foundTotal, initialState, onDiskIds } from './model'
import { reduce } from './reducer'
import { ShellView } from './shell-view'
import { Tui, type Flash } from './tui'

function placeCursor(root: HTMLElement, position: number) {
  const table = root.querySelector<HTMLElement>('[data-table]')
  if (!table) return
  const row = table.querySelector<HTMLElement>(`[data-position="${position}"]`)
  table.style.setProperty('--cursor-y', `${row?.offsetTop ?? 0}px`)
  table.style.setProperty('--cursor-h', `${row?.offsetHeight ?? 0}px`)
  table.toggleAttribute('data-cursor', row !== null)
}

function scrollRowIntoView(root: HTMLElement, position: number) {
  const table = root.querySelector<HTMLElement>('[data-table]')
  const row = root.querySelector<HTMLElement>(`[data-position="${position}"]`)
  if (!table || !row) return
  const header = table.firstElementChild instanceof HTMLElement ? table.firstElementChild.offsetHeight : 0
  const top = row.offsetTop - header
  const bottom = row.offsetTop + row.offsetHeight
  if (top < table.scrollTop) table.scrollTop = top
  else if (bottom > table.scrollTop + table.clientHeight) table.scrollTop = bottom - table.clientHeight
}

export function Playground() {
  const [state, dispatch] = useReducer(reduce, undefined, initialState)
  const [flash, setFlash] = useState<Flash | null>(null)
  const seen = useSeen()
  const rootRef = useRef<HTMLElement>(null)
  const stateRef = useRef(state)
  const scanning = state.screen === 'tui' && !state.scan.finished
  const finished = state.screen === 'tui' && state.scan.finished
  const overlayKind = state.screen === 'tui' ? state.overlay.kind : 'none'
  const message = state.message
  const lastRun = state.runs[state.runs.length - 1]
  const deletingId = lastRun?.ids.find((id) => state.items[id]?.status === 'deleting') ?? null

  useEffect(() => {
    stateRef.current = state
  }, [state])

  useEffect(() => {
    if (state.screen !== 'boot' || !seen) return
    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
      dispatch({ type: 'launch' })
      return
    }
    const done = state.typed >= demoCommand.length
    if (done) {
      const timer = window.setTimeout(() => dispatch({ type: 'launch' }), 450)
      return () => window.clearTimeout(timer)
    }
    const delay = state.typed === 0 ? 900 : 40 + Math.random() * 50
    const timer = window.setTimeout(() => dispatch({ type: 'typed' }), delay)
    return () => window.clearTimeout(timer)
  }, [seen, state.screen, state.typed])

  const [announced, setAnnounced] = useState({ finished, overlayKind, message, text: '' })
  let announcementText = announced.text
  if (finished && !announced.finished) {
    announcementText = `Scan finished. ${foundIds(state).length} items found, ${formatBytes(foundTotal(state))}.`
  } else if (overlayKind !== announced.overlayKind && overlayKind !== 'none') {
    announcementText =
      overlayKind === 'confirm'
        ? 'Delete confirmation opened. Press y to confirm or n to cancel.'
        : 'Keyboard help opened.'
  } else if (message !== announced.message && message) {
    announcementText = message
  }
  if (
    announcementText !== announced.text ||
    finished !== announced.finished ||
    overlayKind !== announced.overlayKind ||
    message !== announced.message
  ) {
    setAnnounced({ finished, overlayKind, message, text: announcementText })
  }

  useEffect(() => {
    if (!scanning) return
    const onDisk = onDiskIds(stateRef.current)
    const ids = discoveryOrder.filter((id) => onDisk.includes(id))
    const total = scanTotals.seconds * 1000
    const started = performance.now()
    const timers = ids.map((id, index) => {
      const at = 320 + ((index + Math.random() * 0.6) / ids.length) * (total - 600)
      return window.setTimeout(() => dispatch({ type: 'reveal', id }), at)
    })
    const ticker = window.setInterval(() => {
      const progress = Math.min((performance.now() - started) / total, 1)
      const eased = 1 - (1 - progress) ** 2
      dispatch({ type: 'progress', dirs: scanTotals.dirs * eased, files: scanTotals.files * eased })
    }, 80)
    timers.push(
      window.setTimeout(() => {
        window.clearInterval(ticker)
        dispatch({ type: 'finish', elapsed: scanTotals.seconds })
      }, total),
    )
    return () => {
      for (const timer of timers) window.clearTimeout(timer)
      window.clearInterval(ticker)
    }
  }, [scanning])

  useEffect(() => {
    if (deletingId === null) return
    const timer = window.setTimeout(() => dispatch({ type: 'deleted', id: deletingId }), 260)
    return () => window.clearTimeout(timer)
  }, [deletingId])

  useEffect(() => {
    const root = rootRef.current
    if (!root || state.screen !== 'tui') return
    const active = document.activeElement
    const inside = active !== null && root.contains(active)
    if (inside) root.focus({ preventScroll: true })
  }, [state.screen])

  useEffect(() => {
    const root = rootRef.current
    if (!root || state.screen !== 'tui') return
    scrollRowIntoView(root, state.cursor)
    if (
      document.activeElement instanceof HTMLElement &&
      document.activeElement.hasAttribute('data-position')
    ) {
      const next = root.querySelector<HTMLElement>(`[data-position="${state.cursor}"]`)
      if (next && next !== document.activeElement) next.focus({ preventScroll: true })
    }
  }, [state.cursor, state.screen])

  useLayoutEffect(() => {
    if (state.screen === 'tui' && rootRef.current) placeCursor(rootRef.current, state.cursor)
  })

  useEffect(() => {
    const root = rootRef.current
    if (!root) return

    function onKeyDown(event: globalThis.KeyboardEvent) {
      if (event.target instanceof HTMLInputElement || event.target instanceof HTMLTextAreaElement) return
      if (event.metaKey || event.ctrlKey || event.altKey) return
      const current = stateRef.current
      if (current.screen === 'boot') {
        event.preventDefault()
        dispatch({ type: 'launch' })
        return
      }
      if (current.screen !== 'tui') return
      if (event.key === 'Tab' || /^F\d+$/.test(event.key)) return
      if (
        event.target instanceof HTMLButtonElement &&
        !event.target.hasAttribute('data-position') &&
        (event.key === 'Enter' || event.key === ' ')
      ) {
        return
      }
      event.preventDefault()
      setFlash({ key: event.key, at: performance.now() })
      dispatch({ type: 'key', key: event.key })
    }

    function onClick(event: globalThis.MouseEvent) {
      const current = stateRef.current
      if (current.screen === 'boot') {
        root?.focus({ preventScroll: true })
        return
      }
      if (current.screen !== 'tui') return
      if (event.target instanceof HTMLElement && event.target.closest('button, input, textarea, dialog'))
        return
      const row = root?.querySelector<HTMLElement>(`[data-position="${current.cursor}"]`)
      ;(row ?? root)?.focus({ preventScroll: true })
    }

    root.addEventListener('keydown', onKeyDown)
    root.addEventListener('click', onClick)
    return () => {
      root.removeEventListener('keydown', onKeyDown)
      root.removeEventListener('click', onClick)
    }
  }, [])

  const title =
    state.screen === 'tui' ? demoCommand : state.screen === 'boot' ? 'shell' : 'shell · q brought you here'

  return (
    <section
      ref={rootRef}
      tabIndex={-1}
      data-playground=""
      aria-label="kuizer demo. A terminal you can drive with the keyboard."
      className="frame term flex min-h-0 flex-1 flex-col font-mono text-terminal transition-colors duration-200 ease-out md:text-terminal-wide"
    >
      <div className="flex shrink-0 items-center gap-2 border-b border-line px-3 py-2">
        <span className="flex gap-1.5" aria-hidden="true">
          <i className="size-2.5 rounded-full bg-traffic-red" />
          <i className="size-2.5 rounded-full bg-traffic-yellow" />
          <i className="size-2.5 rounded-full bg-traffic-green" />
        </span>
        <span className="text-muted ml-2 truncate">{title}</span>
        <span className="text-faint ml-auto hidden whitespace-nowrap text-micro sm:inline">
          {state.screen === 'tui'
            ? 'keyboard works here, and so does the mouse'
            : state.screen === 'shell'
              ? `type kuizer to reopen the list`
              : 'press any key to skip'}
        </span>
      </div>
      <DiskBar state={state} dispatch={dispatch} />
      {state.screen === 'tui' ? (
        <Tui state={state} dispatch={dispatch} flash={flash} />
      ) : (
        <ShellView state={state} dispatch={dispatch} />
      )}
      <TooltipLayer rootRef={rootRef} />
      <output aria-live="polite" aria-atomic="true" className="sr-only">
        {announced.text}
      </output>
    </section>
  )
}
