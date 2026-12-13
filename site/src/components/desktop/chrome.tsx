import { clsx } from 'clsx'
import { type Dispatch, Fragment, type KeyboardEvent } from 'react'
import { formatBytes } from '@/shared/helpers/bytes'
import { Icon } from './icons'
import {
  type OverviewMode,
  type State,
  cursorOf,
  isGraded,
  rowIds,
  selectedItems,
  viewBytes,
  viewFigure,
  viewInfo,
  views,
} from './model'
import { Button, Kbd, Segments } from './parts'
import type { Action } from './reducer'

type Props = {
  state: State
  dispatch: Dispatch<Action>
}

export function Titlebar({ state, dispatch }: Props) {
  const start = state.screen === 'start'
  return (
    <div className="flex h-10 shrink-0 items-center gap-4 border-b border-app-line bg-app-panel px-4">
      <span className="text-app-brand leading-none font-semibold">
        kuizer<span className="text-app-accent">.</span>
      </span>
      <span
        className={clsx(
          'flex h-4 min-w-0 flex-1 items-center border-l border-app-line pl-4',
          start ? 'text-app-body text-app-faint' : 'font-mono text-app-caption text-app-muted',
        )}
      >
        <span className="truncate">{start ? 'Choose what to scan' : '~'}</span>
      </span>
      <div className="flex items-center gap-2">
        <Button icon="search" label="Commands" onClick={() => dispatch({ type: 'palette' })}>
          <span className="hidden @2xl/app:inline">Commands</span>
          <span className="hidden @2xl/app:inline">
            <Kbd>Ctrl+K</Kbd>
          </span>
        </Button>
        {start ? null : (
          <>
            <Button
              icon="play"
              label="New scan"
              className="hidden @md/app:flex"
              onClick={() => dispatch({ type: 'new-scan' })}
            >
              New scan
            </Button>
            <Button
              kind="ghost"
              icon="rescan"
              className="hidden @2xl/app:flex"
              disabled={state.scan !== null || state.cleaning !== null}
              onClick={() => dispatch({ type: 'rescan' })}
            >
              Rescan
            </Button>
          </>
        )}
      </div>
    </div>
  )
}

const navLook =
  'flex h-7.75 w-full shrink-0 items-center gap-2 rounded-app border px-2 text-app-body transition-colors duration-100'
const navActive =
  'border-app-selected-line bg-app-selected text-app-accent focus-visible:bg-app-selected-hover'
const navIdle =
  'border-transparent text-app-muted hover:bg-app-control hover:text-app-fg focus-visible:bg-app-control focus-visible:text-app-accent'

function moveFocus(event: KeyboardEvent<HTMLButtonElement>) {
  const by = { ArrowDown: 1, j: 1, ArrowUp: -1, k: -1 }[event.key]
  if (!by || event.ctrlKey) return
  const nav = event.currentTarget.closest('nav')
  const items = [...(nav?.querySelectorAll<HTMLElement>('[data-nav]') ?? [])]
  const at = items.findIndex((item) => item === event.currentTarget)
  if (at < 0) return
  event.preventDefault()
  event.stopPropagation()
  items[(at + by + items.length) % items.length]?.focus()
}

