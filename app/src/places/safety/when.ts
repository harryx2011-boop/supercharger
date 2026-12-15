import { toDate } from "@/features/dashboard/levels"

/** "Mon 30 Nov 10:42" for a unix time in seconds or milliseconds. */
export const when = (t: number) => toDate(t).toLocaleString("en-GB", { weekday: "short", day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" }).replace(",", "")
