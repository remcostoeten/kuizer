export type Principle = {
  title: string
  body: string
}

export const principles: Principle[] = [
  {
    title: 'A scan never deletes',
    body: 'kuizer lists what it finds and removes only the rows you select.',
  },
  {
    title: 'Checked again before removal',
    body: 'Right before a folder goes, kuizer confirms it is the one it scanned, and not a symlink or a mount point.',
  },
  {
    title: 'Every run is logged',
    body: 'Deletion is permanent by default. Turn on trash mode and you can restore a run from the history.',
  },
]

export type Finding = {
  title: string
  body: string
  command: string
  href: string
}

export const finds: Finding[] = [
  {
    title: 'Project folders',
    body: 'node_modules, .next, dist, Cargo target, .venv, .gradle, Pods and more. A dist folder counts only next to a package.json.',
    command: 'kuizer scan',
    href: '/docs/concepts/detection',
  },
  {
    title: 'App and browser caches',
    body: 'Disk caches of browsers and desktop apps, next to npm, pnpm, cargo, pip, Go and Playwright.',
    command: 'kuizer cache',
    href: '/docs/how-to/clean-package-manager-caches',
  },
  {
    title: 'Large files',
    body: 'Files of 250 MB and more, and downloads older than 90 days.',
    command: 'kuizer big',
    href: '/docs/guides/cli#commands',
  },
  {
    title: 'Package leftovers',
    body: 'pacman, APT, DNF, Zypper, Flatpak, snap and Homebrew caches, and the systemd journal.',
    command: 'kuizer system',
    href: '/docs/guides/cli#commands',
  },
  {
    title: 'Old toolchains',
    body: 'Rust, Node, Python, Java and Go versions. One that a project pins is marked review.',
    command: 'kuizer toolchain',
    href: '/docs/how-to/remove-old-toolchains',
  },
  {
    title: 'Docker and Podman',
    body: 'Dangling images, stopped containers, build cache and unused volumes.',
    command: 'kuizer docker',
    href: '/docs/how-to/docker-disk-space',
  },
  {
    title: 'Git repositories',
    body: 'Loose objects that git gc would pack, and branches already merged.',
    command: 'kuizer git',
    href: '/docs/how-to/clean-git-repositories',
  },
  {
    title: 'Duplicate files',
    body: 'Files with the same contents, found by size and BLAKE3 hash. They are reported and never deleted.',
    command: 'kuizer duplicates',
    href: '/docs/how-to/find-duplicate-files',
  },
]

export const howToGuides = [
  { label: 'Delete node_modules', href: '/docs/how-to/delete-node-modules' },
  { label: 'Clean Cargo target', href: '/docs/how-to/clean-cargo-target' },
  { label: 'Clean Python .venv', href: '/docs/how-to/python-venv-cleanup' },
  { label: 'Clean package caches', href: '/docs/how-to/clean-package-manager-caches' },
  { label: 'Free Docker disk space', href: '/docs/how-to/docker-disk-space' },
  { label: 'Remove old toolchains', href: '/docs/how-to/remove-old-toolchains' },
  { label: 'Free Xcode & macOS space', href: '/docs/how-to/free-xcode-and-macos-developer-space' },
  { label: 'All how-to guides', href: '/docs/how-to' },
] as const

export const neverTouches = [
  'Your home directory itself, system directories, mount points and symlinks.',
  'Browser and app profiles, such as Chrome, Firefox, Discord, Slack and VS Code.',
  '~/.ssh, ~/.gnupg and the keyrings.',
  'Globally installed tools and editor extensions.',
  'Anything you did not select.',
]
