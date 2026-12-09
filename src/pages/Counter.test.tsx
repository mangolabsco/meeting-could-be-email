import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import type { Totals } from "../api";
import { appError, callsTo, deferred, meeting, mockBackend, renderApp, sleep } from "../test/backend";

const grades = [
  { id: "g1", name: "Junior", rateCents: 6000 },
  { id: "g2", name: "Senior", rateCents: 12000 },
];

/** A backend where a meeting "ticks": every poll advances one second at $60.00/h per call. */
function tickingBackend() {
  let polls = 0;
  const calls = mockBackend({
    list_grades: () => grades,
    get_active_meeting: () => meeting({ burnCentsPerHour: 6000 }),
    get_active_totals: (): Totals => {
      polls += 1;
      return {
        id: "m1",
        status: "running",
        elapsedMs: polls * 1000,
        costCents: polls * 2,
        burnCentsPerHour: 6000,
      };
    },
    pause_meeting: () =>
      meeting({ status: "paused", elapsedMs: 5000, costCents: 8, burnCentsPerHour: 6000 }),
    resume_meeting: () =>
      meeting({ status: "running", elapsedMs: 5000, costCents: 8, burnCentsPerHour: 6000 }),
  });
  return calls;
}

const clock = () => screen.getByLabelText("Elapsed time").textContent;
const cost = () => screen.getByLabelText("Cost so far").textContent;

