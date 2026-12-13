import { clsx } from 'clsx'
import { type Dispatch, useEffect, useRef } from 'react'
import { formatBytes } from '@/shared/helpers/bytes'
import { commands, foundCommands, motions } from './commands'
import { Icon } from './icons'
import { type State, allItems, goesToTrash, plural, selectedItems, sum } from './model'
import { Button, Empty, Kbd, Title } from './parts'
import type { Action } from './reducer'

type Props = {
  state: State
  dispatch: Dispatch<Action>
}

function removalNote(trashed: number, lasting: number) {
  if (trashed === 0) return 'Items will be deleted permanently.'
  if (lasting === 0) return 'Items will move to the trash.'
  return `${trashed} to the trash, ${plural(lasting, 'item')} deleted for good`
}

export function SelectionBar({ state, dispatch }: Props) {
  const items = selectedItems(state)
  const open = items.length > 0
  const bytes = sum(items)
  const review = items.filter((item) => item.safety === 'review').length
  const trashed = items.filter((item) => goesToTrash(item, state.settings.deleteMode)).length
  const busy = state.cleaning !== null
  return (
    <div
      aria-hidden={!open}
      inert={!open}
      className={clsx(
        'shrink-0 overflow-hidden bg-app-elevated transition-[height,opacity] duration-150 ease-out',
        open ? 'h-14.5 opacity-100' : 'h-0 opacity-0',
      )}
    >
      <div className="flex h-14.5 items-center gap-3 border-t border-app-line px-3 @2xl/app:px-5.5">
        <button
          type="button"
          aria-label="Clear the selection"
          onClick={() => dispatch({ type: 'clear' })}
          className="hidden size-6.5 shrink-0 items-center justify-center rounded-app text-app-muted hover:bg-app-hover hover:text-app-fg focus-visible:text-app-accent @2xl/app:flex"
        >
          <Icon name="close" />
        </button>
        <div className="flex min-w-0 flex-1 flex-col gap-0.5">
          <span
            aria-live="polite"
            className="flex items-baseline gap-3 text-app-body font-medium whitespace-nowrap"
          >
            {plural(items.length, 'item')} selected
            <span className="hidden font-mono text-app-caption text-app-accent @2xl/app:inline">
              {formatBytes(bytes)}
            </span>
          </span>
          <span className="truncate font-mono text-app-caption text-app-muted">
            {review > 0 ? <span className="text-app-review">{review} review · </span> : null}
            {removalNote(trashed, items.length - trashed)}
          </span>
        </div>
        <Button className="hidden @2xl/app:flex" disabled={busy} onClick={() => dispatch({ type: 'clear' })}>
          Clear
          <Kbd>Esc</Kbd>
        </Button>
        <Button kind="danger" icon="trash" disabled={busy} onClick={() => dispatch({ type: 'delete' })}>
          {trashed > 0 ? 'Move to trash' : `Delete ${formatBytes(bytes)}`}
          <span className="hidden @2xl/app:inline">
            <Kbd>Enter</Kbd>
          </span>
        </Button>
      </div>
    </div>
  )
}

const floating =
  'animate-app-rise rounded-app-dialog border border-app-line-strong bg-app-elevated shadow-[0_12px_32px_rgb(0_0_0/0.3)]'

export function Confirm({ state, dispatch }: Props) {
  if (!state.confirm) return null
  const { ids, cancel } = state.confirm
  const items = allItems(state).filter((item) => ids.includes(item.id))
  const size = formatBytes(sum(items))
  const trash = items.some((item) => item.section === 'trash')
  const large = items.some((item) => item.section === 'large')
  const onlyTrash = items.every((item) => item.section === 'trash')
  const onlyLarge = items.every((item) => item.section === 'large')
  const title = onlyTrash
    ? `Empty the trash, ${size}?`
    : onlyLarge
      ? `Move ${plural(items.length, 'large file')} to the trash, ${size}?`
      : `Remove ${plural(items.length, 'item')}, ${size}?`
  const action = onlyTrash ? 'Empty the trash' : onlyLarge ? 'Move to trash' : 'Remove'
  return (
    <div
      role="alertdialog"
      aria-label={title}
      className={`${floating} pointer-events-auto flex w-full max-w-135 flex-col gap-2 p-3`}
    >
      <Title>{title}</Title>
      {trash ? (
        <p className="text-app-small text-app-danger">
          Emptying the trash cannot be undone. Items kuizer moved there earlier can no longer be restored.
        </p>
      ) : null}
      {large ? (
        <p className="text-app-small text-app-muted">
          Large files are personal files. They are moved to the trash, never deleted for good, so History can
          put them back.
        </p>
      ) : null}
      <div className="flex justify-end gap-2">
        <Button
          className={clsx('flex', cancel && 'bg-app-hover text-app-accent')}
          onClick={() => dispatch({ type: 'confirm-cancel' })}
        >
          Cancel
        </Button>
        <Button
          kind={onlyLarge ? 'primary' : 'danger'}
          className={clsx('flex', !cancel && (onlyLarge ? 'bg-app-selected-hover' : 'bg-app-danger-hover'))}
          onClick={() => dispatch({ type: 'confirm' })}
        >
          {action}
        </Button>
      </div>
    </div>
  )
}

