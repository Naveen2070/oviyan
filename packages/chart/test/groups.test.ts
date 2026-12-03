import { expect, it } from "vitest";
import { get, join, leave, set, stats, type GroupMember } from "../src/groups.ts";

/** A member that counts how often it was told the group changed. */
const member = (time = true) => {
  const m = { time, calls: 0, isTime: () => m.time, changed: () => void m.calls++ };
  return m satisfies GroupMember & { calls: number };
};

it("joins members under one id, and `set` tells every member", () => {
  const [a, b] = [member(), member()];
  expect([join("one", a), join("one", b)]).toEqual(["ok", "ok"]);
  set("one", { min: 1, max: 2 });
  expect(get("one")).toEqual({ min: 1, max: 2 });
  expect([a.calls, b.calls]).toEqual([1, 1]);
  leave(a);
  leave(b);
});

it("deletes the group when its last member leaves", () => {
  const a = member();
  join("two", a);
  set("two", { min: 1, max: 2 });
  expect(stats().groups).toBe(1);
  leave(a);
  expect(stats().groups).toBe(0);
  expect(get("two")).toBeNull();
});

it("knows no request for an unknown id, and `set` null clears one", () => {
  expect(get("nobody")).toBeNull();
  const a = member();
  join("three", a);
  set("three", { min: 1, max: 2 });
  set("three", null);
  expect(get("three")).toBeNull();
  leave(a);
});

it("rejects a time chart in a non-time group and the reverse, leaving the group alone", () => {
  const [value, time, other] = [member(false), member(true), member(false)];
  join("four", value);
  set("four", { min: 1, max: 2 });
  expect(join("four", time)).toBe("time-mismatch");
  expect(join("four", other)).toBe("ok"); // units are the host's business
  expect(get("four")).toEqual({ min: 1, max: 2 });
  set("four", null);
  expect(time.calls).toBe(0); // never a member
  leave(value);
  leave(other);
  const t = member(true);
  join("five", t);
  expect(join("five", member(false))).toBe("time-mismatch");
  leave(t);
});

it("moves a member that joins a second id out of the first", () => {
  const a = member();
  join("six", a);
  join("seven", a);
  expect(stats().groups).toBe(1); // "six" had only this member, so it is gone
  leave(a);
  expect(stats().groups).toBe(0);
});

it("leave of a member that never joined does nothing", () => {
  leave(member());
  expect(stats().groups).toBe(0);
});
