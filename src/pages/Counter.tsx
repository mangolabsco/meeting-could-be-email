import { useState } from "react";
import { api, type Grade, type Meeting } from "../api";
import { LiveCounter } from "../components/LiveCounter";
import { NewCounter } from "../components/NewCounter";
import { useLoad } from "../hooks";

async function loadCounter(): Promise<{ active: Meeting | null; grades: Grade[] }> {
  const [active, grades] = await Promise.all([api.getActiveMeeting(), api.listGrades()]);
  return { active, grades };
}

/** Shows the unfinished meeting if there is one, otherwise the new-counter form. */
export default function Counter() {
  const { data, error } = useLoad(loadCounter);
  // undefined = nothing changed locally yet, so show what the backend said.
  const [local, setLocal] = useState<Meeting | undefined>(undefined);

  if (error) return <p className="error">Could not load the counter: {error}</p>;
  if (!data) return <p className="hint">Loading…</p>;

  const meeting = local ?? data.active;
  return meeting ? (
    <LiveCounter meeting={meeting} onChange={setLocal} />
  ) : (
    <NewCounter grades={data.grades} onStarted={setLocal} />
  );
}
