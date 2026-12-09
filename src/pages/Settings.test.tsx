import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import type { Grade } from "../api";
import { appError, callsTo, mockBackend, renderApp } from "../test/backend";

/** Tiny stateful fake of the grade commands; validation is the backend's job, so tests script errors. */
function gradeBackend(initial: Grade[] = []) {
  let grades = [...initial];
  let nextId = 1;
  const calls = mockBackend({
    list_grades: () => grades,
    add_grade: ({ name, rate }) => {
      const g = { id: `new${nextId++}`, name: String(name), rateCents: Math.round(Number(rate) * 100) };
      grades = [...grades, g];
      return g;
    },
    update_grade: ({ id, name, rate }) => {
      const g = { id: String(id), name: String(name), rateCents: Math.round(Number(rate) * 100) };
      grades = grades.map((x) => (x.id === g.id ? g : x));
      return g;
    },
    delete_grade: ({ id }) => {
      grades = grades.filter((g) => g.id !== id);
    },
  });
  return calls;
}

describe("Settings page", () => {
  it("invites the user to add a grade when none exist", async () => {
    gradeBackend();
    renderApp("/settings");
    expect(await screen.findByText(/No grades yet/)).toBeInTheDocument();
  });

  it("adds a grade and shows it with its hourly rate", async () => {
    const calls = gradeBackend();
    const user = userEvent.setup();
    renderApp("/settings");
    await screen.findByText(/No grades yet/);

    await user.type(screen.getByLabelText("Grade name"), "Senior");
    await user.type(screen.getByLabelText(/Rate/), "120.00");
    await user.click(screen.getByRole("button", { name: "Add grade" }));

    expect(await screen.findByText("Senior")).toBeInTheDocument();
    expect(screen.getByText("$120.00/hour")).toBeInTheDocument();
    expect(callsTo(calls, "add_grade")[0].args).toEqual({ name: "Senior", rate: "120.00" });
    // form cleared for the next grade
    expect(screen.getByLabelText("Grade name")).toHaveValue("");
    expect(screen.queryByText(/No grades yet/)).not.toBeInTheDocument();
  });

  it("edits a rate", async () => {
    const calls = gradeBackend([{ id: "g1", name: "Senior", rateCents: 12000 }]);
    const user = userEvent.setup();
    renderApp("/settings");

    await user.click(await screen.findByRole("button", { name: "Edit Senior" }));
    const rate = screen.getAllByLabelText(/Rate/)[0];
    expect(rate).toHaveValue("120.00"); // prefilled from cents
    await user.clear(rate);
    await user.type(rate, "135.50");
    await user.click(screen.getByRole("button", { name: "Save" }));

    expect(await screen.findByText("$135.50/hour")).toBeInTheDocument();
    expect(callsTo(calls, "update_grade")[0].args).toEqual({ id: "g1", name: "Senior", rate: "135.50" });
  });

  it("deletes a grade", async () => {
    const calls = gradeBackend([{ id: "g1", name: "Senior", rateCents: 12000 }]);
    const user = userEvent.setup();
    renderApp("/settings");

    await user.click(await screen.findByRole("button", { name: "Delete Senior" }));

    await waitFor(() => expect(screen.queryByText("Senior")).not.toBeInTheDocument());
    expect(callsTo(calls, "delete_grade")[0].args).toEqual({ id: "g1" });
    expect(screen.getByText(/No grades yet/)).toBeInTheDocument();
  });

  it("shows an invalid-rate error next to the rate field and keeps what was typed", async () => {
    mockBackend({
      list_grades: () => [],
      add_grade: () => appError("invalid_rate", "amount must have at most two decimal places"),
    });
    const user = userEvent.setup();
    renderApp("/settings");

    await user.type(await screen.findByLabelText("Grade name"), "Senior");
    await user.type(screen.getByLabelText(/Rate/), "10.999");
    await user.click(screen.getByRole("button", { name: "Add grade" }));

    const rateField = screen.getByLabelText(/Rate/).closest(".field") as HTMLElement;
    expect(await within(rateField).findByText(/at most two decimal places/)).toBeInTheDocument();
    expect(screen.getByLabelText(/Rate/)).toHaveAttribute("aria-invalid", "true");
    expect(screen.getByLabelText(/Rate/)).toHaveValue("10.999");
    expect(screen.getByLabelText("Grade name")).toHaveValue("Senior");
  });

  it("shows duplicate and blank name errors next to the name field", async () => {
    let message = "a grade named \"senior\" already exists";
    let kind: "duplicate_grade_name" | "blank_grade_name" = "duplicate_grade_name";
    mockBackend({
      list_grades: () => [],
      add_grade: () => appError(kind, message),
    });
    const user = userEvent.setup();
    renderApp("/settings");

    await user.type(await screen.findByLabelText("Grade name"), "senior");
    await user.type(screen.getByLabelText(/Rate/), "1");
    await user.click(screen.getByRole("button", { name: "Add grade" }));
    const nameField = screen.getByLabelText("Grade name").closest(".field") as HTMLElement;
    expect(await within(nameField).findByText(/already exists/)).toBeInTheDocument();

    kind = "blank_grade_name";
    message = "grade name must not be blank";
    await user.clear(screen.getByLabelText("Grade name"));
    await user.click(screen.getByRole("button", { name: "Add grade" }));
    expect(await within(nameField).findByText(/must not be blank/)).toBeInTheDocument();
  });
});
