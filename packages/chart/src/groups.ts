// Linked charts (ADR 0017): charts that share an id share one x request. No DOM.
import type { Request } from "./viewport.ts";

/** What a group needs from a chart; `Chart` implements it. */
export interface GroupMember {
  isTime(): boolean;
  /** The group's request changed: redraw on the next frame. `final` is false during a gesture. */
  changed(final?: boolean): void;
}

const groups = new Map<string, { request: Request | null; members: Set<GroupMember> }>();
const ids = new WeakMap<GroupMember, string>();

export function leave(member: GroupMember): void {
  const id = ids.get(member);
  const group = id === undefined ? undefined : groups.get(id);
  ids.delete(member);
  if (!group) return;
  group.members.delete(member);
  if (!group.members.size) groups.delete(id!);
}

/** Only a time chart against a non-time group, or the reverse, is refused; a refused chart is in no group. */
export function join(id: string, member: GroupMember): "ok" | "time-mismatch" {
  leave(member);
  const group = groups.get(id) ?? { request: null, members: new Set() };
  const [first] = group.members;
  if (first && first.isTime() !== member.isTime()) return "time-mismatch";
  group.members.add(member);
  groups.set(id, group);
  ids.set(member, id);
  return "ok";
}

export const get = (id: string): Request | null => groups.get(id)?.request ?? null;

/** Stores the request and tells every member, the caller included. */
export function set(id: string, request: Request | null, final = true): void {
  const group = groups.get(id);
  if (!group) return;
  group.request = request;
  for (const member of group.members) member.changed(final);
}

/** For the debug getter. */
export const stats = (): { groups: number } => ({ groups: groups.size });
