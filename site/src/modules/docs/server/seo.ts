import 'server-only'
import { docsSite } from '@/shared/config/docs-site'
import { source } from './source'

type DocsPage = NonNullable<ReturnType<typeof source.getPage>>

const imageFile = 'image.png'
const markdownFile = 'content.md'

/**
 * @name absoluteUrl
 * @description Resolves a site path against the configured site URL.
 *
 * @example
 * absoluteUrl("/docs") // "https://kuizer.app/docs"
 */
export function absoluteUrl(path: string) {
  return new URL(path, docsSite.url).toString()
}

/**
 * @name pageImage
 * @description The Open Graph image route segments and URL for a docs page.
 *
 * @example
 * const { url } = pageImage(page) // "/og/docs/guides/theming/image.png"
 */
export function pageImage(page: DocsPage) {
  const segments = [...page.slugs, imageFile]
  return { segments, url: `/og/docs/${segments.join('/')}` }
}

/**
 * @name pageMarkdown
 * @description The route segments and URL of a docs page rendered as Markdown.
 *
 * @example
 * const { url } = pageMarkdown(page) // "/md/docs/guides/theming/content.md"
 */
export function pageMarkdown(page: DocsPage) {
  const segments = [...page.slugs, markdownFile]
  return { segments, url: `/md/docs/${segments.join('/')}` }
}

/**
 * @name pageBreadcrumbs
 * @description The trail from the docs root to a page, using the titles of the
 * pages it passes through. Folders without an index page are skipped.
 *
 * @example
 * pageBreadcrumbs(page) // [{ name: "Docs", url: "/docs" }, { name: "Install", url: "/docs/install" }]
 */
export function pageBreadcrumbs(page: DocsPage) {
  const trail = [
    { name: 'Home', url: '/' },
    { name: 'Docs', url: docsSite.basePath },
  ]
  for (let depth = 1; depth <= page.slugs.length; depth++) {
    const ancestor = source.getPage(page.slugs.slice(0, depth))
    if (ancestor) trail.push({ name: ancestor.data.title, url: ancestor.url })
  }
  return trail
}

function stripMarkdown(text: string) {
  return text
    .replace(/\[([^\]]+)\]\([^)]+\)/g, '$1')
    .replace(/`([^`]+)`/g, '$1')
    .replace(/\*\*([^*]+)\*\*/g, '$1')
    .replace(/\*([^*]+)\*/g, '$1')
    .replace(/\s+/g, ' ')
    .trim()
}

function extractFaqEntries(markdown: string) {
  const entries: Array<{ question: string; answer: string }> = []
  const sections = markdown.split(/^##\s+/m).slice(1)
  for (const section of sections) {
    const [heading, ...rest] = section.split('\n')
    const question = heading ? stripMarkdown(heading) : ''
    const answer = stripMarkdown(rest.join(' '))
    if (question && answer) entries.push({ question, answer })
  }
  return entries
}

/**
 * @name pageJsonLd
 * @description Schema.org TechArticle, BreadcrumbList, and (on /docs/faq)
 * FAQPage data for a docs page, safe to inline in a script tag.
 *
 * @example
 * <script type="application/ld+json" dangerouslySetInnerHTML={{ __html: pageJsonLd(page) }} />
 */
export function pageJsonLd(page: DocsPage, faqMarkdown?: string) {
  const pageUrl = absoluteUrl(page.url)
  const graph: Array<Record<string, unknown>> = [
    {
      '@type': 'TechArticle',
      '@id': `${pageUrl}#article`,
      headline: page.data.title,
      description: page.data.description ?? docsSite.description,
      url: pageUrl,
      mainEntityOfPage: pageUrl,
      image: absoluteUrl(pageImage(page).url),
      inLanguage: 'en',
      dateModified: page.data.lastModified?.toISOString(),
      author: {
        '@type': 'Person',
        '@id': `${docsSite.url}/#author`,
        name: docsSite.author.name,
        url: docsSite.author.url,
      },
      publisher: {
        '@type': 'Organization',
        '@id': `${docsSite.url}/#organization`,
        name: docsSite.name,
        url: docsSite.url,
        logo: {
          '@type': 'ImageObject',
          url: absoluteUrl('/brand/sweep/icons/app-512.png'),
          width: 512,
          height: 512,
        },
      },
    },
    {
      '@type': 'BreadcrumbList',
      itemListElement: pageBreadcrumbs(page).map((crumb, index) => ({
        '@type': 'ListItem',
        position: index + 1,
        name: crumb.name,
        item: absoluteUrl(crumb.url),
      })),
    },
  ]

  if (faqMarkdown) {
    const entries = extractFaqEntries(faqMarkdown)
    if (entries.length > 0) {
      graph.push({
        '@type': 'FAQPage',
        '@id': `${pageUrl}#faq`,
        url: pageUrl,
        inLanguage: 'en',
        mainEntity: entries.map((entry) => ({
          '@type': 'Question',
          name: entry.question,
          acceptedAnswer: {
            '@type': 'Answer',
            text: entry.answer,
          },
        })),
      })
    }
  }

  return JSON.stringify({ '@context': 'https://schema.org', '@graph': graph }).replace(/</g, '\\u003c')
}
