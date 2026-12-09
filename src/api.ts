// Typed wrappers over the Rust commands. Types mirror the DTOs in
// crates/meeting-core/src/service.rs and data.rs; money is always integer cents.

import { invoke } from "@tauri-apps/api/core";

export type Status = "running" | "paused" | "finished";

export interface Grade {
  id: string;
  name: string;
  /** Dollars per hour, in cents. */
  rateCents: number;
}

export interface MeetingGrade {
  gradeId: string;
  name: string;
  /** Rate frozen when the meeting started. */
  centsPerHour: number;
  headcount: number;
}

export interface TimelineEvent {
  atMs: number;
  kind: "started" | "paused" | "resumed" | "finished" | "headcount";
  gradeId?: string;
  gradeName?: string;
  delta?: number;
}

export interface Meeting {
  id: string;
  name: string;
  notes: string;
  status: Status;
  startedAtMs: number;
  endedAtMs: number | null;
  elapsedMs: number;
  costCents: number;
  burnCentsPerHour: number;
  grades: MeetingGrade[];
  timeline: TimelineEvent[];
}

/** The small payload polled every tick while a meeting runs. */
export interface Totals {
  id: string;
  status: Status;
  elapsedMs: number;
  costCents: number;
  burnCentsPerHour: number;
}

export interface MeetingSummary {
  id: string;
  name: string;
  status: Status;
  startedAtMs: number;
  endedAtMs: number | null;
  elapsedMs: number;
  costCents: number;
}

export interface HomeSummary {
  totalElapsedMs: number;
  totalCostCents: number;
  /** Finished meetings, newest first. */
  finished: MeetingSummary[];
  active: MeetingSummary | null;
}

export type ErrorKind =
  | "blank_grade_name"
  | "duplicate_grade_name"
  | "invalid_rate"
  | "grade_not_found"
  | "meeting_not_found"
  | "active_meeting_exists"
  | "no_grades"
  | "blank_meeting_name"
  | "not_running"
  | "not_paused"
  | "meeting_finished"
  | "negative_headcount"
  | "unknown_grade"
  | "storage_unavailable"
  | "storage";

export interface AppError {
  kind: ErrorKind;
  message: string;
}

export function isAppError(e: unknown): e is AppError {
  return (
    typeof e === "object" &&
    e !== null &&
    typeof (e as AppError).kind === "string" &&
    typeof (e as AppError).message === "string"
  );
}

/** Command failures reject with an AppError; anything else (e.g. IPC failure) is a string or Error. */
export function errorMessage(e: unknown): string {
  if (isAppError(e)) return e.message;
  if (e instanceof Error) return e.message;
  return String(e);
}

export const totalsOf = (m: Meeting | MeetingSummary): Totals => ({
  id: m.id,
  status: m.status,
  elapsedMs: m.elapsedMs,
  costCents: m.costCents,
  burnCentsPerHour: "burnCentsPerHour" in m ? m.burnCentsPerHour : 0,
});

export const api = {
  listGrades: () => invoke<Grade[]>("list_grades"),
  addGrade: (name: string, rate: string) => invoke<Grade>("add_grade", { name, rate }),
  updateGrade: (id: string, name: string, rate: string) =>
    invoke<Grade>("update_grade", { id, name, rate }),
  deleteGrade: (id: string) => invoke<void>("delete_grade", { id }),

  startMeeting: (name: string, notes: string, headcount: { gradeId: string; count: number }[]) =>
    invoke<Meeting>("start_meeting", { name, notes, headcount }),
  adjustHeadcount: (id: string, gradeId: string, delta: number) =>
    invoke<Meeting>("adjust_headcount", { id, gradeId, delta }),
  pauseMeeting: (id: string) => invoke<Meeting>("pause_meeting", { id }),
  resumeMeeting: (id: string) => invoke<Meeting>("resume_meeting", { id }),
  finishMeeting: (id: string) => invoke<Meeting>("finish_meeting", { id }),
  setNotes: (id: string, notes: string) => invoke<void>("set_notes", { id, notes }),

  getActiveTotals: () => invoke<Totals | null>("get_active_totals"),
  getActiveMeeting: () => invoke<Meeting | null>("get_active_meeting"),
  getMeeting: (id: string) => invoke<Meeting>("get_meeting", { id }),
  getHomeSummary: () => invoke<HomeSummary>("get_home_summary"),
  getStorageError: () => invoke<string | null>("get_storage_error"),
};
