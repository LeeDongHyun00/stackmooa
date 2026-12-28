import { type ReactNode, useId, useState } from "react";
import type { AppError, ProjectChoice, ServiceCandidates, SuggestionWhy } from "../../../docs/stage1/contracts/ipc.ts";
import { Button } from "../../components/Button.tsx";
import { Notice } from "../../components/Notice.tsx";
import { type TextKey, useSpeech } from "../../i18n/texts.ts";
import { Page } from "./Page.tsx";
import { nameOf, named, type Provider, PROVIDERS } from "./providers.ts";

export interface Picked {
  name: string;
  vercel: string | null;
  supabase: string | null;
}

/** Rust takes no longer name for a service. */
const NAME_LENGTH = 80;

type Chosen = Record<Provider, string | null>;

const WHY: Record<SuggestionWhy, TextKey> = { only_one: "connect.pick.only_one", similar_name: "connect.pick.similar_name" };

/** What stands chosen when the page opens. Somebody always has to say yes to it. */
function firstChoice(candidates: ServiceCandidates): Chosen {
  const { suggestion, incomplete } = candidates;
  const of = (provider: Provider): string | null => {
    const [only, ...others] = candidates[provider];
    return suggestion?.[provider] ?? (only && !others.length && !incomplete.includes(provider) ? only.choiceId : null);
  };
  return { vercel: of("vercel"), supabase: of("supabase") };
}

/** Without the name of a team, only a token for one project is known to get a complete list. The app can't tell which kind it has. */
function Elsewhere() {
  const { t } = useSpeech();
  return <p className="small soft">{t("connect.pick.elsewhere", named("vercel"))}</p>;
}

function Projects({ provider, projects, chosen, onChoose }: { provider: Provider; projects: ProjectChoice[]; chosen: string | null; onChoose: (id: string) => void }) {
  const { t } = useSpeech();
  const name = useId();
  return (
    <fieldset className="connect-projects">
      <legend className="title">{nameOf(provider)}</legend>
      {projects.map((one) => (
        <label key={one.choiceId}>
          <input type="radio" name={name} checked={one.choiceId === chosen} onChange={() => onChoose(one.choiceId)} />
          <span><b>{one.name}</b>{(one.region ?? one.paused) && <span className="small soft">{[one.region, one.paused && t("connect.pick.paused")].filter(Boolean).join(" · ")}</span>}</span>
        </label>
      ))}
      {provider === "vercel" && <Elsewhere />}
    </fieldset>
  );
}

interface PickPageProps {
  candidates: ServiceCandidates;
  /** The providers with a token */
  connected: readonly Provider[];
  error: AppError | null;
  isBusy: boolean;
  tools: ReactNode;
  /** Buttons to another token for the providers whose projects are missing here */
  renew: (providers: readonly Provider[]) => ReactNode;
  onPick: (picked: Picked) => void;
  onAgain: () => void;
  onBack: () => void;
}

export function PickPage({ candidates, connected, error, isBusy, tools, renew, onPick, onAgain, onBack }: PickPageProps) {
  const { t, say } = useSpeech();
  // What is said about the choice stays as it was when the page opened, whatever is chosen later.
  const [offer] = useState(() => firstChoice(candidates));
  const [chosen, setChosen] = useState(offer);
  const [missing, setMissing] = useState<Provider | null>(null);
  const offered = PROVIDERS.filter((provider) => candidates[provider].length > 0);
  const back = <Button onPress={onBack}>{t("action.back")}</Button>;
  // As long as a list is not whole, the project that is meant may be missing from it.
  const isWhole = offered.length > 0 && !candidates.incomplete.length;
  const again = <Button look={isWhole ? "normal" : "main"} isBusy={isBusy} onPress={onAgain}>{t("action.retry")}</Button>;
  const others = renew(PROVIDERS.filter((provider) => !candidates[provider].length));
  const halves = candidates.incomplete.map((provider) => <p key={provider}>{t("connect.pick.incomplete", named(provider))}</p>);
  const isVercelEmpty = connected.includes("vercel") && !candidates.vercel.length;
  if (!offered.length) {
    // With a list that was not read to its end nobody knows whether there is a project.
    const isKnown = halves.length === 0;
    return <Page headline={t(isKnown ? "connect.pick.none" : "connect.pick.unread")} detail={t(isKnown ? "connect.pick.none_body" : "connect.home.failed_body")} tools={tools} actions={<>{again}{others}{back}</>}>{halves}{isVercelEmpty && <Elsewhere />}</Page>;
  }
  const unwatched = connected.filter((provider) => !candidates[provider].length).map((provider) => (
    <p key={provider}>{!candidates.incomplete.includes(provider) && `${t("connect.pick.empty", named(provider))} `}{t("connect.pick.unwatched", named(provider))}</p>
  ));
  const isReady = offered.every((provider) => offer[provider] !== null);
  const pick = (): void => {
    const without = offered.find((provider) => chosen[provider] === null) ?? null;
    setMissing(without);
    if (without) return;
    // The service is called like the site, and like the database where there is no site.
    const name = offered.flatMap((provider) => candidates[provider].filter((one) => one.choiceId === chosen[provider]))[0]!.name;
    onPick({ name: [...name].slice(0, NAME_LENGTH).join(""), ...chosen });
  };
  return (
    <Page
      headline={t(isReady ? "connect.pick.confirm" : "connect.pick.ask")} detail={t(isReady ? WHY[candidates.suggestion?.why ?? "only_one"] : "connect.start.reads")} tools={tools}
      aside={<div className="connect-lists">{offered.map((provider) => <Projects key={provider} provider={provider} projects={candidates[provider]} chosen={chosen[provider]} onChoose={(id) => { setChosen({ ...chosen, [provider]: id }); setMissing(null); }} />)}</div>}
      actions={<><Button look={isWhole ? "main" : "normal"} isBusy={isBusy} onPress={pick}>{t("connect.pick.go")}</Button>{halves.length > 0 && again}{others}{back}</>}
    >
      {offered.length > 1 && <p>{t("connect.pick.pair")}</p>}
      {halves}
      {unwatched}
      {isVercelEmpty && <Elsewhere />}
      <div aria-live="polite">
        {missing && <p className="connect-missing">{t("connect.pick.missing", named(missing))}</p>}
        {error && <Notice tone="warning" title={say(error.message)} />}
      </div>
    </Page>
  );
}
