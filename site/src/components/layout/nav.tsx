'use client'

import Link from 'next/link'
import { useEffect, useRef, useState } from 'react'
import { DownloadButton } from '@/components/ui/download-button'
import { GithubIcon, Wordmark } from '@/components/ui/icons'
import { ThemeToggle } from '@/components/ui/theme-toggle'
import { cratesUrl, npmUrl, releasesUrl, repoUrl } from '@/content/site'

const links = [
  { label: 'Docs', href: '/docs' },
  { label: 'Releases', href: releasesUrl },
  { label: 'npm', href: npmUrl },
  { label: 'crates.io', href: cratesUrl },
]

const mobileLinks = [...links, { label: 'GitHub', href: repoUrl }]

export function Nav() {
  const [open, setOpen] = useState(false)
  const menuButtonRef = useRef<HTMLButtonElement>(null)

  useEffect(() => {
    if (!open) return

    function handleKeyDown(event: KeyboardEvent) {
      if (event.key !== 'Escape') return
      setOpen(false)
      menuButtonRef.current?.focus()
    }

    document.addEventListener('keydown', handleKeyDown)
    return () => document.removeEventListener('keydown', handleKeyDown)
  }, [open])

  return (
    <header className="sticky top-0 z-30 bg-nav backdrop-blur-md">
      <a
        href="#main"
        className="sr-only focus:not-sr-only focus:fixed focus:top-3 focus:left-3 focus:z-50 focus:bg-accent focus:px-4 focus:py-2 focus:text-ui focus:font-medium focus:text-accent-fg"
      >
        Skip to main content
      </a>
      <div className="flex h-16 w-full items-center justify-between px-6">
        <Link href="/" aria-label="kuizer home" className="flex items-center focus-visible:text-brand">
          <Wordmark />
        </Link>
        <nav aria-label="Primary" className="flex items-center gap-1">
          {links.map((link) =>
            link.href.startsWith('/') ? (
              <Link
                key={link.href}
                href={link.href}
                prefetch={false}
                className="hidden px-3 py-2 text-ui text-muted transition-colors duration-200 hover:text-fg focus-visible:text-fg focus-visible:transition-none md:inline-flex"
              >
                {link.label}
              </Link>
            ) : (
              <a
                key={link.href}
                href={link.href}
                className="hidden px-3 py-2 text-ui text-muted transition-colors duration-200 hover:text-fg focus-visible:text-fg focus-visible:transition-none md:inline-flex"
              >
                {link.label}
              </a>
            ),
          )}
          <a
            href={repoUrl}
            className="hidden items-center gap-1.5 px-3 py-2 text-ui text-muted transition-colors duration-200 hover:text-fg focus-visible:text-fg focus-visible:transition-none sm:inline-flex"
          >
            <GithubIcon size={14} />
            GitHub
          </a>
          <ThemeToggle />
          <DownloadButton size="sm" short />
          <button
            type="button"
            ref={menuButtonRef}
            aria-expanded={open}
            aria-controls="mobile-nav"
            aria-label={open ? 'Close navigation menu' : 'Open navigation menu'}
            onClick={() => setOpen((value) => !value)}
            className="inline-flex size-9 items-center justify-center text-muted hover:bg-inset hover:text-fg focus-visible:text-fg md:hidden"
          >
            <svg
              width="18"
              height="18"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              strokeWidth="1.75"
              strokeLinecap="round"
              aria-hidden="true"
            >
              {open ? <path d="M6 6l12 12M18 6 6 18" /> : <path d="M4 7h16M4 12h16M4 17h16" />}
            </svg>
          </button>
        </nav>
      </div>
      {open ? (
        <nav
          id="mobile-nav"
          aria-label="Mobile navigation"
          className="border-t border-line bg-bg px-6 py-4 md:hidden"
        >
          <ul>
            {mobileLinks.map((link) => (
              <li key={link.href}>
                <a
                  href={link.href}
                  onClick={() => setOpen(false)}
                  className="flex min-h-10 items-center text-ui text-muted hover:text-fg focus-visible:text-fg"
                >
                  {link.label}
                </a>
              </li>
            ))}
          </ul>
        </nav>
      ) : null}
    </header>
  )
}
