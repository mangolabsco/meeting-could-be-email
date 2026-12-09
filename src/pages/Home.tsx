import { Link } from "react-router";
import { api, totalsOf, type MeetingSummary } from "../api";
import {
  formatCents,
  formatDateTime,
  formatDuration,
  formatHoursDecimal,
  formatHoursMinutes,
} from "../format";
import { useLiveTotals, useLoad } from "../hooks";

function ActiveCard({ active }: { active: MeetingSummary }) {
  const { totals } = useLiveTotals(totalsOf(active), active.status === "running");
  const live = totals ?? totalsOf(active);
  return (
    <div className="card active-card">
      <p className={`status status-${active.status}`}>
        {active.status === "running" ? "In progress" : "Paused"}
      </p>
      <h2>{active.name}</h2>
      <div className="readout small">
        <span className="clock num" aria-label="Active meeting elapsed time">
          {formatDuration(live.elapsedMs)}
        </span>
        <span className="cost num" aria-label="Active meeting cost">
          {formatCents(live.costCents)}
        </span>
      </div>
      <Link to="/counter" className="button primary">
        Open counter
      </Link>
    </div>
  );
}

export default function Home() {
  const { data, error } = useLoad(api.getHomeSummary);

  if (error) return <p className="error">Could not load meetings: {error}</p>;
  if (!data) return <p className="hint">Loading…</p>;

  return (
    <section>
      <h1>Meeting cost</h1>

      <div className="totals">
        <div className="card">
          <p className="label">Total time in meetings</p>
          <p className="big num" aria-label="Total hours">
            {formatHoursDecimal(data.totalElapsedMs)} h
          </p>
          <p className="hint">{formatHoursMinutes(data.totalElapsedMs)}</p>
        </div>
        <div className="card">
          <p className="label">Total spent</p>
          <p className="big num" aria-label="Total dollars">
            {formatCents(data.totalCostCents)}
          </p>
          <p className="hint">{data.finished.length} finished meeting{data.finished.length === 1 ? "" : "s"}</p>
        </div>
      </div>

      {data.active ? (
        <ActiveCard active={data.active} />
      ) : (
        <Link to="/counter" className="button primary big">
          New counter
        </Link>
      )}

      <h2>Past meetings</h2>
      {data.finished.length === 0 ? (
        <p className="empty">No finished meetings yet. Start a counter and finish it to see it here.</p>
      ) : (
        <ul className="meeting-list">
          {data.finished.map((m) => (
            <li key={m.id}>
              <Link to={`/meeting/${m.id}`} className="meeting-row">
                <span className="grade-name">{m.name}</span>
                <span className="hint">{formatDateTime(m.startedAtMs)}</span>
                <span className="num">{formatDuration(m.elapsedMs)}</span>
                <span className="num">{formatCents(m.costCents)}</span>
              </Link>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
