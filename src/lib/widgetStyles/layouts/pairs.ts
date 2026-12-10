import type { UsageSnapshot, UsageStatus } from "../../ipc";
import { colorsFor, iconFor } from "../types";

/** One drawable unit of a placement layout: a service, or - for Antigravity - one of its two
 *  model groups (Gemini, Claude/GPT). `primary`/`secondary` are the window readouts; a service
 *  with only a weekly quota has just `primary` (the weekly window). */
export interface LayoutUnit {
  id: string;
  service: string;
  name: string;
  icon: string;
  /** RGB triplets for `rgb(...)`. */
  m1: string;
  m2: string;
  primary: { utilization: number; resetsAt: string } | null;
  secondary: { utilization: number; resetsAt: string } | null;
  loaded: boolean;
  status: UsageStatus | null;
}

const NAMES: Record<string, string> = {
  claude: "Claude",
  codex: "Codex",
  gemini: "Gemini",
  antigravity_ide: "Antigravity",
  grok: "Grok",
};

function win(w: { utilization: number; resets_at: string } | null | undefined) {
  return w ? { utilization: w.utilization, resetsAt: w.resets_at } : null;
}

function bucketWin(snap: UsageSnapshot, key: string) {
  return win(snap.buckets.find((b) => b.key === key));
}

/** Expand placement cells into layout units, in order. */
export function toUnits(cells: Array<{ service: string; snap: UsageSnapshot | null }>): LayoutUnit[] {
  const out: LayoutUnit[] = [];
  for (const { service, snap } of cells) {
    const { m1, m2 } = colorsFor(service);
    const ready = snap !== null && snap.status === "ok";
    if (service === "antigravity_ide" && ready && snap) {
      const groups = [
        { id: "gemini", name: "Gemini", icon: iconFor("gemini") },
        { id: "3p", name: "Claude·GPT", icon: iconFor("claude") },
      ];
      for (const g of groups) {
        out.push({
          id: `${service}:${g.id}`,
          service,
          name: `${NAMES[service]} · ${g.name}`,
          icon: g.icon,
          m1,
          m2,
          primary: bucketWin(snap, `${g.id}-5h`),
          secondary: bucketWin(snap, `${g.id}-weekly`),
          loaded: true,
          status: "ok",
        });
      }
      continue;
    }
    out.push({
      id: service,
      service,
      name: NAMES[service] ?? service,
      icon: iconFor(service),
      m1,
      m2,
      primary: ready && snap ? win(snap.five_hour) : null,
      secondary: ready && snap && snap.secondary_key ? win(snap.weekly_primary) : null,
      loaded: ready,
      status: snap?.status ?? null,
    });
  }
  return out;
}
