import { createContext } from "react";
import type { FindingRef } from "../../../docs/stage1/contracts/ipc.ts";

export interface Asking {
  /** ask: a text to be sent to an AI. copy: a text to be copied. */
  kind: "ask" | "copy";
  about: FindingRef;
}

/** Opens the text for an AI. It belongs to the whole screen, so that it stays with its problem when a graver one takes the first place. */
export const AskContext = createContext<(asking: Asking) => void>(() => undefined);
