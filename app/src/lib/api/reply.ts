// The words for a change that did not happen. The elevated CLI answers "cancelled" when the user
// declines the Windows prompt, as an error or as `{ok:false, message}`; both read the same.
export const DECLINED = "You said no to the Windows prompt, so nothing changed."

export const failText = (message: string | undefined, fallback: string) => (message === "cancelled" ? DECLINED : (message ?? fallback))
