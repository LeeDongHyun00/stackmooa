import { type ReactNode, useState } from "react";
import type { Connection, ServiceSummary } from "../../../docs/stage1/contracts/ipc.ts";
import { Button } from "../../components/Button.tsx";
import { Notice } from "../../components/Notice.tsx";
import { useSpeech } from "../../i18n/texts.ts";
import { BeforePage } from "./BeforePage.tsx";
import { KeyFlow } from "./KeyFlow.tsx";
import { Pick } from "./Pick.tsx";
import { isConnected, nameOf, type Provider, PROVIDERS } from "./providers.ts";
import { StartPage } from "./StartPage.tsx";
import { useConnections } from "./useConnections.ts";
import { type Part, type PartState, WayContext } from "./Way.tsx";

/** Why somebody comes here: for the first time, for the other provider, for the project of a saved token, or with a new token for the same provider */
export type Purpose = { kind: "new" } | { kind: "add" | "pick"; provider: Provider } | { kind: "swap"; connection: Connection };

interface ConnectProps {
  purpose: Purpose;
  /** The service that is watched already */
  service: ServiceSummary | null;
  tools: ReactNode;
  onDone: (service: ServiceSummary) => void;
  onLeave: () => void;
}

export function Connect({ purpose, service, ...rest }: ConnectProps) {
  if (!service || purpose.kind === "new") return <FirstTime {...rest} />;
  if (purpose.kind === "swap") return <OneProvider {...rest} service={service} provider={purpose.connection.provider} replaces={purpose.connection.id} hasProject={purpose.connection.projectCount > 0} isPicking={false} />;
  return <OneProvider {...rest} service={service} provider={purpose.provider} replaces={null} hasProject={false} isPicking={purpose.kind === "pick"} />;
}

interface OneProviderProps extends Omit<ConnectProps, "purpose" | "service"> {
  provider: Provider;
  replaces: string | null;
  /** With a new token for the same project there is nothing to choose afterwards. */
  hasProject: boolean;
  service: ServiceSummary;
  isPicking: boolean;
}

function OneProvider({ provider, replaces, hasProject, service, tools, onDone, onLeave, ...first }: OneProviderProps) {
  const { t } = useSpeech();
  const [isPicking, setIsPicking] = useState(first.isPicking);
  const [old, setOld] = useState(replaces);
  const toToken = (): void => setIsPicking(false);
  const parts: Part[] = [{ name: nameOf(provider), state: isPicking ? "done" : "now" }];
  if (isPicking || !hasProject) parts.push({ name: t("connect.way.project"), state: isPicking ? "now" : "next" });
  if (isPicking) return <WayContext value={{ parts, thirds: 0 }}><Pick addTo={{ service, provider }} providers={[provider]} onRenew={toToken} tools={tools} onDone={onDone} onBack={onLeave} /></WayContext>;
  const onSaved = ({ projectCount }: Connection): void => {
    // A project that was watched before goes on by itself.
    if (projectCount > 0) { onDone(service); return; }
    // Without a project the saved token is not in use yet, and the next one simply takes its place.
    setOld(null);
    setIsPicking(true);
  };
  return <WayContext value={{ parts, thirds: 0 }}><KeyFlow provider={provider} replaces={old} tools={tools} onSaved={onSaved} onBack={onLeave} /></WayContext>;
}

type Place = { at: "start" | "pick" } | { at: "key"; provider: Provider } | { at: "before"; service: ServiceSummary };

/** The same parts from the first page to the last, also if one of them is skipped or was done before the app was closed. */
function partsAt(place: Place, connections: readonly Connection[], skipped: readonly Provider[], project: string): Part[] {
  const stateOf = (provider: Provider): PartState => {
    if (place.at === "key" && place.provider === provider) return "now";
    if (isConnected(connections, provider)) return "done";
    // Back on the first page nothing is skipped any more.
    return place.at !== "start" && skipped.includes(provider) ? "skipped" : "next";
  };
  const last: Partial<Record<Place["at"], PartState>> = { pick: "now", before: "done" };
  return [...PROVIDERS.map((provider) => ({ name: nameOf(provider), state: stateOf(provider) })), { name: project, state: last[place.at] ?? "next" }];
}

/** Both tokens one after the other, then the project. Whoever stopped in between goes on where it ended. */
function FirstTime({ tools, onDone, onLeave }: Omit<ConnectProps, "purpose" | "service">) {
  const { t, say } = useSpeech();
  const { all, error, refresh } = useConnections();
  const [place, setPlace] = useState<Place>({ at: "start" });
  const [skipped, setSkipped] = useState<readonly Provider[]>([]);
  const [fresh, setFresh] = useState<readonly Connection[]>([]);
  const [known, setKnown] = useState<readonly Connection[]>([]);
  // A token that was saved counts, also while the list is being read again or can't be read.
  const connections = [...(all ?? known), ...fresh.filter(({ id }) => !all?.some((one) => one.id === id))];
  const goOn = (known: readonly Connection[], without: readonly Provider[]): void => {
    const provider = PROVIDERS.find((one) => !isConnected(known, one) && !without.includes(one));
    setSkipped(without);
    if (provider) setPlace({ at: "key", provider });
    else setPlace({ at: PROVIDERS.some((one) => isConnected(known, one)) ? "pick" : "start" });
  };
  const toStart = (): void => setPlace({ at: "start" });
  let page: ReactNode;
  switch (place.at) {
    case "key": {
      const { provider } = place;
      const onSaved = (saved: Connection): void => {
        setKnown(connections);
        setFresh([...fresh.filter((one) => one.provider !== provider), saved]);
        refresh();
        goOn([...connections.filter((one) => one.provider !== provider), saved], skipped);
      };
      page = <KeyFlow key={provider} provider={provider} replaces={null} tools={tools} onSaved={onSaved} onBack={toStart} onSkip={() => goOn(connections, [...skipped, provider])} />;
      break;
    }
    case "pick":
      page = <Pick addTo={null} providers={connections.map((one) => one.provider)} onRenew={(provider) => setPlace({ at: "key", provider })} tools={tools} onDone={(service) => setPlace({ at: "before", service })} onBack={toStart} />;
      break;
    case "before":
      page = <BeforePage tools={tools} onGo={() => onDone(place.service)} />;
      break;
    case "start": {
      const problem = error && <Notice tone="unknown" title={say(error.message)} actions={<Button onPress={refresh}>{t("action.retry")}</Button>} />;
      page = <StartPage connections={connections} isBusy={all === null} problem={problem} tools={tools} onGo={() => goOn(connections, [])} onLeave={onLeave} />;
    }
  }
  return <WayContext value={{ parts: partsAt(place, connections, skipped, t("connect.way.project")), thirds: 0 }}>{page}</WayContext>;
}
