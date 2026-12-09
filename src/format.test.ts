import { describe, expect, it } from "vitest";
import {
  centsToInput,
  formatCents,
  formatDuration,
  formatHoursDecimal,
  formatHoursMinutes,
  formatOffset,
} from "./format";

describe("formatCents", () => {
  it("formats whole and fractional dollars", () => {
    expect(formatCents(54000)).toBe("$540.00");
    expect(formatCents(13550)).toBe("$135.50");
    expect(formatCents(5)).toBe("$0.05");
    expect(formatCents(0)).toBe("$0.00");
  });

  it("groups thousands without float rounding errors", () => {
    expect(formatCents(123456789)).toBe("$1,234,567.89");
    expect(formatCents(99_999_999_999_99)).toBe("$99,999,999,999.99");
  });
});

describe("centsToInput", () => {
  it("round-trips the form the settings input accepts", () => {
    expect(centsToInput(13550)).toBe("135.50");
    expect(centsToInput(6000)).toBe("60.00");
    expect(centsToInput(7)).toBe("0.07");
  });
});

describe("formatDuration", () => {
  it("formats as HH:MM:SS", () => {
    expect(formatDuration(3_725_000)).toBe("01:02:05");
    expect(formatDuration(0)).toBe("00:00:00");
    expect(formatDuration(999)).toBe("00:00:00");
    expect(formatDuration(59_999)).toBe("00:00:59");
  });

  it("does not cap hours and never goes negative", () => {
    expect(formatDuration(100 * 3_600_000)).toBe("100:00:00");
    expect(formatDuration(-5000)).toBe("00:00:00");
  });
});

describe("home totals", () => {
  it("shows 1.5 hours as 1.5 and 1h 30m", () => {
    expect(formatHoursDecimal(5_400_000)).toBe("1.5");
    expect(formatHoursMinutes(5_400_000)).toBe("1h 30m");
  });

  it("handles zero and rounds to two decimals", () => {
    expect(formatHoursDecimal(0)).toBe("0");
    expect(formatHoursDecimal(1_234_567)).toBe("0.34");
    expect(formatHoursMinutes(0)).toBe("0h 0m");
  });
});

describe("formatOffset", () => {
  it("prefixes a plus sign", () => {
    expect(formatOffset(1_241_000)).toBe("+00:20:41");
  });
});
