// Round 15, lane visuals (part 6; Sam on web pictures: "doesnt matter", so: asked once per thread, with Always kept
// as a setting, off by default). A picture a reply names on the web is not loaded until the person says so: once
// for the thread it is in (until the app closes), or Always (Settings, Appearance, "Pictures from the web"), a
// preference of this device kept as the effects are. Loading one tells that site this device's address; nothing
// else of Lumen's reaches it (no cookie, no referrer).
const KEY = 'lumen.webPictures';
const read = () => {
  try {
    return localStorage.getItem(KEY) === 'always';
  } catch {
    return false;
  }
};
export const web = $state({ always: read(), threads: [] as string[] });

export const webAllowed = (thread: string | undefined) => web.always || (!!thread && web.threads.includes(thread));
export function allowThread(thread: string | undefined) {
  if (thread && !web.threads.includes(thread)) web.threads.push(thread);
}
export function setAlways(on: boolean) {
  web.always = on;
  try {
    if (on) localStorage.setItem(KEY, 'always');
    else localStorage.removeItem(KEY);
  } catch {
    /* a browser that keeps nothing: on for this run only */
  }
}
/** The row's words (Settings, Appearance). */
export const WW = {
  row: 'Pictures from the web',
  help: 'Load a picture a reply links to on the web without asking. It tells that site this device’s address.',
};
