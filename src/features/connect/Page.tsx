import "./connect.css";
import { type ReactNode, useEffect, useRef } from "react";
import { Frame } from "../../screens/Frame.tsx";

export interface PageProps {
  headline: string;
  detail: string;
  children?: ReactNode;
  /** The answers to the question of this page. The main one comes first. */
  actions: ReactNode;
  aside?: ReactNode;
  tools: ReactNode;
}

/** One question. Whoever comes from the page before starts at the top of this one, also with a screen reader. */
export function Page({ headline, detail, children, actions, aside, tools }: PageProps) {
  const main = useRef<HTMLElement>(null);
  useEffect(() => { main.current?.focus(); }, []);
  return (
    <div className="connect">
      <Frame tone="info" headline={headline} detail={detail} aside={aside && <div className="connect-aside">{aside}</div>} tools={tools} mainRef={main}>
        <div className="connect-body">{children}</div>
        <div className="connect-actions row">{actions}</div>
      </Frame>
    </div>
  );
}
