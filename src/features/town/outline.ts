// The map before anything was read: the places that such services usually have, all of them only a guess.
// What has been read stands in it as it is, so that with each key a part of the map becomes real.

import type { FlowEdge, FlowGroup, FlowNode, NodeKind, Provider } from "../../../docs/stage1/contracts/ingest.ts";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";

const USUAL: Readonly<Record<Provider, readonly NodeKind[]>> = {
  vercel: ["vercel.site", "vercel.functions"],
  supabase: ["supabase.data_api", "supabase.auth", "supabase.storage", "supabase.database"],
};
const ROADS: readonly (readonly [NodeKind, NodeKind])[] = [
  ["client", "vercel.site"], ["vercel.site", "vercel.functions"], ["vercel.functions", "supabase.data_api"],
  ["client", "supabase.data_api"], ["client", "supabase.auth"], ["client", "supabase.storage"],
  ["supabase.data_api", "supabase.database"], ["supabase.auth", "supabase.database"], ["supabase.storage", "supabase.database"],
];
const USERS: FlowNode = { id: "client", kind: "client", groupId: null, label: { key: "node.client" }, presence: "present" };

const EMPTY: HomeSnapshot = {
  schemaVersion: 1, mode: "live", asOf: "1970-01-01T00:00:00Z",
  headline: { tone: "starting", message: { key: "headline.starting" }, detail: null, link: null },
  groups: [], nodes: [USERS], edges: [], flows: [], states: [], findings: [], timeline: [],
  glance: { watched: 0, fine: [], opens: [], unread: [], hour: null, hours: [], ring: null },
  monitor: { lastCheckedAt: null, offGap: null, clockSkewSec: null, brokenChannels: [], learningDaysLeft: null, counts: { on: 0, unavailable: 0, needsSetup: 0, unsupported: 0, notApplicable: 0 }, providers: [] },
};

/** The picture for the providers that somebody wants to connect. `known` is what Rust sent so far. */
export function outlineOf(providers: readonly Provider[], known: HomeSnapshot | null): HomeSnapshot {
  const home = known ?? EMPTY;
  // A provider may be known before any of its places is. Until then its places stay a guess.
  const groupOf = (provider: Provider): FlowGroup | undefined => home.groups.find((one) => one.provider === provider);
  const missing = providers.filter((provider) => !home.nodes.some(({ groupId, presence }) => groupId !== null && groupId === groupOf(provider)?.id && presence !== "absent"));
  const groups = missing.filter((provider) => !groupOf(provider)).map((provider): FlowGroup => ({ id: provider, provider, label: { key: `node.group.${provider}` } }));
  const guessed = missing.flatMap((provider) => USUAL[provider].map((kind): FlowNode => ({ id: kind, kind, groupId: groupOf(provider)?.id ?? provider, label: { key: `node.${kind}` }, presence: "unknown" })));
  const nodes = [...home.nodes, ...guessed];
  const isGuess = new Set(guessed.map(({ id }) => id));
  const standing = (kind: NodeKind): FlowNode[] => nodes.filter((one) => one.kind === kind && one.presence !== "absent");
  const edges = ROADS.flatMap(([a, b]) => standing(a).flatMap((from) => standing(b).filter((to) => isGuess.has(from.id) || isGuess.has(to.id)).map((to): FlowEdge => ({ id: `${from.id}>${to.id}`, from: from.id, to: to.id, evidence: "assumed" }))));
  // What was read says nothing about the rest, so the ground stays white until everything is there.
  const headline = missing.length > 0 ? EMPTY.headline : home.headline;
  return { ...home, headline, groups: [...home.groups, ...groups], nodes, edges: [...home.edges, ...edges] };
}
