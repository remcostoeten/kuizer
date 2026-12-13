import type { TourStop } from '@/components/desktop/reducer'

type Stop = {
  id: TourStop
  label: string
  caption: string
}

export const tourStops: Stop[] = [
  {
    id: 'overview',
    label: 'Overview',
    caption: 'What you can reclaim, with the biggest safe wins first. Click around, the window works.',
  },
  {
    id: 'artifacts',
    label: 'Project artifacts',
    caption: 'Click rows or press Space. The bar at the bottom adds up the size before you delete.',
  },
  {
    id: 'map',
    label: 'Space map',
    caption: 'The same folders drawn by size. Open one to go deeper.',
  },
  {
    id: 'caches',
    label: 'Caches',
    caption: 'npm, cargo, pip and the rest. Each cache is marked safe or review.',
  },
  {
    id: 'duplicates',
    label: 'Duplicates',
    caption: 'Files with the same contents, grouped, with the space one copy would save.',
  },
]

export const tourFallback = 'Sample data in a working copy of the app. Nothing here touches your disk.'

export const rubbish = [
  { name: 'node_modules', size: '1.1 GiB' },
  { name: 'target', size: '9.4 GiB' },
  { name: '.next', size: '412 MiB' },
  { name: '.venv', size: '890 MiB' },
  { name: 'npm cache', size: '2.3 GiB' },
  { name: 'ubuntu.iso', size: '5.8 GiB' },
  { name: 'dist', size: '88 MiB' },
  { name: 'browser cache', size: '1.6 GiB' },
  { name: '.gradle', size: '212 MiB' },
  { name: 'old toolchain', size: '640 MiB' },
]
