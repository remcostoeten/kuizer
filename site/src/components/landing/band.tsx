type Props = {
  number: string
  label: string
}

export function Band({ number, label }: Props) {
  return (
    <div aria-hidden="true" className="hatch flex h-9 items-center justify-end border-y border-line">
      <span className="mr-6 bg-bg px-3 font-mono text-micro uppercase tracking-brand text-faint">
        {number} / {label}
      </span>
    </div>
  )
}
