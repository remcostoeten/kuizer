import Link from 'next/link'
import { GithubIcon, Wordmark } from '@/components/ui/icons'
import {
  authorUrl,
  cratesUrl,
  designDocsUrl,
  issuesUrl,
  licenseUrl,
  npmUrl,
  releasesUrl,
  repoUrl,
} from '@/content/site'

const columns = [
  {
    title: 'Project',
    links: [
      { label: 'Releases', href: releasesUrl },
      { label: 'npm', href: npmUrl },
      { label: 'crates.io', href: cratesUrl },
      { label: 'Issues', href: issuesUrl },
    ],
  },
  {
    title: 'Docs',
    links: [
      { label: 'Documentation', href: '/docs' },
      { label: 'Installation', href: '/docs/installation' },
      { label: 'How-to guides', href: '/docs/how-to' },
      { label: 'Compare', href: '/docs/compare' },
      { label: 'Configuration', href: '/docs/configuration' },
      { label: 'Commands', href: '/docs/guides/cli' },
      { label: 'Safety', href: '/docs/concepts/safety' },
      { label: 'FAQ', href: '/docs/faq' },
      { label: 'Design notes', href: designDocsUrl },
      { label: 'Brand assets', href: '/brand' },
    ],
  },
  {
    title: 'Legal',
    links: [{ label: 'MIT license', href: licenseUrl }],
  },
]

const linkClass =
  'text-ui text-faint transition-colors hover:text-fg focus-visible:text-fg focus-visible:transition-none'

export function Footer() {
  return (
    <footer className="border-t border-line">
      <div className="wrap grid gap-10 py-14 md:footer-grid">
        <div className="max-w-footer">
          <Wordmark />
          <p className="mt-4 text-copy-sm text-faint">
            Finds build output, development caches and duplicate files, and removes the ones you select. Runs
            in the terminal and as a desktop app.
          </p>
          <a href={repoUrl} aria-label="kuizer on GitHub" className="icon-btn mt-5 -ml-1.5 inline-flex">
            <GithubIcon size={16} />
          </a>
        </div>
        <nav aria-label="Footer" className="grid grid-cols-2 gap-10 sm:grid-cols-3 md:gap-16">
          {columns.map((column) => (
            <div key={column.title}>
              <h2 className="text-ui font-medium">{column.title}</h2>
              <ul className="mt-3 space-y-2">
                {column.links.map((link) => (
                  <li key={link.href}>
                    {link.href.startsWith('/') ? (
                      <Link href={link.href} prefetch={false} className={linkClass}>
                        {link.label}
                      </Link>
                    ) : (
                      <a href={link.href} className={linkClass}>
                        {link.label}
                      </a>
                    )}
                  </li>
                ))}
              </ul>
            </div>
          ))}
        </nav>
      </div>
      <div className="wrap flex flex-wrap items-center justify-between gap-3 border-t border-line py-5 font-mono text-micro text-faint">
        <span>
          2026,{' '}
          <a
            href={authorUrl}
            className="transition-colors hover:text-fg focus-visible:text-fg focus-visible:transition-none"
          >
            Remco Stoeten
          </a>
        </span>
        <span>MIT</span>
      </div>
    </footer>
  )
}
