/** `-` / count / `+` control for one grade's headcount. */
export function Stepper({
  name,
  value,
  onChange,
  disabled = false,
}: {
  name: string;
  value: number;
  onChange: (delta: 1 | -1) => void;
  disabled?: boolean;
}) {
  return (
    <div className="stepper">
      <button
        type="button"
        aria-label={`Remove one ${name}`}
        disabled={disabled || value <= 0}
        onClick={() => onChange(-1)}
      >
        −
      </button>
      <output aria-label={`${name} headcount`}>{value}</output>
      <button
        type="button"
        aria-label={`Add one ${name}`}
        disabled={disabled}
        onClick={() => onChange(1)}
      >
        +
      </button>
    </div>
  );
}
