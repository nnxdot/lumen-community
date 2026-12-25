import type { Entry } from '../../protocol/types';
import { splitReply } from '../../state/inline-reply';
import { replyText } from '../steps/reply-text';

// Edit and Undo turn both keep history up to, but excluding, this prompt.
// Never guess the contents of a previous page.
export function retainedMessage(entries: readonly Entry[], before: string) {
  for (let i = entries.findIndex(e => e.id === before) - 1; i >= 0; i--) {
    const e = entries[i];
    if (e.type === 'notice') continue;
    const words = e.type === 'agent' ? replyText(e.text) : splitReply(e.text).text || e.attachments?.map(a => a.name).join(', ');
    const line = words?.trim().replace(/\s+/g, ' ');
    if (line) return line.length > 120 ? line.slice(0, 119) + '…' : line;
  }
}
