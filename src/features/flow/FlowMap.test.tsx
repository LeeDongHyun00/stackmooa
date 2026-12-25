import { render } from "@testing-library/react";
import { expect, test } from "vitest";
import type { Presence } from "../../../docs/stage1/contracts/ingest.ts";
import { SpeechContext, speechFor, withNames } from "../../i18n/texts.ts";
import { homeOf, stepOf } from "../../test/home.ts";
import { FlowMap } from "./FlowMap.tsx";

test("a place the service does not have is not drawn, one that could not be checked is", () => {
  const home = homeOf(stepOf("normal", 0));
  const [there, gone, unsure] = home.nodes;
  if (!there || !gone || !unsure) throw new Error("three places");
  const as = (node: typeof there, presence: Presence) => ({ ...node, presence });
  const nodes = [as(there, "present"), as(gone, "absent"), as(unsure, "unknown")];
  const speech = withNames(speechFor("ko"), nodes);
  render(<SpeechContext value={speech}><FlowMap snapshot={{ ...home, nodes }} opened={null} onOpen={() => undefined} isStill room={{ width: 1280, height: 528 }} homeWidth={1280} /></SpeechContext>);
  expect([...document.querySelectorAll(".flow-place .flow-name")].map((one) => one.textContent)).toEqual([there, unsure].map(({ id }) => speech.nameOf(id)));
});
