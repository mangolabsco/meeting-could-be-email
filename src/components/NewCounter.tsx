import { useState, type FormEvent } from "react";
import { Link } from "react-router";
import { api, errorMessage, isAppError, type Grade, type Meeting } from "../api";
import { formatCents } from "../format";
import { Stepper } from "./Stepper";

/** The draft lives only in this component; Rust first sees the meeting when it starts. */
export function NewCounter({
  grades,
  onStarted,
}: {
  grades: Grade[];
  onStarted: (m: Meeting) => void;
}) {
  const [name, setName] = useState("");
  const [notes, setNotes] = useState("");
  const [counts, setCounts] = useState<Record<string, number>>({});
  const [nameError, setNameError] = useState<string | null>(null);
  const [formError, setFormError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  if (grades.length === 0) {
    return (
      <section>
        <h1>New counter</h1>
        <p className="empty">
          You need at least one grade before you can count a meeting.{" "}
          <Link to="/settings">Add grades in Settings</Link>.
        </p>
      </section>
    );
  }

  async function start(e: FormEvent) {
    e.preventDefault();
    setFormError(null);
    if (name.trim() === "") {
      setNameError("Give the meeting a name or description before starting.");
      return;
    }
    setNameError(null);
    setBusy(true);
    try {
      const headcount = grades.map((g) => ({ gradeId: g.id, count: counts[g.id] ?? 0 }));
      onStarted(await api.startMeeting(name, notes, headcount));
    } catch (err) {
      if (isAppError(err) && err.kind === "blank_meeting_name") setNameError(err.message);
      else setFormError(errorMessage(err));
      setBusy(false);
    }
  }

  const burn = grades.reduce((sum, g) => sum + (counts[g.id] ?? 0) * g.rateCents, 0);

  return (
    <section>
      <h1>New counter</h1>
      <form onSubmit={start} noValidate>
        <div className="field">
          <label>
            Meeting name or description
            <input
              value={name}
              onChange={(e) => setName(e.target.value)}
              aria-invalid={nameError ? true : undefined}
              placeholder="e.g. Weekly status sync"
              autoFocus
            />
          </label>
          {nameError && <p className="error">{nameError}</p>}
        </div>

        <h2>Who is in the room?</h2>
        <ul className="grade-list">
          {grades.map((g) => (
            <li key={g.id} className="grade-row">
              <span className="grade-name">{g.name}</span>
              <span className="num">{formatCents(g.rateCents)}/hour</span>
              <Stepper
                name={g.name}
                value={counts[g.id] ?? 0}
                onChange={(d) =>
                  setCounts((c) => ({ ...c, [g.id]: Math.max(0, (c[g.id] ?? 0) + d) }))
                }
              />
            </li>
          ))}
        </ul>
        <p className="hint">Starting burn rate: {formatCents(burn)}/hour. You can change headcount while the meeting runs.</p>

        <div className="field">
          <label>
            Meeting notes (optional)
            <textarea rows={4} value={notes} onChange={(e) => setNotes(e.target.value)} />
          </label>
        </div>

        {formError && <p className="error">{formError}</p>}
        <button type="submit" className="primary big" disabled={busy}>
          Start meeting
        </button>
      </form>
    </section>
  );
}