export function Sidebar({ state, dispatch }: Props) {
  const wide = !state.collapsed
  const label = clsx('min-w-0 flex-1 truncate text-left', wide ? 'hidden @2xl/app:inline' : 'hidden')
  const item = clsx(navLook, wide ? 'justify-center @2xl/app:justify-start' : 'justify-center')
  const scanning = state.scan !== null
  return (
    <nav
      aria-label="Sections of the app"
      className={clsx(
        'flex w-12 shrink-0 flex-col border-r border-app-line bg-app-panel px-2 pt-3 pb-2.5',
        wide && '@2xl/app:w-55 @2xl/app:px-2.5',
      )}
    >
      <div
        className={clsx(
          'hidden shrink-0 items-center pb-3 @2xl/app:flex',
          wide ? 'justify-between pl-2' : 'justify-center',
        )}
      >
        {wide ? <span className="font-mono text-app-caption text-app-faint uppercase">Workspace</span> : null}
        <button
          type="button"
          aria-label={wide ? 'Show only icons' : 'Show section names'}
          onClick={() => dispatch({ type: 'sidebar' })}
          className="flex size-6.5 items-center justify-center rounded-app text-app-muted hover:bg-app-control hover:text-app-fg focus-visible:text-app-accent"
        >
          <Icon name={wide ? 'sidebar' : 'sidebar-open'} />
        </button>
      </div>
      <div className="desktop-scroll flex min-h-0 flex-1 flex-col overflow-y-auto">
        {views.map((view) => {
          const active = state.view === view.id && !state.settingsOpen
          const figure = viewFigure(state, view.id)
          return (
            <Fragment key={view.id}>
              {view.heading ? (
                <>
                  <span
                    className={clsx(
                      'hidden px-2 pt-4 pb-2 font-mono text-app-caption text-app-faint uppercase',
                      wide && '@2xl/app:block',
                    )}
                  >
                    {view.heading}
                  </span>
                  <span
                    aria-hidden="true"
                    className={clsx('mx-2 my-1.5 border-t border-app-line', wide && '@2xl/app:hidden')}
                  />
                </>
              ) : null}
              <button
                type="button"
                data-nav
                onKeyDown={moveFocus}
                tabIndex={active || (state.settingsOpen && view.id === 'overview') ? 0 : -1}
                aria-current={active ? 'page' : undefined}
                aria-label={figure ? `${view.label}, ${figure}` : view.label}
                title={view.label}
                onClick={() => dispatch({ type: 'go', view: view.id })}
                className={clsx(item, active ? navActive : navIdle)}
              >
                <Icon name={view.icon} />
                <span className={label}>{view.label}</span>
                {figure ? (
                  <span
                    className={clsx(
                      'hidden font-mono text-app-caption',
                      wide && '@2xl/app:inline',
                      !active && 'text-app-faint',
                    )}
                  >
                    {figure}
                  </span>
                ) : null}
              </button>
            </Fragment>
          )
        })}
      </div>
      <div className="shrink-0 pt-4">
        <button
          type="button"
          data-nav
          onKeyDown={moveFocus}
          tabIndex={state.settingsOpen ? 0 : -1}
          aria-label="Settings"
          aria-current={state.settingsOpen ? 'page' : undefined}
          onClick={() => dispatch({ type: 'settings' })}
          className={clsx(item, state.settingsOpen ? navActive : navIdle)}
        >
          <Icon name="settings" />
          <span className={label}>Settings</span>
          <span
            className={clsx('hidden font-mono text-app-caption text-app-faint', wide && '@2xl/app:inline')}
          >
            Ctrl+,
          </span>
        </button>
        <div
          className={clsx(
            'mt-2 hidden flex-col gap-1 border-t border-app-line px-2 pt-3 font-mono text-app-caption text-app-faint',
            wide && '@2xl/app:flex',
          )}
        >
          <span className="flex items-center gap-2">
            <span
              className={clsx(
                'size-1.25 rounded-full transition-colors duration-150',
                scanning ? 'bg-app-accent' : 'bg-app-bar-strong',
              )}
            />
            {scanning ? 'Scan in progress' : 'Local scan'}
          </span>
          <span>~</span>
          <span>{scanning ? 'Reading folders' : 'just now · 0.8s'}</span>
        </div>
      </div>
    </nav>
  )
}

const modes: [mode: OverviewMode, label: string][] = [
  ['summary', 'Summary'],
  ['projects', 'Projects'],
  ['map', 'Space map'],
]

export function PageBar({ state, dispatch }: Props) {
  const view = viewInfo(state.view)
  const overview = state.view === 'overview' && !state.settingsOpen
  const bytes = viewBytes(state, state.view)
  const look =
    'flex min-h-16 shrink-0 flex-wrap items-center gap-x-3 gap-y-1 border-b border-app-line px-4 py-2 @2xl/app:px-7'
  if (state.settingsOpen) {
    return (
      <div className={look}>
        <span className="font-display text-app-heading font-light">Settings</span>
        <span className="ml-auto font-mono text-app-caption text-app-faint">Changes apply immediately</span>
      </div>
    )
  }
  return (
    <div className={look}>
      <span className="font-display text-app-heading font-light whitespace-nowrap">{view.label}</span>
      {bytes > 0 ? (
        <span className="font-mono text-app-caption text-app-faint">{formatBytes(bytes)}</span>
      ) : null}
      {view.reach ? (
        <span className="hidden font-mono text-app-caption text-app-faint @2xl/app:inline">{view.reach}</span>
      ) : null}
      <span
        aria-live="polite"
        className="ml-auto hidden items-center gap-1.5 font-mono text-app-caption text-app-muted @2xl/app:flex"
      >
        <span
          className={clsx(
            'size-1.25 rounded-full transition-colors duration-150',
            state.scan ? 'bg-app-accent' : 'bg-app-bar-strong',
          )}
        />
        {state.scan ? 'Scanning' : 'Scan complete'}
      </span>
      {overview ? (
        <>
          <Segments
            label="Overview"
            items={modes.map(([mode, label]) => ({
              label,
              active: state.mode === mode,
              onClick: () => dispatch({ type: 'mode', mode }),
            }))}
          />
          <Button
            icon="folder"
            className="hidden @4xl/app:flex"
            onClick={() => dispatch({ type: 'go', view: 'explorer' })}
          >
            Explore disk
            <Icon name="arrow" className="size-3" />
          </Button>
        </>
      ) : null}
      {isGraded(state.view) ? (
        <Button
          icon="check"
          className="ml-auto flex @2xl/app:ml-0"
          disabled={state.cleaning !== null || bytes === 0}
          onClick={() => dispatch({ type: 'select-safe' })}
        >
          Select safe
        </Button>
      ) : null}
    </div>
  )
}

