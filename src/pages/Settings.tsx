import { useState } from "react";
import { api, errorMessage } from "../api";
import { GradeForm } from "../components/GradeForm";
import { centsToInput, formatCents } from "../format";
import { useLoad } from "../hooks";

export default function Settings() {
  const { data: grades, error, reload } = useLoad(api.listGrades);
  const [editing, setEditing] = useState<string | null>(null);
  const [deleteError, setDeleteError] = useState<string | null>(null);

  async function remove(id: string) {
    setDeleteError(null);
    try {
      await api.deleteGrade(id);
      await reload();
    } catch (e) {
      setDeleteError(errorMessage(e));
    }
  }

  return (
    <section>
      <h1>Settings</h1>
      <p className="hint">
        Grades and rates are copied into a meeting when it starts. Changing them later never
        alters meetings that already started.
      </p>

      {error && <p className="error">Could not load grades: {error}</p>}
      {deleteError && <p className="error">{deleteError}</p>}

      {grades && grades.length === 0 && (
        <p className="empty">No grades yet. Add your first grade below to start counting.</p>
      )}

      {grades && grades.length > 0 && (
        <ul className="grade-list">
          {grades.map((g) =>
            editing === g.id ? (
              <li key={g.id}>
                <GradeForm
                  initial={{ name: g.name, rate: centsToInput(g.rateCents) }}
                  submitLabel="Save"
                  onCancel={() => setEditing(null)}
                  onSubmit={async (name, rate) => {
                    await api.updateGrade(g.id, name, rate);
                    setEditing(null);
                    await reload();
                  }}
                />
              </li>
            ) : (
              <li key={g.id} className="grade-row">
                <span className="grade-name">{g.name}</span>
                <span className="num">{formatCents(g.rateCents)}/hour</span>
                <span className="actions">
                  <button type="button" onClick={() => setEditing(g.id)} aria-label={`Edit ${g.name}`}>
                    Edit
                  </button>
                  <button
                    type="button"
                    className="danger"
                    onClick={() => void remove(g.id)}
                    aria-label={`Delete ${g.name}`}
                  >
                    Delete
                  </button>
                </span>
              </li>
            ),
          )}
        </ul>
      )}

      <h2>Add a grade</h2>
      <GradeForm
        submitLabel="Add grade"
        resetOnSuccess
        onSubmit={async (name, rate) => {
          await api.addGrade(name, rate);
          await reload();
        }}
      />
    </section>
  );
}
