export const NEW_TEAMS = '$new';
import type { App } from '../state/app.svelte';

import { TEAMS_ENABLED } from './enabled';
import { accountOf } from '../account/account.svelte';

export function canOpenTeams(app:App){
  if (!TEAMS_ENABLED) return false;
  const state=accountOf(app).s;
  return !app.client && !app.guest && app.has('account') && state?.builtIn && state.signedIn?.provider==='github';
}

export interface TeamComposer {
  readonly agent: boolean;
  readonly choice: {agentId:string;model?:string;effort?:string}|undefined;
  choose(pick:{agentId:string;model?:string;effort?:string}):void;
  readonly allowed: boolean;
  room: string;
  draft: string;
  placeholder: string;
  submit(text: string): Promise<boolean>;
}

class Route { id = $state(''); }
const routes = new WeakMap<App, Route>();
export function teamRoute(app: App) {
  let route = routes.get(app);
  if (!route) routes.set(app, route = new Route());
  return route;
}
export function openTeams(app: App, id: string) {
  if (canOpenTeams(app)) teamRoute(app).id = id;
}
