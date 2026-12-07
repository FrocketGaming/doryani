// Build links that Import and Compare builds read. A link copied without its https://
// (pobb.in/abc) is still a link to one of the sites Path of Building reads.
const SCHEME = /^https?:\/\//i;
const SITE = /^(www\.)?(pobb\.in|poe\.ninja|maxroll\.gg|pastebin\.com)\//i;

/** Whether pasted text is a build link rather than a build code. */
export const isLink = (s: string): boolean => SCHEME.test(s.trim()) || SITE.test(s.trim());

/** The link with https:// in front (and no www.), as the download lookup wants it. */
export const withScheme = (s: string): string => (SCHEME.test(s) ? s : `https://${s.replace(/^www\./i, "")}`);