export function ToastLine({ state, dispatch }: Props) {
  const { toast } = state
  return (
    <div aria-live="polite" className="contents">
      {toast ? (
        <div
          className={`${floating} pointer-events-auto flex min-h-9 max-w-130 items-center gap-2 py-1.5 pr-1.5 pl-3 text-app-small`}
        >
          {toast.busy ? (
            <span className="size-1.25 shrink-0 animate-pulse rounded-full bg-app-accent" />
          ) : (
            <Icon name="check" className="size-3 text-app-ok" />
          )}
          <span className="min-w-0 pr-2">{toast.text}</span>
          {toast.busy ? null : (
            <Button kind="ghost" onClick={() => dispatch({ type: 'toast-dismiss' })}>
              Dismiss
            </Button>
          )}
        </div>
      ) : null}
    </div>
  )
}

export function Palette({ state, dispatch }: Props) {
  const inputRef = useRef<HTMLInputElement>(null)
  const listRef = useRef<HTMLDivElement>(null)
  const found = foundCommands(state.query)
  const active = Math.min(state.active, found.length - 1)

  useEffect(() => {
    inputRef.current?.focus({ preventScroll: true })
  }, [])

  useEffect(() => {
    const list = listRef.current
    const row = list?.querySelector<HTMLElement>('[data-current]')
    if (!list || !row) return
    const above = row.offsetTop - list.scrollTop
    const below = above + row.offsetHeight - list.clientHeight
    if (above < 0) list.scrollTop += above
    else if (below > 0) list.scrollTop += below
  }, [active])

  function run(index: number) {
    const command = found[index]
    if (!command || command.blocked?.(state)) return
    dispatch({ type: 'overlay-close' })
    dispatch(command.action)
  }

  function onKeyDown(event: React.KeyboardEvent<HTMLInputElement>) {
    event.stopPropagation()
    const ctrl = event.ctrlKey || event.metaKey
    const down =
      event.key === 'ArrowDown' || (event.key === 'Tab' && !event.shiftKey) || (ctrl && event.key === 'n')
    const up =
      event.key === 'ArrowUp' || (event.key === 'Tab' && event.shiftKey) || (ctrl && event.key === 'p')
    if (down || up) {
      event.preventDefault()
      if (found.length > 0) {
        dispatch({ type: 'active', index: (active + (down ? 1 : -1) + found.length) % found.length })
      }
    }
    if (event.key === 'Enter') {
      event.preventDefault()
      run(active)
    }
    if (event.key === 'Escape' || (ctrl && event.key.toLowerCase() === 'k')) {
      event.preventDefault()
      dispatch({ type: 'overlay-close' })
    }
  }

  return (
    <div className="absolute inset-0 z-10 flex animate-app-in flex-col items-center bg-app-scrim px-3 pt-16 @2xl/app:pt-27.5">
      <button
        type="button"
        tabIndex={-1}
        aria-label="Close the command palette"
        onClick={() => dispatch({ type: 'overlay-close' })}
        className="absolute inset-0 cursor-default"
      />
      <dialog
        open
        aria-label="Command palette"
        className="relative m-0 flex w-full max-w-130 flex-col rounded-app-dialog border border-app-line-strong bg-app-elevated text-app-body text-app-fg"
      >
        <div className="border-b border-app-line p-2">
          <input
            ref={inputRef}
            type="text"
            aria-controls="desktop-palette"
            aria-activedescendant={found[active] ? `desktop-command-${active}` : undefined}
            aria-label="Type a command"
            placeholder="Type a command"
            value={state.query}
            spellCheck={false}
            autoComplete="off"
            onChange={(event) => dispatch({ type: 'query', text: event.target.value })}
            onKeyDown={onKeyDown}
            className="h-8.5 w-full rounded-app border border-app-accent bg-app-panel px-2.5 text-base text-app-fg placeholder:text-app-faint focus:outline-none md:text-app-body"
          />
        </div>
        <div
          ref={listRef}
          id="desktop-palette"
          className="desktop-scroll relative max-h-70 overflow-y-auto overscroll-contain px-1.5 py-1 @2xl/app:max-h-85"
        >
          {found.map((command, index) => {
            const reason = command.blocked?.(state)
            const current = index === active
            return (
              <button
                key={command.label}
                type="button"
                id={`desktop-command-${index}`}
                tabIndex={-1}
                data-current={current || undefined}
                aria-disabled={Boolean(reason)}
                onPointerMove={() => {
                  if (!current) dispatch({ type: 'active', index })
                }}
                onMouseDown={(event) => event.preventDefault()}
                onClick={() => run(index)}
                className={clsx(
                  'flex h-8.5 w-full items-center gap-2 rounded-app px-2.5 text-left',
                  current && 'bg-app-selected',
                  reason ? 'text-app-faint' : 'cursor-pointer',
                  !reason && (current ? 'text-app-accent' : 'text-app-muted'),
                )}
              >
                <Icon name={command.icon} />
                <span className="min-w-0 flex-1 truncate">{command.label}</span>
                {reason ? <span className="truncate text-app-caption">{reason}</span> : null}
                {command.keys.map((key) => (
                  <Kbd key={key}>{key}</Kbd>
                ))}
              </button>
            )
          })}
          {found.length === 0 ? <Empty>No command matches</Empty> : null}
        </div>
        <div className="flex items-center gap-1.5 border-t border-app-line px-4 py-2.5 text-app-caption text-app-faint">
          <Kbd>Up</Kbd>
          <Kbd>Down</Kbd>
          <span className="pr-2">move</span>
          <Kbd>Enter</Kbd>
          <span className="pr-2">run</span>
          <Kbd>Esc</Kbd>
          close
        </div>
      </dialog>
    </div>
  )
}

