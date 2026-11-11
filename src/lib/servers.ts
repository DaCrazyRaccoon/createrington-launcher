import type { ServerRow } from "./generated/ServerRow";
import type { ServerStatus } from "./generated/ServerStatus";
import type { StyledText } from "./generated/StyledText";
import { invoke } from "./invoke";

export type { ServerState } from "./generated/ServerState";
export type { ServerRow, ServerStatus, StyledText };

export type ServerFilter = "all" | "starred" | "online" | "offline";

export const SHOWN_HEADS = 5;
export const MOTD_LINES = 2;

export function listServers(): Promise<ServerRow[]> {
  return invoke<ServerRow[]>("servers_list");
}

export function checkServer(key: string): Promise<ServerStatus> {
  return invoke<ServerStatus>("server_check", { key });
}

export function starServer(key: string, on: boolean): Promise<void> {
  return invoke<void>("server_star", { key, on });
}

export function serverMatches(row: ServerRow, query: string): boolean {
  const wanted = query.trim().toLowerCase();
  if (wanted === "") return true;
  return (
    row.name.toLowerCase().includes(wanted) ||
    row.address.toLowerCase().includes(wanted)
  );
}

export function isInFilter(row: ServerRow, filter: ServerFilter): boolean {
  if (filter === "all") return true;
  if (filter === "starred") return row.starred;
  return row.status.state === filter;
}

export function starredFirst(rows: ServerRow[]): ServerRow[] {
  return [...rows].sort(
    (one, other) => Number(other.starred) - Number(one.starred),
  );
}

export function playersLine(status: ServerStatus): string {
  if (status.state !== "online") return "";
  if (status.online === 0) return "Nobody is playing";
  return `${status.online}/${status.max}`;
}

export function iconOf(row: ServerRow): string | null {
  return row.status.favicon ?? row.icon;
}

export function motdLines(status: ServerStatus): StyledText[][] {
  return status.motd.slice(0, MOTD_LINES);
}
