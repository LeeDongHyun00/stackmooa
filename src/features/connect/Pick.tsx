import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import type { AppError, ServiceCandidates, ServiceSummary } from "../../../docs/stage1/contracts/ipc.ts";
import { Button } from "../../components/Button.tsx";
import { useSpeech } from "../../i18n/texts.ts";
import { call, toAppError } from "../../ipc/client.ts";
import { Page } from "./Page.tsx";
import { type Picked, PickPage } from "./PickPage.tsx";
import { named, type Provider } from "./providers.ts";

interface PickProps {
  /** A service that gets the project of one more provider. Without it a new service begins. */
  addTo: { service: ServiceSummary; provider: Provider } | null;
  /** Whose projects are looked for. A token that shows none can be replaced from here, otherwise nobody would get past it. */
  providers: readonly Provider[];
  onRenew: (provider: Provider) => void;
  tools: ReactNode;
  onDone: (service: ServiceSummary) => void;
  onBack: () => void;
}

const only = (candidates: ServiceCandidates, provider: Provider): ServiceCandidates => ({
  vercel: [], supabase: [], [provider]: candidates[provider], incomplete: candidates.incomplete.filter((one) => one === provider), suggestion: null,
});

/** Looks for the projects, asks which one, and begins to watch it. */
export function Pick({ addTo, providers, onRenew, tools, onDone, onBack }: PickProps) {
  const { t, say } = useSpeech();
  const [found, setFound] = useState<{ number: number; candidates: ServiceCandidates } | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  const [isBusy, setIsBusy] = useState(true);
  const turn = useRef(0);
  // Rust finishes what it has begun. Whoever left meanwhile would not see the service that comes out of it.
  const isMaking = useRef(false);
  const leave = (then: () => void): void => { if (!isMaking.current) then(); };
  const back = (): void => leave(onBack);
  const renew = (some: readonly Provider[]): ReactNode =>
    some.filter((one) => providers.includes(one)).map((one) => <Button key={one} onPress={() => leave(() => onRenew(one))}>{t("connections.swap", named(one))}</Button>);
  const hear = useCallback(<Value,>(work: Promise<Value>, then: (value: Value) => void) => {
    turn.current += 1;
    const mine = turn.current;
    const finish = (rest: () => void): void => {
      if (mine !== turn.current) return;
      setIsBusy(false);
      isMaking.current = false;
      rest();
    };
    work.then((value) => finish(() => then(value)), (why: unknown) => finish(() => setError(toAppError(why))));
  }, []);
  const look = useCallback(() => {
    hear(call("service_candidates", {}), (candidates) => setFound({ number: turn.current, candidates }));
  }, [hear]);
  useEffect(() => {
    look();
    return () => { turn.current += 1; };
  }, [look]);

  const begin = (): void => {
    setIsBusy(true);
    setError(null);
  };
  const lookAgain = (): void => {
    begin();
    look();
  };
  if (!found) {
    const title = error ? "connect.pick.unread" : "connect.pick.looking";
    return (
      <Page key={title} headline={t(title)} detail={error ? say(error.message) : t("connect.start.reads")} tools={tools}
        actions={<>{error && <Button look="main" isBusy={isBusy} onPress={lookAgain}>{t("action.retry")}</Button>}{error && renew(providers)}<Button onPress={back}>{t("action.back")}</Button></>}
      />
    );
  }
  const pick = ({ name, vercel, supabase }: Picked): void => {
    begin();
    isMaking.current = true;
    if (!addTo) {
      hear(call("service_create", { name, vercel, supabase }), onDone);
      return;
    }
    const choiceId = vercel ?? supabase;
    // One of the two is always there: nothing can be picked from an empty list.
    if (choiceId !== null) hear(call("service_add", { serviceId: addTo.service.id, choiceId }), onDone);
  };
  return <PickPage key={found.number} candidates={addTo ? only(found.candidates, addTo.provider) : found.candidates} connected={providers} error={error} isBusy={isBusy} tools={tools} renew={renew} onPick={pick} onAgain={lookAgain} onBack={back} />;
}
