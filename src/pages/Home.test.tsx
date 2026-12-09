import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import type { HomeSummary, MeetingSummary } from "../api";
import { meeting, mockBackend, renderApp } from "../test/backend";

const MIN = 60_000;

function summary(over: Partial<MeetingSummary>): MeetingSummary {
  return {
    id: "m",
    name: "Meeting",
    status: "finished",
    startedAtMs: 0,
    endedAtMs: 0,
    elapsedMs: 0,
    costCents: 0,
    ...over,
  };
}

function home(over: Partial<HomeSummary> = {}): HomeSummary {
  return { totalElapsedMs: 0, totalCostCents: 0, finished: [], active: null, ...over };
}

describe("Home page", () => {
  it("shows total hours and dollars and the past meetings newest first", async () => {
    mockBackend({
      get_home_summary: () =>
        home({
          totalElapsedMs: 90 * MIN,
          totalCostCents: 75000,
          finished: [
            summary({ id: "b", name: "Tuesday retro", elapsedMs: 30 * MIN, costCents: 21000 }),
            summary({ id: "a", name: "Monday sync", elapsedMs: 60 * MIN, costCents: 54000 }),
          ],
        }),
    });
    renderApp("/");

    expect(await screen.findByLabelText("Total hours")).toHaveTextContent("1.5 h");
    expect(screen.getByText("1h 30m")).toBeInTheDocument();
    expect(screen.getByLabelText("Total dollars")).toHaveTextContent("$750.00");

    const rows = screen.getAllByRole("link", { name: /Monday sync|Tuesday retro/ });
    expect(rows.map((r) => r.textContent)).toEqual([
      expect.stringContaining("Tuesday retro"),
      expect.stringContaining("Monday sync"),
    ]);
    expect(within(rows[1]).getByText("01:00:00")).toBeInTheDocument();
    expect(within(rows[1]).getByText("$540.00")).toBeInTheDocument();
    expect(rows[0]).toHaveAttribute("href", "/meeting/b");
  });

  it("shows zeros and an empty state when there are no meetings, with a New counter action", async () => {
    mockBackend({ get_home_summary: () => home() });
    renderApp("/");

    expect(await screen.findByLabelText("Total hours")).toHaveTextContent("0 h");
    expect(screen.getByLabelText("Total dollars")).toHaveTextContent("$0.00");
    expect(screen.getByText(/No finished meetings yet/)).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "New counter" })).toHaveAttribute("href", "/counter");
  });

  it("replaces New counter with the live active meeting, which is not part of the totals", async () => {
    let polls = 0;
    mockBackend({
      get_home_summary: () =>
        home({
          totalElapsedMs: 0,
          totalCostCents: 0,
          active: summary({ id: "m1", name: "Planning", status: "running", elapsedMs: 1000, costCents: 2 }),
        }),
      get_active_totals: () => {
        polls += 1;
        return { id: "m1", status: "running", elapsedMs: (polls + 1) * 1000, costCents: 2 + polls, burnCentsPerHour: 6000 };
      },
    });
    renderApp("/");

    expect(await screen.findByRole("heading", { name: "Planning" })).toBeInTheDocument();
    expect(screen.queryByRole("link", { name: "New counter" })).not.toBeInTheDocument();
    expect(screen.getByLabelText("Total dollars")).toHaveTextContent("$0.00");
    expect(screen.getByRole("link", { name: "Open counter" })).toHaveAttribute("href", "/counter");

    // it ticks on the home page too
    await waitFor(() => expect(screen.getByLabelText("Active meeting elapsed time")).toHaveTextContent("00:00:03"), {
      timeout: 2000,
    });
  });

  it("does not tick a paused active meeting", async () => {
    const calls: string[] = [];
    mockBackend({
      get_home_summary: () =>
        home({
          active: summary({ id: "m1", name: "Planning", status: "paused", elapsedMs: 5000, costCents: 8 }),
        }),
      get_active_totals: () => {
        calls.push("poll");
        return null;
      },
    });
    renderApp("/");
    expect(await screen.findByText("Paused")).toBeInTheDocument();
    expect(screen.getByLabelText("Active meeting elapsed time")).toHaveTextContent("00:00:05");
    expect(calls).toHaveLength(0);
  });

  it("navigates from a past meeting to its details", async () => {
    const finished = meeting({
      status: "finished",
      name: "Monday sync",
      startedAtMs: 0,
      endedAtMs: 50 * MIN,
      elapsedMs: 50 * MIN,
      costCents: 60000,
      notes: "cancel it",
      grades: [
        { gradeId: "g1", name: "Junior", centsPerHour: 6000, headcount: 5 },
        { gradeId: "g3", name: "Exec", centsPerHour: 30000, headcount: 0 },
      ],
      timeline: [
        { atMs: 0, kind: "started" },
        { atMs: 0, kind: "headcount", gradeId: "g1", gradeName: "Junior", delta: 5 },
        { atMs: 20 * MIN + 41_000, kind: "headcount", gradeId: "g3", gradeName: "Exec", delta: 1 },
        { atMs: 35 * MIN, kind: "headcount", gradeId: "g3", gradeName: "Exec", delta: -1 },
        { atMs: 50 * MIN, kind: "finished" },
      ],
    });
    mockBackend({
      get_home_summary: () =>
        home({ finished: [summary({ id: "m1", name: "Monday sync", elapsedMs: 50 * MIN, costCents: 60000 })] }),
      get_meeting: () => finished,
    });
    const user = userEvent.setup();
    renderApp("/");

    await user.click(await screen.findByRole("link", { name: /Monday sync/ }));

    expect(await screen.findByRole("heading", { name: "Monday sync" })).toBeInTheDocument();
    expect(screen.getByLabelText("Total cost")).toHaveTextContent("$600.00");
    // timeline shows both Exec changes at their times, and the frozen Exec rate is listed
    expect(screen.getByText("1 Exec joined")).toBeInTheDocument();
    expect(screen.getByText("+00:20:41")).toBeInTheDocument();
    expect(screen.getByText("1 Exec left")).toBeInTheDocument();
    expect(screen.getByText("+00:35:00")).toBeInTheDocument();
    expect(screen.getByText("5 Junior joined")).toBeInTheDocument();
    expect(screen.getByText("$300.00/hour")).toBeInTheDocument();
    expect(screen.getByLabelText("Meeting notes")).toHaveValue("cancel it");
  });
});

describe("Storage error banner", () => {
  it("shows an alert with the reason when stored data could not be loaded", async () => {
    mockBackend({
      get_storage_error: () => "stored data at /data/data.json could not be loaded: expected value",
      get_home_summary: () => home(),
    });
    renderApp("/");
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("Your saved data could not be loaded");
    expect(alert).toHaveTextContent("/data/data.json");
  });

  it("shows nothing when storage is healthy", async () => {
    mockBackend({ get_home_summary: () => home() });
    renderApp("/");
    await screen.findByLabelText("Total hours");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });
});
