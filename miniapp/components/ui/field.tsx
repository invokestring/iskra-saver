import type { ComponentProps } from 'react'
export function Field({
  label,
  value,
  onChange,
  ...props
}: Omit<ComponentProps<'input'>, 'onChange' | 'value'> & {
  label: string
  value: string
  onChange: (value: string) => void
}) {
  return (
    <label className="field">
      {label}
      <input autoComplete="off" value={value} onChange={(event) => onChange(event.target.value)} {...props} />
    </label>
  )
}
