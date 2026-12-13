import { clsx } from 'clsx'
import Image from 'next/image'
import { type Dispatch, type ReactNode, useSyncExternalStore } from 'react'
import { readServerTheme, readTheme, subscribeTheme } from '@/shared/helpers/theme'
import type { Accent, Density, ScanOption, State, WindowTheme } from './model'
import { Button, Check } from './parts'
import type { Action } from './reducer'

type Props = {
  state: State
  dispatch: Dispatch<Action>
}

const choice = 'rounded-app border transition-colors duration-100 focus-visible:text-app-accent'
const chosen = 'border-app-accent text-app-fg'
const unchosen = 'border-app-line text-app-muted hover:border-app-line-strong hover:text-app-fg'

function Setting({ title, hint, children }: { title: string; hint: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-1 border-b border-app-line px-2 py-3 last:border-0">
      <span className="text-app-body">{title}</span>
      <span className="text-app-small text-app-faint">{hint}</span>
      <div className="flex flex-wrap gap-2.5 pt-2">{children}</div>
    </div>
  )
}

const accents: [accent: Accent, label: string, dot: string][] = [
  ['orange', 'Orange', 'bg-[light-dark(#ac4700,#ff8e41)]'],
  ['purple', 'Purple', 'bg-[light-dark(#6c35f5,#968dfa)]'],
  ['blue', 'Blue', 'bg-[light-dark(#1463e6,#5a96ff)]'],
  ['teal', 'Teal', 'bg-[light-dark(#0a7567,#22b8a9)]'],
  ['pink', 'Pink', 'bg-[light-dark(#c81e64,#f066a0)]'],
]

const densities: [density: Density, label: string][] = [
  ['comfortable', 'Comfortable'],
  ['compact', 'Compact'],
]

const themes: [theme: WindowTheme, label: string][] = [
  ['dark', 'Dark'],
  ['light', 'Light'],
]

export function SettingsPage({ state, dispatch }: Props) {
  const { settings } = state
  const site = useSyncExternalStore(subscribeTheme, readTheme, readServerTheme)
  const theme = settings.theme ?? site
  const trash = settings.deleteMode === 'trash'
  return (
    <div
      data-scroll
      className="desktop-scroll min-h-0 flex-1 animate-app-in px-4 py-6 group-not-focus-within/app:overflow-y-hidden group-focus-within/app:overflow-y-auto @2xl/app:px-7"
    >
      <div className="mx-auto max-w-162.5">
        <p className="font-display text-app-title font-light">General</p>
        <p className="pt-2 pb-3 text-app-body text-app-muted">Choose how kuizer looks and opens.</p>
        <Setting title="Theme" hint="Applied to the whole window as soon as you pick it.">
          {themes.map(([id, label]) => (
            <button
              key={id}
              type="button"
              aria-pressed={theme === id}
              onClick={() => dispatch({ type: 'setting', patch: { theme: id } })}
              className={clsx('w-42 p-1.5 text-left text-app-body', choice, theme === id ? chosen : unchosen)}
            >
              <span
                className={clsx(
                  'mb-1.5 flex h-18 border border-app-line',
                  id === 'dark' ? 'bg-[#111010] scheme-dark' : 'bg-white scheme-light',
                )}
              >
                <span className="w-1/3 border-r border-[light-dark(#d4d4d4,#2b2b2b)]" />
                <span className="flex flex-1 flex-col gap-1.5 p-2">
                  <span className="h-0.75 w-12 bg-[light-dark(#0a0a0a,#fafafa)]" />
                  <span className="h-0.75 w-18 bg-[light-dark(#696969,#a1a1a1)]" />
                  <span className="h-0.75 w-8 bg-[light-dark(#ac4700,#ff8e41)]" />
                </span>
              </span>
              <span className="px-1">{label}</span>
            </button>
          ))}
        </Setting>
        <Setting title="Accent" hint="The color of the selection, the focus outline and the bars.">
          {accents.map(([id, label, dot]) => (
            <button
              key={id}
              type="button"
              aria-pressed={settings.accent === id}
              onClick={() => dispatch({ type: 'setting', patch: { accent: id } })}
              className={clsx(
                'flex h-6.75 items-center gap-2 px-2 text-app-body',
                choice,
                settings.accent === id ? chosen : unchosen,
              )}
            >
              <span className={`size-2.5 rounded-full ${dot}`} />
              {label}
            </button>
          ))}
        </Setting>
        <Setting title="Density" hint="Compact uses shorter list rows and less vertical padding.">
          {densities.map(([id, label]) => (
            <button
              key={id}
              type="button"
              aria-pressed={settings.density === id}
              onClick={() => dispatch({ type: 'setting', patch: { density: id } })}
              className={clsx(
                'h-6.75 px-2 text-app-body',
                choice,
                settings.density === id ? chosen : unchosen,
              )}
            >
              {label}
            </button>
          ))}
        </Setting>
        <p className="pt-8 font-display text-app-title font-light">Deleting</p>
        <button
          type="button"
          role="switch"
          aria-checked={trash}
          onClick={() => dispatch({ type: 'setting', patch: { deleteMode: trash ? 'permanent' : 'trash' } })}
          className="mt-2 flex w-full items-center gap-4 rounded-app px-2 py-3 text-left text-app-body hover:bg-app-row focus-visible:bg-app-row focus-visible:text-app-accent"
        >
          <span className="flex min-w-0 flex-1 flex-col gap-1">
            Move to the trash
            <span className="text-app-small text-app-faint">
              Project artifacts and caches go to the trash and History can restore them. Off deletes them for
              good. Toolchains, Docker objects and git branches are always deleted for good.
            </span>
          </span>
          <span
            className={clsx(
              'flex h-4 w-7.25 shrink-0 items-center rounded-app border p-0.5 transition-colors duration-100',
              trash ? 'border-app-accent bg-app-selected' : 'border-app-line bg-app-control',
            )}
          >
            <span
              className={clsx(
                'size-2.5 rounded-app-check transition-[translate,background-color] duration-150 ease-out',
                trash ? 'translate-x-3.25 bg-app-accent' : 'bg-app-faint',
              )}
            />
          </span>
        </button>
      </div>
    </div>
  )
}

