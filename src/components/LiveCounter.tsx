import { useState } from "react";
import { Link, useNavigate } from "react-router";
import { api, errorMessage, totalsOf, type Meeting } from "../api";
import { formatCents, formatDuration } from "../format";
import { useLiveTotals } from "../hooks";
import { NotesEditor } from "./NotesEditor";
import { Stepper } from "./Stepper";

export function LiveCounter({
  meeting,
  onChange,
}: {
  meeting: Meeting;
  onChange: (m: Meeting) => void;
}) {
  const navigate = useNavigate();
  const running = meeting.status === "running";
  const { totals, set, pollError } = useLiveTotals(totalsOf(meeting), running);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  /** Runs one action; its result replaces both the static meeting data and the live numbers. */
  async function act(action: () => Promise<Meeting>, after?: (m: Meeting) => void) {
    setBusy(true);
    setError(null);
    try {
      const m = await action();
      onChange(m);
      set(totalsOf(m));
      after?.(m);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }

  const live = totals ?? totalsOf(meeting);

  return (
    <section className="live">
      <p className="crumb">
        <Link to="/">← Home</Link>
      </p>
      <h1>{meeting.name}</h1>
      <p className={`status status-${meeting.status}`}>{running ? "Running" : "Paused"}</p>

      <div className="readout" role="timer" aria-label="Meeting clock and cost">
        <div className="clock num" aria-label="Elapsed time">
          {formatDuration(live.elapsedMs)}
        </div>
        <div className="cost num" aria-label="Cost so far">
          {formatCents(live.costCents)}
        </div>
      </div>
      <p className="hint" aria-label="Burn rate">
        Burning {formatCents(live.burnCentsPerHour)}/hour
      </p>
      {pollError && <p className="error">Lost contact with the timer: {pollError}</p>}

      <div className="actions">
        {running ? (
          <button type="button" disabled={busy} onClick={() => void act(() => api.pauseMeeting(meeting.id))}>
            Pause
          </button>
        ) : (
          <button
            type="button"
            className="primary"
            disabled={busy}
            onClick={() => void act(() => api.resumeMeeting(meeting.id))}
          >
            Resume
          </button>
        )}
        <button
          type="button"
          className="danger"
          disabled={busy}
          onClick={() =>
            void act(
              () => api.finishMeeting(meeting.id),
              (m) => navigate(`/meeting/${m.id}`),
            )
          }
        >
          Finish meeting
        </button>
      </div>
      {error && <p className="error">{error}</p>}

      <h2>Headcount</h2>
      <ul className="grade-list">
        {meeting.grades.map((g) => (
          <li key={g.gradeId} className="grade-row">
            <span className="grade-name">{g.name}</span>
            <span className="num">{formatCents(g.centsPerHour)}/hour</span>
            <Stepper
              name={g.name}
              value={g.headcount}
              disabled={busy}
              onChange={(delta) => void act(() => api.adjustHeadcount(meeting.id, g.gradeId, delta))}
            />
          </li>
        ))}
      </ul>
      {!running && <p className="hint">Paused: headcount changes count from the moment you resume.</p>}

      <NotesEditor initial={meeting.notes} save={(notes) => api.setNotes(meeting.id, notes)} />
    </section>
  );
}
