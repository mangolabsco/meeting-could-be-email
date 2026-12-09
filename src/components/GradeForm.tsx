import { useState, type FormEvent } from "react";
import { errorMessage, isAppError } from "../api";

interface FieldErrors {
  name?: string;
  rate?: string;
  general?: string;
}

/** Name + rate form used for both adding and editing a grade. `onSubmit` rejects with an AppError. */
export function GradeForm({
  initial = { name: "", rate: "" },
  submitLabel,
  onSubmit,
  onCancel,
  resetOnSuccess = false,
}: {
  initial?: { name: string; rate: string };
  submitLabel: string;
  onSubmit: (name: string, rate: string) => Promise<void>;
  onCancel?: () => void;
  resetOnSuccess?: boolean;
}) {
  const [name, setName] = useState(initial.name);
  const [rate, setRate] = useState(initial.rate);
  const [errors, setErrors] = useState<FieldErrors>({});
  const [busy, setBusy] = useState(false);

  async function submit(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    try {
      await onSubmit(name, rate);
      setErrors({});
      if (resetOnSuccess) {
        setName("");
        setRate("");
      }
    } catch (err) {
      const message = errorMessage(err);
      const kind = isAppError(err) ? err.kind : null;
      if (kind === "blank_grade_name" || kind === "duplicate_grade_name") {
        setErrors({ name: message });
      } else if (kind === "invalid_rate") {
        setErrors({ rate: message });
      } else {
        setErrors({ general: message });
      }
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className="grade-form" onSubmit={submit} noValidate>
      <div className="field">
        <label>
          Grade name
          <input
            value={name}
            onChange={(e) => setName(e.target.value)}
            aria-invalid={errors.name ? true : undefined}
            placeholder="e.g. Senior"
          />
        </label>
        {errors.name && <p className="error">{errors.name}</p>}
      </div>
      <div className="field">
        <label>
          Rate ($ per hour)
          <input
            value={rate}
            inputMode="decimal"
            onChange={(e) => setRate(e.target.value)}
            aria-invalid={errors.rate ? true : undefined}
            placeholder="0.00"
          />
        </label>
        {errors.rate && <p className="error">{errors.rate}</p>}
      </div>
      <div className="actions">
        <button type="submit" className="primary" disabled={busy}>
          {submitLabel}
        </button>
        {onCancel && (
          <button type="button" onClick={onCancel}>
            Cancel
          </button>
        )}
      </div>
      {errors.general && <p className="error">{errors.general}</p>}
    </form>
  );
}
