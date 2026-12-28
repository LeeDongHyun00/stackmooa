// Pictures that no demo has, for the tests and the preview page: server and edge functions that ask everything they can, and the first moments.

import type { EdgeFlow, HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";

type Trouble = "fine" | "failing" | "slow" | "unknown";
/** A road by the kinds of its ends, as "from>to" */
type Troubles = Readonly<Record<string, Trouble>>;

const ASKING = ["vercel.functions", "supabase.edge_functions"];
const ASKED = ["supabase.data_api", "supabase.auth", "supabase.storage"];

const valuesOf = (trouble: Trouble): Pick<EdgeFlow, "perMinute" | "errorRatio" | "latencyMs" | "failing" | "slow"> => ({
  perMinute: trouble === "unknown" ? null : 20, errorRatio: trouble === "unknown" ? null : trouble === "failing" ? 0.4 : 0,
  latencyMs: trouble === "slow" ? 2400 : 90, failing: trouble === "failing", slow: trouble === "slow",
});

/** The same service, whose functions ask all three places at Supabase. Roads that aren't named are fine. */
export function sharedRoads(home: HomeSnapshot, troubles: Troubles): HomeSnapshot {
  const idOf = (kind: string): string | undefined => home.nodes.find((one) => one.kind === kind && one.presence === "present")?.id;
  const kindOf = (id: string): string => home.nodes.find((one) => one.id === id)?.kind ?? "";
  const model = home.edges[0]!;
  const flowModel = home.flows[0]!;
  const added = ASKING.flatMap((from) => ASKED.flatMap((to) => {
    const [a, b] = [idOf(from), idOf(to)];
    return a && b && !home.edges.some((one) => one.from === a && one.to === b) ? [{ ...model, id: `${a}>${b}`, from: a, to: b, evidence: "observed" as const }] : [];
  }));
  const edges = [...home.edges, ...added];
  const flows = edges.flatMap((edge): EdgeFlow[] => {
    const before = home.flows.find((one) => one.edge === edge.id);
    const trouble = troubles[`${kindOf(edge.from)}>${kindOf(edge.to)}`];
    if (!trouble) return before ? [before] : [{ ...plain(flowModel), edge: edge.id, ...valuesOf("fine") }];
    return [{ ...plain(before ?? flowModel), edge: edge.id, ...valuesOf(trouble) }];
  });
  return { ...home, edges, flows };
}

/** Without what only the road it was copied from knows */
function plain({ edge, windowSec }: EdgeFlow): EdgeFlow {
  return { edge, windowSec, basis: "measured", ...valuesOf("fine") };
}

/** Connected a moment ago: nothing has been counted */
export function starting(home: HomeSnapshot): HomeSnapshot {
  return { ...home, headline: { ...home.headline, tone: "starting" }, flows: [], glance: { ...home.glance, hours: [], ring: null } };
}

const FUNCTIONS_AUTH = "vercel.functions>supabase.auth";
const FUNCTIONS_STORAGE = "vercel.functions>supabase.storage";
export const CASES: Readonly<Record<string, (home: HomeSnapshot) => HomeSnapshot>> = {
  shared: (home) => sharedRoads(home, {}),
  functions: (home) => sharedRoads(home, { [FUNCTIONS_AUTH]: "failing" }),
  users: (home) => sharedRoads(home, { "client>supabase.auth": "failing" }),
  both: (home) => sharedRoads(home, { [FUNCTIONS_AUTH]: "failing", "client>supabase.auth": "failing" }),
  two: (home) => sharedRoads(home, { [FUNCTIONS_AUTH]: "failing", [FUNCTIONS_STORAGE]: "slow" }),
  data: (home) => sharedRoads(home, { "vercel.functions>supabase.data_api": "failing" }),
  uncounted: (home) => sharedRoads(home, { [FUNCTIONS_AUTH]: "unknown" }),
  edge: (home) => sharedRoads(home, { "supabase.edge_functions>supabase.data_api": "failing", "supabase.edge_functions>supabase.auth": "slow", "client>supabase.edge_functions": "failing" }),
  starting,
};
