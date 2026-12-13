export type TourView = {
  id: string
  label: string
  caption: string
  alt: string
}

export const tourViews: TourView[] = [
  {
    id: 'overview',
    label: 'Overview',
    caption: 'What you can reclaim on this computer, with the biggest safe wins first.',
    alt: 'The overview in the kuizer desktop app: 6.1 GiB to reclaim on a disk scale, the biggest safe wins and the space each section takes',
  },
  {
    id: 'artifacts',
    label: 'Project artifacts',
    caption: 'Select rows with Space. The bar at the bottom adds up the size before you delete.',
    alt: 'The project artifacts list with three rows selected and a bar with the item count, total size and the delete button',
  },
  {
    id: 'map',
    label: 'Space map',
    caption: 'The same folders drawn by size. Open one to go deeper.',
    alt: 'A treemap of the project folders, with the largest folder selected',
  },
  {
    id: 'caches',
    label: 'Caches',
    caption: 'npm, cargo, pip and the rest. Each cache is marked safe or review.',
    alt: 'The developer caches list with npm, cargo, playwright, pip and go-build and their sizes',
  },
  {
    id: 'duplicates',
    label: 'Duplicates',
    caption: 'Files with the same contents, grouped, with the space one copy would save.',
    alt: 'The duplicates view with four groups of identical files',
  },
]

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