export function Shortcuts({ dispatch }: Pick<Props, 'dispatch'>) {
  const ref = useRef<HTMLDialogElement>(null)
  const groups: [title: string, rows: [label: string, keys: string[]][]][] = [
    ['Move and select', motions],
    ...(['General', 'Sections', 'Lists', 'View'] as const).map((group): [string, [string, string[]][]] => [
      group,
      commands
        .filter((command) => command.group === group && command.keys.length > 0)
        .map((command) => [command.label, command.keys]),
    ]),
  ]

  useEffect(() => {
    ref.current?.focus({ preventScroll: true })
  }, [])

  return (
    <div className="absolute inset-0 z-10 flex animate-app-in items-center justify-center bg-app-scrim p-3">
      <button
        type="button"
        tabIndex={-1}
        aria-label="Close the keyboard shortcuts"
        onClick={() => dispatch({ type: 'overlay-close' })}
        className="absolute inset-0 cursor-default"
      />
      <dialog
        ref={ref}
        open
        aria-label="Keyboard shortcuts"
        tabIndex={-1}
        onKeyDown={(event) => {
          event.stopPropagation()
          if (!['Escape', 'Enter', '?'].includes(event.key)) return
          event.preventDefault()
          dispatch({ type: 'overlay-close' })
        }}
        className="desktop-scroll relative m-0 flex max-h-full w-full max-w-205 flex-col gap-4 overflow-y-auto overscroll-contain rounded-app-dialog border border-app-line-strong bg-app-elevated p-4 text-app-body text-app-fg outline-none"
      >
        <div className="flex items-center gap-1.5 text-app-faint">
          <span className="flex-1">
            <Title>Keyboard shortcuts</Title>
          </span>
          <Kbd>Esc</Kbd>
          close
        </div>
        <div className="grid gap-x-6 gap-y-4 @2xl/app:grid-cols-2">
          {groups.map(([title, rows]) => (
            <div key={title}>
              <p className="pb-1 font-mono text-app-caption text-app-faint uppercase">{title}</p>
              {rows.map(([label, keys]) => (
                <div key={label} className="flex h-6.5 items-center gap-1.5">
                  <span className="min-w-0 flex-1 truncate">{label}</span>
                  {keys.map((key) => (
                    <Kbd key={key}>{key}</Kbd>
                  ))}
                </div>
              ))}
            </div>
          ))}
        </div>
      </dialog>
    </div>
  )
}
