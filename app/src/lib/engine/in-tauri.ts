/** Inside the Tauri app (its web view has the internals object), not in a browser or the checkers. */
export const inTauri = () => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
