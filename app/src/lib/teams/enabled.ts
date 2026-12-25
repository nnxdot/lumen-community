// Temporarily hide Teams and organization management in every app layout.
// Re-enable here and rebuild. Account entitlements and relay data are independent.
export const TEAMS_ENABLED = false;

// Keep the disabled screens and their styles out of the shipped UI.
export const teamViews = TEAMS_ENABLED ? {
  menuLabel: 'Lumen Teams',
  workspace: () => import('./Workspace.svelte'),
  inbox: () => import('./Inbox.svelte'),
  organization: () => import('./Organization.svelte'),
} : undefined;
