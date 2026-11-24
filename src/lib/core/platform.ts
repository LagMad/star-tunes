/** True on a phone. The app is the same code everywhere; only the layout and a few controls differ. */
export const isMobile = typeof navigator !== "undefined" && /Android|iPhone|iPad/i.test(navigator.userAgent);
