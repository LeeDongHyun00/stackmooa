// Writes docs/stage1/fixtures/map/*.json: one shape of the map in each file, in the format of a demo scenario.
// The answers (expected) come from the reference engine. The new map and the app's tests load them.
//   node make-fixtures.ts

import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { DemoScenario } from "../../docs/stage1/contracts/demo.ts";
import { quietLife } from "./lib/demo-life.ts";
import { firstCall, READ_AGO_SEC, START, stepOf, type Call, type Service } from "./lib/fixture-data.ts";
import { loadDesign, STAGE1 } from "./lib/load.ts";
import { printScenario } from "./lib/print-scenario.ts";
import { replay, type GivenStep } from "./lib/replay.ts";

const API: Call = { caller: "browser", to: "supabase.data_api", requests: 40, ms: 140 };
const LOGIN: Call = { caller: "browser", to: "supabase.auth", requests: 15, ms: 95 };
const FILES: Call = { caller: "browser", to: "supabase.storage", requests: 20, ms: 180 };
const BY_SERVER: Call = { caller: "server_page", to: "supabase.data_api", requests: 50, ms: 120 };
const BY_EDGE: Call = { caller: "edge_function", to: "supabase.data_api", requests: 10, ms: 110 };
const PHONE: Call = { caller: "phone", to: "supabase.data_api", requests: 15, ms: 160 };
const REALTIME: Call = { caller: "browser", to: "supabase.realtime", requests: 5 };
/** A program without a label, for example a script or an older kit. */
const NAMELESS: Call = { caller: "unknown", to: "supabase.data_api", requests: 30, ms: 130 };

const shop: Service = { vercel: { functions: "yes", requests: 60 }, supabase: { edgeFunctions: "no", calls: [BY_SERVER, API, LOGIN, FILES] } };
const withNameless = (functions: "yes" | "no", edgeFunctions: "yes" | "no"): Service =>
  ({ vercel: { functions, requests: 60 }, supabase: { edgeFunctions, edgeRequests: 20, calls: [API, NAMELESS] } });

/** Few come here: each minute in which somebody did something, counted back from now. */
const sparse = (call: Omit<Call, "requests">, minutesAgo: number[]): Call => ({ ...call, requests: minutesAgo.length / 24, minutesAgo });
const SIGNED_IN_AGO = [17, 88];
/** A small service that saves through functions in the database. Its page has no functions of its own, and what is usual isn't learnt yet. */
const directQuiet: Service = {
  vercel: { functions: "no" },
  supabase: {
    edgeFunctions: "yes", edgeMinutesAgo: [38, 90],
    calls: [sparse({ ...API }, [3, 4, 4, 17, 17, 18, 39, 88, 89, 91, 112]), sparse({ ...LOGIN }, SIGNED_IN_AGO), sparse({ ...BY_EDGE }, [38, 90])],
  },
  life: (now, readTo) => quietLife(now, readTo, SIGNED_IN_AGO.map((ago) => now - ago * 60)),
};

const SERVICES: Record<string, Service> = {
  "small-site": { vercel: { functions: "no" }, supabase: { edgeFunctions: "no", calls: [API, LOGIN] } },
  shop,
  "all-places": { vercel: { functions: "yes", requests: 60 }, supabase: { edgeFunctions: "yes", edgeRequests: 20, calls: [BY_SERVER, API, PHONE, BY_EDGE, LOGIN, FILES, REALTIME] } },
  "vercel-only": { vercel: { functions: "yes", requests: 60 } },
  "supabase-only": { stepSec: 300, supabase: { edgeFunctions: "no", calls: [API, PHONE, LOGIN] } },
  "places-unknown": { vercel: { functions: "unread" }, supabase: { edgeFunctions: "unread", calls: [API, LOGIN] } },
  "edge-functions-never-called": { vercel: { functions: "no" }, supabase: { edgeFunctions: "yes", edgeRequests: 0, calls: [API] } },
  "unlabelled-one-kind": withNameless("yes", "no"),
  "unlabelled-both-kinds": withNameless("yes", "yes"),
  "unlabelled-no-functions": withNameless("no", "no"),
  "direct-quiet": directQuiet,
  "logs-unread": { ...shop, supabase: { ...shop.supabase!, logs: false } },
};

const design = loadDesign();
const all: Record<string, GivenStep[]> = {
  ...Object.fromEntries(Object.entries(SERVICES).map(([id, service]) => [id, [stepOf(design.registry, service, START)]])),
  "realtime-first-seen": firstCall(design.registry, shop, START, REALTIME),
};

const folder = join(STAGE1, "fixtures/map");
mkdirSync(folder, { recursive: true });
for (const [id, steps] of Object.entries(all)) {
  const answers = replay(steps, design);
  const scenario: DemoScenario = {
    schemaVersion: 1, id, title: { key: "demo.fixture.title" }, summary: { key: "demo.fixture.summary" }, checkId: null, seed: 0, durationMs: 10000,
    startAt: steps[0]!.asOf, steps: steps.map((step, i) => ({ ...step, expected: { ...answers[i]!, life: SERVICES[id]?.life?.(START, START - READ_AGO_SEC) ?? null } })),
  };
  writeFileSync(join(folder, `${id}.json`), printScenario(scenario));
}
console.log(`fixtures/map: ${Object.keys(all).length} files`);
