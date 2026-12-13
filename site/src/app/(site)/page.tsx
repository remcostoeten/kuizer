import type { Metadata } from 'next'
import Image from 'next/image'
import Link from 'next/link'
import { AppTour } from '@/components/landing/app-tour'
import { Band } from '@/components/landing/band'
import { HeroField } from '@/components/landing/hero-field'
import { InstallBox } from '@/components/landing/install-box'
import { ReleasePill } from '@/components/landing/release-pill'
import { RunLine } from '@/components/landing/run-line'
import { WhenSeen } from '@/components/landing/when-seen'
import { Footer } from '@/components/layout/footer'
import { Nav } from '@/components/layout/nav'
import { Playground } from '@/components/playground/playground'
import { DownloadButton } from '@/components/ui/download-button'
import { GithubIcon } from '@/components/ui/icons'
import { finds, howToGuides, neverTouches, principles } from '@/content/features'
import { headline, repoUrl, subtitle } from '@/content/site'
import { softwareJsonLd } from '@/content/structured-data'
import { pageOpenGraph } from '@/shared/config/open-graph'

export const metadata: Metadata = {
  alternates: { canonical: '/' },
  openGraph: pageOpenGraph('/'),
}

function delay(milliseconds: number) {
  return { '--delay': `${milliseconds}ms` } as React.CSSProperties
}

export default function HomePage() {
  return (
    <>
      <script type="application/ld+json" dangerouslySetInnerHTML={{ __html: softwareJsonLd() }} />
      <Nav />
      <main id="main" tabIndex={-1} className="focus:outline-none">
        <section className="relative isolate overflow-x-clip pb-24 md:pb-32">
          <HeroField />
          <div className="wrap flex flex-col items-center pt-12 text-center md:pt-16">
            <ReleasePill />
            <h1
              className="enter mt-8 font-display text-hero font-light sm:text-hero-wide md:text-hero-xl"
              style={delay(60)}
            >
              {headline[0]}
              <br />
              {headline[1]}
            </h1>
            <p className="enter mt-6 max-w-lead text-lead text-muted md:text-lead-lg" style={delay(120)}>
              {subtitle.map((line) => (
                <span key={line} className="sm:block">
                  {line}{' '}
                </span>
              ))}
            </p>
            <div className="enter mt-8 flex flex-wrap items-center justify-center gap-2" style={delay(180)}>
              <DownloadButton />
              <a href={repoUrl} aria-label="kuizer on GitHub" className="btn btn-secondary btn-icon">
                <GithubIcon size={18} />
              </a>
            </div>
            <div className="enter mt-5" style={delay(240)}>
              <RunLine />
            </div>
          </div>
          <AppTour />
        </section>

        <Band number="01" label="Finds" />
        <section className="wrap py-20 md:py-28" aria-labelledby="finds">
          <h2 id="finds" className="font-display text-display font-light md:text-display-lg">
            What it finds
          </h2>
          <ul className="mt-10 grid md:mt-14 md:grid-cols-2 md:gap-x-12">
            {finds.map((item) => (
              <li key={item.title} className="border-t border-line py-6">
                <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
                  <h3 className="text-card font-medium">
                    <Link
                      href={item.href}
                      className="transition-colors hover:text-brand focus-visible:text-brand"
                    >
                      {item.title}
                    </Link>
                  </h3>
                  <code className="text-caption-plain text-faint">{item.command}</code>
                </div>
                <p className="mt-2 max-w-feature text-feature text-muted">{item.body}</p>
              </li>
            ))}
          </ul>
          <nav
            aria-label="Cleanup guides"
            className="mt-4 flex flex-wrap items-center gap-x-6 gap-y-2 border-t border-line pt-6 text-ui text-faint"
          >
            <span className="font-mono text-micro uppercase tracking-brand">Guides</span>
            {howToGuides.map((guide) => (
              <Link
                key={guide.href}
                href={guide.href}
                className="text-muted transition-colors hover:text-fg focus-visible:text-brand"
              >
                {guide.label}
              </Link>
            ))}
          </nav>
        </section>

        <Band number="02" label="Terminal" />
        <section className="wrap py-20 md:py-28" aria-labelledby="terminal">
          <h2 id="terminal" className="font-display text-display font-light md:text-display-lg">
            The same scan in your terminal
          </h2>
          <p className="mt-4 max-w-reading text-copy text-muted">
            Click the list and use the real keys. Try <kbd className="key-chip">space</kbd>,{' '}
            <kbd className="key-chip">a</kbd>, <kbd className="key-chip">enter</kbd>, then{' '}
            <kbd className="key-chip">q</kbd> for a shell. Nothing on this page touches your disk.
          </p>
          <WhenSeen className="mt-10 flex h-playground w-full flex-col md:h-playground-wide">
            <Playground />
          </WhenSeen>
        </section>

        <Band number="03" label="Safety" />
        <section className="wrap py-20 md:py-28" aria-labelledby="safety">
          <h2 id="safety" className="font-display text-display font-light md:text-display-lg">
            What it never touches
          </h2>
          <div className="mt-10 grid gap-x-12 md:mt-14 md:grid-cols-2">
            <ul className="text-copy text-muted">
              {neverTouches.map((item) => (
                <li key={item} className="border-t border-line py-4">
                  {item}
                </li>
              ))}
            </ul>
            <ul>
              {principles.map((item) => (
                <li key={item.title} className="border-t border-line py-6">
                  <h3 className="text-card font-medium">{item.title}</h3>
                  <p className="mt-2 text-feature text-muted">{item.body}</p>
                </li>
              ))}
            </ul>
          </div>
          <div className="mt-4 flex flex-wrap gap-x-6 gap-y-2 border-t border-line pt-6 text-ui">
            <Link
              href="/docs/concepts/safety"
              className="text-muted transition-colors hover:text-fg focus-visible:text-brand"
            >
              Safety &amp; deletion checks →
            </Link>
            <Link
              href="/docs/guides/history-and-restore"
              className="text-muted transition-colors hover:text-fg focus-visible:text-brand"
            >
              History &amp; restore →
            </Link>
          </div>
        </section>

        <Band number="04" label="Install" />
        <section
          className="wrap grid items-center gap-10 py-20 md:grid-cols-[auto_minmax(0,1fr)] md:gap-16 md:py-28"
          aria-labelledby="install"
        >
          <Image
            src="/brand/kuizer-happy.webp"
            alt="The kuizer broom, smiling"
            width={300}
            height={300}
            className="mx-auto size-52 md:size-75"
          />
          <div>
            <h2 id="install" className="font-display text-display font-light md:text-display-lg">
              Run it once, or keep it
            </h2>
            <p className="mt-4 text-copy text-muted">
              The desktop app and the terminal tool share one config file and one history.
            </p>
            <div className="mt-8">
              <InstallBox />
            </div>
            <p className="mt-4 text-feature text-muted">
              On Arch Linux: <code className="text-fg">yay -S kuizer-bin</code>
            </p>
            <div className="mt-4 flex flex-wrap gap-x-6 gap-y-2 text-ui">
              <Link
                href="/docs/installation"
                className="text-muted transition-colors hover:text-fg focus-visible:text-brand"
              >
                All install options →
              </Link>
              <Link
                href="/docs/quick-start"
                className="text-muted transition-colors hover:text-fg focus-visible:text-brand"
              >
                Quick start →
              </Link>
              <Link
                href="/docs/faq"
                className="text-muted transition-colors hover:text-fg focus-visible:text-brand"
              >
                FAQ →
              </Link>
            </div>
          </div>
        </section>
      </main>
      <Footer />
    </>
  )
}
