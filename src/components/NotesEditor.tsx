import { useCallback, useEffect, useRef, useState } from "react";
import { errorMessage } from "../api";

const SAVE_DELAY_MS = 500;

/** Notes textarea that auto-saves shortly after typing stops, on blur, and on unmount. */
export function NotesEditor({
  initial,
  save,
}: {
  initial: string;
  save: (notes: string) => Promise<void>;
}) {
  const [value, setValue] = useState(initial);
  const [status, setStatus] = useState<"idle" | "saving" | "saved" | "error">("idle");
  const [error, setError] = useState<string | null>(null);
  const latest = useRef(initial);
  const lastSaved = useRef(initial);
  const timer = useRef<number | undefined>(undefined);
  const saveRef = useRef(save);
  saveRef.current = save;

  const flush = useCallback(async () => {
    window.clearTimeout(timer.current);
    if (latest.current === lastSaved.current) return;
    const text = latest.current;
    setStatus("saving");
    try {
      await saveRef.current(text);
      lastSaved.current = text;
      setStatus("saved");
      setError(null);
    } catch (e) {
      setStatus("error");
      setError(errorMessage(e));
    }
  }, []);

  // Save anything pending when leaving the page.
  useEffect(() => () => void flush(), [flush]);

  return (
    <div className="notes">
      <label htmlFor="meeting-notes">Meeting notes</label>
      <textarea
        id="meeting-notes"
        rows={6}
        value={value}
        placeholder="Decisions, action items, why this could (not) have been an email…"
        onChange={(e) => {
          latest.current = e.target.value;
          setValue(e.target.value);
          window.clearTimeout(timer.current);
          timer.current = window.setTimeout(() => void flush(), SAVE_DELAY_MS);
        }}
        onBlur={() => void flush()}
      />
      <p className="hint" aria-live="polite">
        {status === "saving" && "Saving…"}
        {status === "saved" && "Saved"}
        {status === "error" && <span className="error">Could not save notes: {error}</span>}
      </p>
    </div>
  );
}