const scanOptions: [option: ScanOption, title: string, hint: string][] = [
  [
    'large',
    'Large files and folders',
    'Find large files and heavy folders. Old files in Downloads are listed too',
  ],
  ['explorer', 'Disk explorer', 'Measure every folder under the scanned folders to browse them by size'],
  [
    'duplicates',
    'Duplicate files',
    'After the scan, hash files to find identical copies. Reads every file, so it is slower',
  ],
  [
    'caches',
    'Caches',
    'Measure npm, cargo and pip caches, and the caches apps and browsers keep in your home folder',
  ],
  ['trash', 'Trash', 'Measure what is already in the trash'],
  ['toolchains', 'Toolchains', 'Measure the installed versions of rustup, nvm and pyenv'],
]

export function StartPage({ state, dispatch }: Props) {
  return (
    <div
      data-scroll
      className="desktop-scroll min-h-0 flex-1 animate-app-in px-4 py-6 group-not-focus-within/app:overflow-y-hidden group-focus-within/app:overflow-y-auto"
    >
      <div className="mx-auto flex max-w-194.5 flex-col">
        <div className="flex items-center gap-5 pb-4">
          <Image
            src="/brand/kuizer-happy.webp"
            alt=""
            width={300}
            height={300}
            className="size-20 shrink-0"
          />
          <div className="min-w-0 flex-1">
            <p className="font-display text-[calc(var(--app-px)*32)] leading-tight font-light">
              Start a scan
            </p>
            <p className="pt-1 text-app-body text-app-muted">
              Choose what to measure. Nothing is removed until you select it.
            </p>
          </div>
          <Button kind="primary" icon="play" onClick={() => dispatch({ type: 'start-scan' })}>
            Start scan
          </Button>
        </div>
        {scanOptions.map(([option, title, hint]) => {
          const on = state.options[option]
          return (
            <button
              key={option}
              type="button"
              aria-pressed={on}
              onClick={() => dispatch({ type: 'option', option })}
              className="flex items-center gap-4 border-t border-app-line py-3 text-left text-app-body hover:bg-app-row focus-visible:bg-app-row focus-visible:text-app-accent"
            >
              <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                {title}
                <span className="text-app-small text-app-faint">{hint}</span>
              </span>
              <span className="flex w-12 items-center gap-1.5 text-app-muted">
                <Check checked={on} />
                {on ? 'On' : 'Off'}
              </span>
            </button>
          )
        })}
      </div>
    </div>
  )
}
