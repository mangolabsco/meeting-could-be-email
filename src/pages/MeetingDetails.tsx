import { Link, Navigate, useParams } from "react-router";
import { api, type Meeting, type TimelineEvent } from "../api";
import { NotesEditor } from "../components/NotesEditor";
import {
  formatCents,
  formatDateTime,
  formatDuration,
  formatOffset,
} from "../format";
import { useLoad } from "../hooks";

function describe(e: TimelineEvent): string {
  switch (e.kind) {
    case "started":
      return "Meeting started";
    case "paused":
      return "Paused";
    case "resumed":
      return "Resumed";
    case "finished":
      return "Meeting finished";
    case "headcount": {
      const n = Math.abs(e.delta ?? 0);
      const who = `${n} ${e.gradeName ?? "person"}`;
      return (e.delta ?? 0) > 0 ? `${who} joined` : `${who} left`;
    }
  }
}

export default function MeetingDetails() {
  const { id = "" } = useParams();
  const { data: m, error } = useLoad(() => api.getMeeting(id));

  if (error) return <p className="error">Could not load this meeting: {error}</p>;
  if (!m) return <p className="hint">Loading…</p>;
  // A meeting that is still going is handled by the counter page.
  if (m.status !== "finished") return <Navigate to="/counter" replace />;

  return <Details m={m} />;
}

function Details({ m }: { m: Meeting }) {
  const start = m.startedAtMs;
  return (
    <section>
      <p className="crumb">
        <Link to="/">← Home</Link>
      </p>
      <h1>{m.name}</h1>
      <p className="hint">
        {formatDateTime(m.startedAtMs)}
        {m.endedAtMs !== null && ` – ${formatDateTime(m.endedAtMs)}`}
      </p>

      <div className="totals">
        <div className="card">
          <p className="label">Time</p>
          <p className="big num" aria-label="Elapsed time">
            {formatDuration(m.elapsedMs)}
          </p>
        </div>
        <div className="card">
          <p className="label">Total cost</p>
          <p className="big num" aria-label="Total cost">
            {formatCents(m.costCents)}
          </p>
        </div>
      </div>

      <h2>Grades and rates (frozen at start)</h2>
      <ul className="grade-list">
        {m.grades.map((g) => (
          <li key={g.gradeId} className="grade-row">
            <span className="grade-name">{g.name}</span>
            <span className="num">{formatCents(g.centsPerHour)}/hour</span>
            <span className="hint">{g.headcount} at the end</span>
          </li>
        ))}
      </ul>

      <h2>Timeline</h2>
      <p className="hint">Time since the meeting started, pauses included.</p>
      <ol className="timeline">
        {m.timeline.map((e, i) => (
          <li key={i}>
            <span className="num hint">{formatOffset(e.atMs - start)}</span> {describe(e)}
          </li>
        ))}
      </ol>

      <NotesEditor initial={m.notes} save={(notes) => api.setNotes(m.id, notes)} />
    </section>
  );
}
