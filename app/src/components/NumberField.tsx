interface NumberFieldProps {
  label: string
  value: number | null
  min: number
  max: number
  step: number
  onChange: (value: number | null) => void
}

export function NumberField({ label, value, onChange, ...limits }: NumberFieldProps) {
  return (
    <label className="font-semibold">
      {label}
      <input
        type="number"
        required
        {...limits}
        className="field mt-1.5 max-w-40"
        value={value ?? ''}
        onChange={(e) => onChange(Number.isFinite(e.target.valueAsNumber) ? e.target.valueAsNumber : null)}
      />
    </label>
  )
}