describe("New counter form", () => {
  it("links to settings when there are no grades", async () => {
    mockBackend({ get_active_meeting: () => null, list_grades: () => [] });
    renderApp("/counter");
    const link = await screen.findByRole("link", { name: /Add grades in Settings/ });
    expect(link).toHaveAttribute("href", "/settings");
    expect(screen.queryByRole("button", { name: "Start meeting" })).not.toBeInTheDocument();
  });

  it("does not start without a name and shows an error on the name field", async () => {
    const calls = mockBackend({ get_active_meeting: () => null, list_grades: () => grades });
    const user = userEvent.setup();
    renderApp("/counter");

    await user.click(await screen.findByRole("button", { name: "Start meeting" }));

    expect(screen.getByText(/Give the meeting a name/)).toBeInTheDocument();
    expect(screen.getByLabelText(/Meeting name/)).toHaveAttribute("aria-invalid", "true");
    expect(callsTo(calls, "start_meeting")).toHaveLength(0);

    // whitespace-only is still blank
    await user.type(screen.getByLabelText(/Meeting name/), "   ");
    await user.click(screen.getByRole("button", { name: "Start meeting" }));
    expect(callsTo(calls, "start_meeting")).toHaveLength(0);
  });

  it("starts with the typed name, notes and per-grade headcount, then shows the live counter", async () => {
    const calls = mockBackend({
      get_active_meeting: () => null,
      list_grades: () => grades,
      start_meeting: () =>
        meeting({
          name: "Weekly sync",
          notes: "agenda",
          burnCentsPerHour: 30000,
          grades: [
            { gradeId: "g1", name: "Junior", centsPerHour: 6000, headcount: 3 },
            { gradeId: "g2", name: "Senior", centsPerHour: 12000, headcount: 1 },
          ],
        }),
      get_active_totals: () => ({
        id: "m1",
        status: "running",
        elapsedMs: 0,
        costCents: 0,
        burnCentsPerHour: 30000,
      }),
    });
    const user = userEvent.setup();
    renderApp("/counter");

    await user.type(await screen.findByLabelText(/Meeting name/), "Weekly sync");
    await user.type(screen.getByLabelText(/Meeting notes/), "agenda");
    for (let i = 0; i < 3; i++) await user.click(screen.getByRole("button", { name: "Add one Junior" }));
    await user.click(screen.getByRole("button", { name: "Add one Senior" }));
    expect(screen.getByText(/Starting burn rate: \$300.00\/hour/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Start meeting" }));

    expect(await screen.findByRole("heading", { name: "Weekly sync" })).toBeInTheDocument();
    expect(callsTo(calls, "start_meeting")[0].args).toEqual({
      name: "Weekly sync",
      notes: "agenda",
      headcount: [
        { gradeId: "g1", count: 3 },
        { gradeId: "g2", count: 1 },
      ],
    });
    expect(screen.getByLabelText("Burn rate")).toHaveTextContent("$300.00/hour");
  });

  it("cannot take the starting headcount below zero", async () => {
    mockBackend({ get_active_meeting: () => null, list_grades: () => grades });
    const user = userEvent.setup();
    renderApp("/counter");
    await screen.findByRole("button", { name: "Start meeting" });
    expect(screen.getByRole("button", { name: "Remove one Junior" })).toBeDisabled();
    await user.click(screen.getByRole("button", { name: "Add one Junior" }));
    expect(screen.getByRole("button", { name: "Remove one Junior" })).toBeEnabled();
  });

  it("surfaces a backend refusal to start (another meeting is active)", async () => {
    mockBackend({
      get_active_meeting: () => null,
      list_grades: () => grades,
      start_meeting: () => appError("active_meeting_exists", "a meeting is already in progress"),
    });
    const user = userEvent.setup();
    renderApp("/counter");
    await user.type(await screen.findByLabelText(/Meeting name/), "x");
    await user.click(screen.getByRole("button", { name: "Start meeting" }));
    expect(await screen.findByText("a meeting is already in progress")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Start meeting" })).toBeEnabled();
  });
});

describe("Live counter", () => {
  it("ticks: clock and dollars keep advancing without interaction", async () => {
    tickingBackend();
    renderApp("/counter");

    await screen.findByRole("heading", { name: "Weekly sync" });
    await waitFor(() => expect(clock()).toBe("00:00:01"));
    const first = cost();
    await waitFor(() => expect(clock()).toBe("00:00:03"), { timeout: 2000 });
    expect(cost()).not.toBe(first);
    expect(cost()).toBe("$0.06");
    expect(screen.getByLabelText("Burn rate")).toHaveTextContent("$60.00/hour");
  });

  it("pause freezes the display and stops polling; resume continues from the same totals", async () => {
    const calls = tickingBackend();
    const user = userEvent.setup();
    renderApp("/counter");
    await waitFor(() => expect(clock()).toBe("00:00:01"));

    await user.click(screen.getByRole("button", { name: "Pause" }));
    await waitFor(() => expect(clock()).toBe("00:00:05"));
    expect(cost()).toBe("$0.08");
    expect(screen.getByText("Paused", { selector: ".status" })).toBeInTheDocument();

    await sleep(50);
    const pollsAfterPause = callsTo(calls, "get_active_totals").length;
    await sleep(700);
    expect(clock()).toBe("00:00:05");
    expect(callsTo(calls, "get_active_totals")).toHaveLength(pollsAfterPause);

    await user.click(screen.getByRole("button", { name: "Resume" }));
    expect(await screen.findByRole("button", { name: "Pause" })).toBeInTheDocument();
    expect(screen.getByText("Running", { selector: ".status" })).toBeInTheDocument();
    // polling resumes and the clock moves on from the backend's numbers
    await waitFor(() => expect(callsTo(calls, "get_active_totals").length).toBeGreaterThan(pollsAfterPause));
  });

  it("a headcount change is not overwritten by a poll response that was already in flight", async () => {
    // The first poll is held in flight with pre-change numbers. The user then adds a Senior;
    // when the stale response finally arrives it must not roll the display back.
    const stale = deferred<Totals>();
    let first = true;
    let adjusted = false;
    mockBackend({
      list_grades: () => grades,
      get_active_meeting: () => meeting(),
      get_active_totals: () => {
        if (first) {
          first = false;
          return stale.promise;
        }
        return adjusted
          ? { id: "m1", status: "running", elapsedMs: 5000, costCents: 8, burnCentsPerHour: 12000 }
          : { id: "m1", status: "running", elapsedMs: 1000, costCents: 2, burnCentsPerHour: 0 };
      },
      adjust_headcount: () => {
        adjusted = true;
        return meeting({
          elapsedMs: 5000,
          costCents: 8,
          burnCentsPerHour: 12000,
          grades: [
            { gradeId: "g1", name: "Junior", centsPerHour: 6000, headcount: 0 },
            { gradeId: "g2", name: "Senior", centsPerHour: 12000, headcount: 1 },
          ],
        });
      },
    });
    const user = userEvent.setup();
    renderApp("/counter");
    await screen.findByRole("button", { name: "Add one Senior" });

    await user.click(screen.getByRole("button", { name: "Add one Senior" }));
    await waitFor(() => expect(clock()).toBe("00:00:05"));
    expect(screen.getByLabelText("Burn rate")).toHaveTextContent("$120.00/hour");

    // now the stale pre-change response lands (still within the first 250 ms tick)
    stale.resolve({ id: "m1", status: "running", elapsedMs: 1000, costCents: 2, burnCentsPerHour: 0 });
    await sleep(100);
    expect(clock()).toBe("00:00:05");
    expect(cost()).toBe("$0.08");
    expect(screen.getByLabelText("Burn rate")).toHaveTextContent("$120.00/hour");
  });

  it("changing headcount updates the burn rate from that moment; minus is disabled at zero", async () => {
    let senior = 0;
    const calls = mockBackend({
      list_grades: () => grades,
      get_active_meeting: () => meeting(),
      get_active_totals: () => ({
        id: "m1",
        status: "running",
        elapsedMs: 1000,
        costCents: 3,
        burnCentsPerHour: senior * 12000,
      }),
      adjust_headcount: ({ gradeId, delta }) => {
        if (gradeId === "g2") senior += Number(delta);
        return meeting({
          burnCentsPerHour: senior * 12000,
          grades: [
            { gradeId: "g1", name: "Junior", centsPerHour: 6000, headcount: 0 },
            { gradeId: "g2", name: "Senior", centsPerHour: 12000, headcount: senior },
          ],
        });
      },
    });
    const user = userEvent.setup();
    renderApp("/counter");
    await screen.findByRole("heading", { name: "Weekly sync" });

    expect(screen.getByRole("button", { name: "Remove one Senior" })).toBeDisabled();
    expect(screen.getByLabelText("Burn rate")).toHaveTextContent("$0.00/hour");

    await user.click(screen.getByRole("button", { name: "Add one Senior" }));
    await waitFor(() => expect(screen.getByLabelText("Senior headcount")).toHaveTextContent("1"));
    expect(callsTo(calls, "adjust_headcount")[0].args).toEqual({ id: "m1", gradeId: "g2", delta: 1 });
    expect(screen.getByLabelText("Burn rate")).toHaveTextContent("$120.00/hour");
    expect(screen.getByRole("button", { name: "Remove one Senior" })).toBeEnabled();

    await user.click(screen.getByRole("button", { name: "Remove one Senior" }));
    await waitFor(() => expect(screen.getByLabelText("Senior headcount")).toHaveTextContent("0"));
    expect(screen.getByLabelText("Burn rate")).toHaveTextContent("$0.00/hour");
    expect(screen.getByRole("button", { name: "Remove one Senior" })).toBeDisabled();
  });

  it("notes auto-save without pausing the timer", async () => {
    mockBackend({
      list_grades: () => grades,
      get_active_meeting: () => meeting(),
      get_active_totals: () => ({ id: "m1", status: "running", elapsedMs: 1000, costCents: 2, burnCentsPerHour: 6000 }),
      set_notes: () => undefined,
    });
    const user = userEvent.setup();
    renderApp("/counter");
    await screen.findByRole("heading", { name: "Weekly sync" });

    await user.type(screen.getByLabelText("Meeting notes"), "decided to cancel");
    await user.tab(); // blur saves immediately

    expect(await screen.findByText("Saved")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Pause" })).toBeInTheDocument();
  });

  it("finishing goes to the finished meeting's page", async () => {
    mockBackend({
      list_grades: () => grades,
      get_active_meeting: () => meeting(),
      get_active_totals: () => ({ id: "m1", status: "running", elapsedMs: 1000, costCents: 2, burnCentsPerHour: 6000 }),
      finish_meeting: () =>
        meeting({ status: "finished", endedAtMs: 45 * 60_000, elapsedMs: 45 * 60_000, costCents: 40500 }),
      get_meeting: () =>
        meeting({ status: "finished", endedAtMs: 45 * 60_000, elapsedMs: 45 * 60_000, costCents: 40500 }),
    });
    const user = userEvent.setup();
    renderApp("/counter");

    await user.click(await screen.findByRole("button", { name: "Finish meeting" }));

    expect(await screen.findByLabelText("Total cost")).toHaveTextContent("$405.00");
    expect(screen.getByLabelText("Elapsed time")).toHaveTextContent("00:45:00");
    expect(screen.queryByRole("button", { name: "Pause" })).not.toBeInTheDocument();
  });
});
