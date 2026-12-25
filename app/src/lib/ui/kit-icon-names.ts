// The icons the polish needs (POLISH.md, noted 2026-11-24), named here so tools/icons.mjs keeps them in icons.ts
// before every lane has used them. Nothing imports this file. With each: what it stands for in the drawings.
export const KIT_ICONS = [
  'eye', // Plan; a step that read
  'pencil', // Auto-edit; a step that edited
  'file-plus', // a step that wrote a file
  'terminal', // a step that ran a command (the "prompt"); a thread with no project
  'zap', // Auto (the bolt)
  'lock-open', // Full access
  'shield-check', // Allow
  'ban', // Deny
  'arrow-up-right', // Open thread
  'send', // Send to (the paper plane)
  'git-pull-request', // Review the changes
  'align-left', // a review's Conversation tab (lines)
  'file-diff', // a review's Changes tab
  'git-commit-horizontal', // a review's Commits tab
  'message-square', // a review's Comments tab (the bubble); a question
  'plus', // New thread
  'search', // search
  'clock', // Snooze
  'pin', // Pin
  'git-fork', // Fork from here
  'bookmark', // Remember this
  'copy', // Copy
  'arrow-down', // to where the agent is writing
] as const;
