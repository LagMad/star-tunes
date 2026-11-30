/**
 * Phone only: a link shared to Star Tunes from another app (YouTube's Share button). The main window puts
 * it here and opens Links & Downloads, whose link box takes it.
 */
class SharedLink {
  text = $state("");
}

export const sharedLink = new SharedLink();

/** The first web address in shared text (some apps add a title before the link); otherwise the text itself. */
export function linkFromShare(text: string): string {
  return text.match(/https?:\/\/\S+/)?.[0] ?? text.trim();
}
