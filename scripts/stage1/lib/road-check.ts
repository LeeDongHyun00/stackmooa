// Is the table of places and roads (registry/roads.json) complete, and does it agree with the collectors?

import { CALLERS, NODE_KINDS } from "../../../docs/stage1/contracts/ingest.ts";
import type { Design } from "./load.ts";

const repeated = (names: string[]): string[] => names.filter((name, i) => names.indexOf(name) !== i);

export function checkRoads({ roads: table, collectors }: Pick<Design, "roads" | "collectors">): string[] {
  const { places, callers, roads, notDrawn, ownChecks, callsFrom } = table;
  const at = "registry/roads.json";
  const isMapMaker = (id: string) => collectors.some((one) => one.id === id && one.outputs.topology);
  const used = [callsFrom, ...places.flatMap((one) => one.collectors)];
  const pairs = [...roads, ...notDrawn].map((one) => `${one.from}>${one.to}`);
  const log = collectors.find((one) => one.id === callsFrom);
  const sql = log?.request.kind === "logs" ? log.request.sql : "";
  const answers = [...sql.matchAll(/like '%?([^%']+)%', '([a-z_]+)'/g)].map((match) => `${match[1]} ${match[2]}`);
  const labels = callers.flatMap((one) => one.labels.map((label) => `${label} ${one.caller}`));
  return [
    ...NODE_KINDS.filter((kind) => places.filter((one) => one.kind === kind).length !== 1).map((kind) => `${at}: ${kind} must have one line`),
    ...CALLERS.filter((caller) => callers.filter((one) => one.caller === caller).length !== 1).map((caller) => `${at}: ${caller} must have one line`),
    ...repeated(pairs).map((pair) => `${at}: ${pair} is there twice`),
    ...used.filter((id) => !isMapMaker(id)).map((id) => `${at}: ${id} does not send the map`),
    ...places.filter((one) => (one.decidedBy === "list" || one.decidedBy === "request") !== one.collectors.length > 0).map((one) => `${at}: who decides about ${one.kind}?`),
    ...roads.filter((one) => one.failures === "counted" && one.source === "none").map((one) => `${at}: failures of ${one.from}>${one.to} have no source`),
    ...ownChecks.flatMap((one) => [one.by, one.countedIn]).filter((id) => !collectors.some((one) => one.id === id)).map((id) => `${at}: no collector ${id}`),
    ...labels.filter((label) => !answers.includes(label)).map((label) => `${at}: the query does not look for "${label}"`),
    ...answers.filter((label) => !labels.includes(label)).map((label) => `${at}: the query looks for "${label}", the table does not`),
  ];
}