type Mode = { label: string; look: string; hints: [key: string, label: string][] }

const overlayLook = 'bg-app-selected-hover text-app-fg'

function modeOf(state: State): Mode {
  if (state.overlay === 'palette') {
    return { label: 'Palette', look: overlayLook, hints: [['Esc', 'close']] }
  }
  if (state.overlay === 'shortcuts') {
    return { label: 'Shortcuts', look: overlayLook, hints: [['Esc', 'close']] }
  }
  if (state.confirm) {
    return { label: 'Confirm', look: 'bg-app-danger-soft text-app-danger', hints: [['Esc', 'close']] }
  }
  if (state.settingsOpen) return { label: 'Settings', look: overlayLook, hints: [['Esc', 'close']] }
  if (state.filtering) {
    return {
      label: 'Filter',
      look: 'bg-app-control text-app-review',
      hints: [
        ['Enter', 'keep the filter'],
        ['Esc', 'clear it'],
      ],
    }
  }
  if (state.visual) {
    return {
      label: 'Visual',
      look: 'bg-app-accent text-app-on-accent',
      hints: [
        ['J', 'extend the selection'],
        ['Enter', 'delete'],
        ['Esc', 'back to normal'],
      ],
    }
  }
  const look = 'bg-app-control text-app-fg'
  const { view } = state
  if (view === 'overview' || state.screen === 'start') {
    return {
      label: 'Normal',
      look,
      hints: [
        ['Ctrl+K', 'commands'],
        ['?', 'shortcuts'],
      ],
    }
  }
  const selects = isGraded(view) || view === 'trash' || view === 'large'
  const hints: Mode['hints'] = [['J', 'move']]
  if (selects) hints.push(['Space', 'select'])
  if (selects && view !== 'large') hints.push(['V', 'visual'])
  if (view !== 'history') hints.push(['/', 'filter'])
  if (selects) hints.push(['Enter', 'delete'])
  hints.push(['Ctrl+K', 'commands'])
  return { label: 'Normal', look, hints }
}

export function Statusbar({ state }: { state: State }) {
  const mode = modeOf(state)
  const ids = rowIds(state)
  const cursor = cursorOf(state)
  const review = selectedItems(state).filter((item) => item.safety === 'review').length
  return (
    <div className="flex h-8 shrink-0 items-center gap-4 border-t border-app-line bg-app-panel px-3 font-mono text-app-caption text-app-faint">
      <span
        className={clsx(
          'flex h-5 min-w-14 shrink-0 items-center justify-center rounded-app-tag border border-app-line px-1.5 text-app-tiny uppercase transition-colors duration-100',
          mode.look,
        )}
      >
        {mode.label}
      </span>
      <span className="shrink-0">
        {state.screen === 'start' ? 'No scan' : state.scan ? 'Scanning' : 'Scanned just now'}
      </span>
      {state.view === 'artifacts' && cursor && !state.settingsOpen ? (
        <span className="shrink-0 text-app-muted">
          {ids.indexOf(cursor) + 1}/{ids.length}
        </span>
      ) : null}
      {review > 0 ? <span className="shrink-0 text-app-review">{review} review</span> : null}
      <span className="ml-auto hidden min-w-0 items-center justify-end gap-4 overflow-hidden @3xl/app:flex">
        {mode.hints.map(([key, label]) => (
          <span key={label} className="flex shrink-0 items-center gap-1.5">
            <Kbd>{key}</Kbd>
            {label}
          </span>
        ))}
      </span>
    </div>
  )
}
