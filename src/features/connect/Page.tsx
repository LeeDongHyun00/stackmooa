import "./connect.css";
import { type ReactNode, type RefObject, useEffect, useRef } from "react";
import { Frame } from "../../screens/Frame.tsx";
import { Way } from "./Way.tsx";

export interface PageProps {
  headline: string;
  detail: string;
  children?: ReactNode;
  /** The answers to the question of this page. The main one comes first. */
  actions: ReactNode;
  aside?: ReactNode;
  tools: ReactNode;
  headlineId?: string;
  /** The field that is the answer to the question. The cursor stands in it when the page opens. Its name has to begin with the headline. */
  field?: RefObject<HTMLInputElement | null>;
}

/** One question. Whoever comes from the page before starts at the top of this one, also with a screen reader. */
export function Page({ headline, detail, children, actions, aside, tools, headlineId, field }: PageProps) {
  const main = useRef<HTMLElement>(null);
  useEffect(() => { (field ?? main).current?.focus(); }, [field]);
  return (
    <div className="connect">
      <Frame tone="info" headline={headline} detail={detail} aside={aside && <div className="connect-aside">{aside}</div>} tools={tools} mainRef={main} headlineId={headlineId} way={<Way />}>
        <div className="connect-body">{children}</div>
        <div className="connect-actions row">{actions}</div>
      </Frame>
    </div>
  );
}
