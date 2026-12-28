import type { ReactNode } from "react";
import type { Connection } from "../../../docs/stage1/contracts/ipc.ts";
import { AnswerPage } from "./AnswerPage.tsx";
import { MakePage } from "./MakePage.tsx";
import { PastePage } from "./PastePage.tsx";
import type { Provider } from "./providers.ts";
import { useKey } from "./useKey.ts";

interface KeyFlowProps {
  provider: Provider;
  /** The connection whose token is swapped, or null for a new one */
  replaces: string | null;
  tools: ReactNode;
  onSaved: (connection: Connection) => void;
  onBack: () => void;
  onSkip?: () => void;
}

/** One token: make it, paste it, read the answer. */
export function KeyFlow({ provider, replaces, tools, onSaved, onBack, onSkip }: KeyFlowProps) {
  const key = useKey(provider, replaces, onSaved);
  const { page, check, error, isBusy, go } = key;
  if (page === "make") return <MakePage key="make" provider={provider} tools={tools} onDone={() => go("paste")} onBack={onBack} onSkip={onSkip} />;
  if (page === "answer" && check) return <AnswerPage key="answer" check={check} error={error} isBusy={isBusy} tools={tools} onSave={key.save} onAgain={() => go("make")} />;
  return <PastePage key="paste" provider={provider} refused={check} error={error} isBusy={isBusy} tools={tools} onCheck={key.tryOut} onBack={() => go("make")} />;
}
