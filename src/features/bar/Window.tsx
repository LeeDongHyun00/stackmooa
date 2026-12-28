import "./look.css";
import "./window.css";
import { type FocusEvent, type KeyboardEvent, type ReactNode, type RefObject, useEffect, useMemo, useRef, useState } from "react";
import type { SignsOfLife } from "../../../docs/stage1/contracts/life.ts";
import type { Finding, HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { DemoBadge } from "../../components/DemoBadge.tsx";
import { Symbol } from "../../design/Logo.tsx";
import { Announcer } from "../../screens/Announcer.tsx";
import { SpeechContext, useSpeech, withNames } from "../../i18n/texts.ts";
import { Refused } from "../lead/Refused.tsx";
import { AiPage } from "../pages/AiPage.tsx";
import { GuidePage } from "../pages/GuidePage.tsx";
import { TablePage } from "../pages/TablePage.tsx";
import { TodayPage } from "../pages/TodayPage.tsx";
import { useAiText } from "../pages/useAiText.ts";
import { WatchingPage } from "../pages/WatchingPage.tsx";
import { monitorContent } from "../today/monitorContent.ts";
import { HomeWords } from "../words/HomeWords.tsx";
import { QuestionWords } from "../words/QuestionWords.tsx";
import { Bar } from "./Bar.tsx";
import { deckOf, type Deed } from "./deck.ts";
import { useDeeds } from "./useDeeds.ts";
import { askAbout, back, look, MAP, questionOn, settled, standingOf, type Where } from "./where.ts";

interface WindowProps {
  serviceId: string;
  snapshot: HomeSnapshot;
  name: string;
  /** What people did today. Null where nobody can say. */
  life: SignsOfLife | null;
  onConnect: () => void;
  onSettings: () => void;
  /** Opens a place on the map */
  onPlace?: (id: string) => void;
}

/** What the ground says about how serious it is */
const TONES = { calm: "calm", change: "calm", unknown: "unread", starting: "unread", warning: "warn", critical: "bad" } as const;

interface FocusKept { root: RefObject<HTMLDivElement | null>; onFocus: (event: FocusEvent) => void }

/** What had the focus may be gone with the next page or the next picture. Then the title is the place to go on. */
function useFocusKept(view: string): FocusKept {
  const root = useRef<HTMLDivElement>(null);
  const last = useRef<Element | null>(null);
  useEffect(() => { root.current?.querySelector("main")?.scrollTo(0, 0); }, [view]);
  useEffect(() => {
    if (document.activeElement === document.body && last.current?.isConnected === false) root.current?.querySelector("h1")?.focus();
  });
  return { root, onFocus: ({ target }) => { last.current = target; } };
}

function Page({ where, asked, ai, ...shared }: Omit<WindowProps, "name" | "onConnect" | "onSettings"> & { where: Where; asked: Finding | null; ai: ReturnType<typeof useAiText> }): ReactNode {
  const { serviceId, snapshot, life, onPlace } = shared;
  if (asked) return <QuestionWords snapshot={snapshot} finding={asked} />;
  switch (where.view) {
    case "today": return <TodayPage snapshot={snapshot} life={life} />;
    case "table": return <TablePage snapshot={snapshot} onPlace={onPlace} />;
    case "guide": return <GuidePage snapshot={snapshot} />;
    case "watching": return <WatchingPage serviceId={serviceId} snapshot={snapshot} />;
    case "ai": return <AiPage ai={ai} />;
    case "question": case "map": return <HomeWords snapshot={snapshot} life={life} />;
  }
}

/** The words, the pages and the bar of the new window. The map comes with `new-home`. */
export function Window({ serviceId, snapshot, name, life, onConnect, onSettings, onPlace }: WindowProps) {
  const speech = useSpeech();
  const { groups, nodes, mode } = snapshot;
  const named = useMemo(() => withNames(speech, [...groups, ...nodes]), [speech, groups, nodes]);
  const [held, setWhere] = useState<Where>(MAP);
  const where = settled(snapshot, held);
  const { root, onFocus } = useFocusKept(where.view);
  const [ranOn, setRanOn] = useState<string | null>(null);
  const { command, onAnswer, onDocs } = useDeeds(serviceId, named);
  const monitor = monitorContent(snapshot, named);
  const standing = standingOf(snapshot, monitor.isBlind);
  const asked = questionOn(snapshot, standing, where);
  const subject = asked ?? standing.lead;
  // The text stays while one reads it, also when its problem has just ended.
  const about = where.view === "ai" ? where.about : null;
  const ai = useAiText(about && { serviceId, findingId: about.id, openedAt: about.startedAt }, named.t("preview.ask"));
  const answered = asked?.question?.subjects.filter((one) => one.answer !== null).length ?? 0;
  const deck = deckOf({
    where, state: standing.state, isDemo: mode === "demo", hasDocs: subject !== null && subject.docs.length > 0 && (asked !== null || where.view === "map"),
    question: asked?.question ? { left: asked.question.subjects.length - answered, answered } : null,
    asking: standing.asking?.is ?? null,
  });
  // Why something was refused is only said where it was pressed.
  const here = asked ? `${asked.id} ${answered}` : where.view;
  const deeds: Record<Deed, () => void> = {
    today: () => setWhere(look(where, "today")), table: () => setWhere(look(where, "table")), guide: () => setWhere(look(where, "guide")), watching: () => setWhere(look(where, "watching")),
    ai: () => { if (subject) setWhere(look(where, "ai", { id: subject.id, startedAt: subject.startedAt })); },
    copy: ai.copy, back: () => setWhere(back(where)),
    docs: () => { setRanOn(here); if (subject) onDocs(subject); },
    question: () => { if (standing.asking) setWhere(askAbout(standing.asking.finding)); },
    undo: () => { setRanOn(here); if (asked) onAnswer(asked, null); },
    connect: onConnect, settings: onSettings,
  };
  const onKey = (event: KeyboardEvent): void => {
    if (event.key !== "Escape" || event.defaultPrevented) return;
    const more = root.current?.querySelector<HTMLDetailsElement>("details[open]");
    if (more) {
      more.open = false;
      more.querySelector("summary")?.focus();
    } else setWhere(back(where));
  };
  return (
    <SpeechContext value={named}>
      {/* The key goes back one step. Nothing here is pressed. */}
      {/* oxlint-disable-next-line jsx-a11y/no-static-element-interactions */}
      <div className="nw" ref={root} data-tone={TONES[snapshot.headline.tone]} onKeyDown={onKey} onFocus={onFocus}>
        <Announcer snapshot={snapshot} />
        <header className="nw-top">
          <Symbol /><b>{name}</b>{mode === "demo" && <DemoBadge />}
          <button type="button" className="nw-seen" aria-pressed={where.view === "watching"} onClick={deeds.watching}>{[monitor.when, monitor.blind ?? monitor.off].filter(Boolean).join(" · ")}</button>
        </header>
        <main><Page where={where} asked={asked} ai={ai} serviceId={serviceId} snapshot={snapshot} life={life} {...(onPlace && { onPlace })} /></main>
        <Bar deck={deck} view={where.view} asked={asked} isBusy={command.isBusy} isWriting={ai.preview === null} onDo={(deed) => deeds[deed]()} onAnswer={(answer) => {
          if (!asked) return;
          // The question stays until one goes back, so that the answer can be taken back.
          if (where.view === "map") setWhere(askAbout(asked));
          setRanOn(here);
          onAnswer(asked, answer);
        }}>
          {ai.told && where.view === "ai" && <p>{named.t(ai.told)}</p>}
          <Refused error={ranOn === here ? command.error : null} />
        </Bar>
      </div>
    </SpeechContext>
  );
}
