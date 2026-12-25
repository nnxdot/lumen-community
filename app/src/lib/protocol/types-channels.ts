// A bot outside the app (docs/CHANNELS.md): Telegram, Discord and Slack, webhooks. Types only.
import type { Access, Id, Time } from './types';

export type ChannelKind = 'telegram' | 'discord' | 'slack';
export type ChannelState = 'off' | 'connecting' | 'binding' | 'ready' | 'failed';
export interface ChannelOwner {
  id: string;
  name: string;
  at: Time;
}
export interface BotChannel {
  kind: ChannelKind;
  on: boolean;
  /** A token is kept in the system's keystore; it is never sent back. */
  token: boolean;
  appToken?: boolean;
  state: ChannelState;
  problem?: string;
  handle?: string;
  owner?: ChannelOwner;
  /** r17-terms: the account that sent the right code, waiting for her yes (`channel.put` with `confirm`). */
  claim?: ChannelOwner;
  code?: string;
  codeUntil?: Time;
  access: Access;
  approvals?: boolean;
  profile?: string;
}
export interface BotChannels {
  botId: Id;
  channels: BotChannel[];
  keystore: boolean;
}
export interface ChannelPut {
  botId: Id;
  kind: ChannelKind;
  on?: boolean;
  token?: string;
  appToken?: string;
  access?: Access;
  approvals?: boolean;
  bind?: boolean;
  unbind?: boolean;
  /** r17-terms: her answer to `claim`: true makes it the owner; false forgets it and makes a new code. */
  confirm?: boolean;
}
export interface Hook {
  id: Id;
  name: string;
  botId?: Id;
  scheduleId?: Id;
  text?: string;
  access: Access;
  on: boolean;
  perHour: number;
  ci?: boolean;
  createdAt: Time;
  lastAt?: Time;
  count: number;
  refused?: number;
}
