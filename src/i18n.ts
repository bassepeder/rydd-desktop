const en = {
  inbox: "Inbox",
  today: "Today",
  upcoming: "Upcoming",
  anytime: "Anytime",
  someday: "Someday",
  logbook: "Logbook",
  trash: "Trash",
  newList: "New List",
};

const nb: typeof en = {
  inbox: "Innboks",
  today: "I dag",
  upcoming: "Kommende",
  anytime: "Når som helst",
  someday: "En gang",
  logbook: "Loggbok",
  trash: "Papirkurv",
  newList: "Ny liste",
};

export type Key = keyof typeof en;

export const locale: string = (window as any).__RYDD_LOCALE__ || navigator.language || "en";
const norwegian = /^(nb|nn|no)\b/i.test(locale);
const strings = norwegian ? nb : en;

export function t(key: Key, ...args: (string | number)[]): string {
  return strings[key].replace(/%(\d)/g, (_, i) => String(args[Number(i) - 1] ?? ""));
}
