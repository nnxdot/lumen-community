// Session-local and shared by the desktop and touch thread menus. Preserve
// engine availability and the original order of all other commands.
let recent: string[] = [];
export function usedTool(id: string) {
  recent = [id, ...recent.filter(key => key !== id)].slice(0, 2);
}
export function recentFirst<T extends { id: string }>(tools: T[]): T[] {
  const rank = (id: string) => recent.includes(id) ? recent.indexOf(id) : recent.length;
  return [...tools].sort((a, b) => rank(a.id) - rank(b.id));
}
