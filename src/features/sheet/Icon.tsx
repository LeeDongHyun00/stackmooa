const LINES = { right: "M8 5l5 5-5 5", close: "M5 5l10 10M15 5 5 15", out: "M7 5h8v8M15 5 5.5 14.5", pause: "M7 5v10M13 5v10", play: "M7 4.5v11l8-5.5z" };

/** Decoration only: the button around it carries the words. */
export const Icon = ({ name }: { name: keyof typeof LINES }) => <svg className="icon" viewBox="0 0 20 20" aria-hidden="true"><path d={LINES[name]} /></svg>;
