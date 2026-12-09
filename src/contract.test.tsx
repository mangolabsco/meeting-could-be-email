// Renders the real pages from the exact JSON the Rust service produces for a seeded data
// set (src/test/fixtures/contract.json, pinned by crates/meeting-core/tests/ui_contract.rs).
// If a DTO field is renamed or reshaped on either side, one of the two sides fails.

import { screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import contract from "./test/fixtures/contract.json";
import type { HomeSummary, Meeting, Totals } from "./api";
import { mockBackend, renderApp } from "./test/backend";

const home = contract.homeSummary as HomeSummary;
const finished = contract.finishedMeeting as Meeting;
const active = contract.activeMeeting as Meeting;
const totals = contract.activeTotals as Totals;

describe("pages rendered from Rust-produced payloads", () => {
  it("Home: totals, newest-first list and the restored-as-paused active meeting", async () => {
    mockBackend({ get_home_summary: () => home });
    renderApp("/");

    expect(await screen.findByLabelText("Total dollars")).toHaveTextContent("$671.58");
    expect(screen.getByLabelText("Total hours")).toHaveTextContent("1.33 h");
    expect(screen.getByText("1h 20m")).toBeInTheDocument();

    const rows = screen.getAllByRole("link", { name: /Roadmap review|Weekly status sync/ });
    expect(rows[0]).toHaveTextContent("Roadmap review");
    expect(within(rows[0]).getByText("$150.00")).toBeInTheDocument();
    expect(within(rows[1]).getByText("$521.58")).toBeInTheDocument();
    expect(within(rows[1]).getByText("00:50:00")).toBeInTheDocument();

    expect(screen.getByRole("heading", { name: "Planning (left running)" })).toBeInTheDocument();
    expect(screen.getByText("Paused")).toBeInTheDocument();
    expect(screen.getByLabelText("Active meeting cost")).toHaveTextContent("$28.00");
    expect(screen.getByLabelText("Active meeting elapsed time")).toHaveTextContent("00:07:00");
    expect(screen.queryByRole("link", { name: "New counter" })).not.toBeInTheDocument();
  });

  it("Details: cost, frozen rates and the headcount timeline of a finished meeting", async () => {
    mockBackend({ get_meeting: () => finished });
    renderApp(`/meeting/${finished.id}`);

    expect(await screen.findByLabelText("Total cost")).toHaveTextContent("$521.58");
    expect(screen.getByLabelText("Elapsed time")).toHaveTextContent("00:50:00");
    expect(screen.getByText("$300.00/hour")).toBeInTheDocument(); // Exec, frozen
    expect(screen.getByText("5 Junior joined")).toBeInTheDocument();
    expect(screen.getByText("1 Exec joined")).toBeInTheDocument();
    expect(screen.getByText("+00:20:41")).toBeInTheDocument();
    expect(screen.getByText("1 Exec left")).toBeInTheDocument();
    expect(screen.getByText("+00:35:00")).toBeInTheDocument();
    expect(screen.getByText("Meeting finished")).toBeInTheDocument();
    expect(screen.getByLabelText("Meeting notes")).toHaveValue(
      "Nothing decided. Should have been an email.",
    );
  });

  it("Counter: the restored paused meeting with its headcount and burn rate", async () => {
    mockBackend({
      get_active_meeting: () => active,
      list_grades: () => contract.grades,
      get_active_totals: () => totals,
    });
    renderApp("/counter");

    expect(await screen.findByRole("heading", { name: "Planning (left running)" })).toBeInTheDocument();
    expect(screen.getByLabelText("Elapsed time")).toHaveTextContent("00:07:00");
    expect(screen.getByLabelText("Cost so far")).toHaveTextContent("$28.00");
    expect(screen.getByLabelText("Burn rate")).toHaveTextContent("$360.00/hour");
    expect(screen.getByLabelText("Junior headcount")).toHaveTextContent("4");
    expect(screen.getByLabelText("Senior headcount")).toHaveTextContent("1");
    expect(screen.getByLabelText("Exec headcount")).toHaveTextContent("0");
    expect(screen.getByRole("button", { name: "Resume" })).toBeInTheDocument();
  });
});
