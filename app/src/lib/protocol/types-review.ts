// Round 28 (lane review, Sam's 111): the Review page built on her repositories. The engine's types are
// crates/lumen-proto/src/review_board.rs; these must match them exactly. Written by hand, as types.ts is.
import type { ErrorBody, Id, Time } from './types';
import type { IssueRow, PrCheck, PrRow } from './types-github';

type Empty = Record<string, never>;

/** A repository's default branch as its last checks left it (`unknown`: no checks, or not read). */
export type BoardHealth = 'passing' | 'failing' | 'pending' | 'unknown';
/** Why an open pull request is on her board. */
export type BoardWhy = 'mine' | 'asked' | 'agent' | 'other';
/** Which of GitHub's security lists an alert is from. */
export type SecurityKind = 'dependabot' | 'code' | 'secret';
export type AlertLevel = 'critical' | 'high' | 'medium' | 'low' | 'none';
/** Why a list could not be read: the sign-in's permission, off for the repository, or something else. */
export type GapWhy = 'scope' | 'off' | 'failed';

export interface BoardRepo {
  repo: string;
  projectId?: Id;
  health: BoardHealth;
  branch?: string;
  error?: string;
}
export interface BoardPr extends PrRow {
  repo: string;
  projectId?: Id;
  why: BoardWhy;
  failing?: PrCheck[];
}
export interface BoardIssue extends IssueRow {
  repo: string;
  projectId?: Id;
  threadId?: Id;
}
export interface BoardAlert {
  repo: string;
  projectId?: Id;
  kind: SecurityKind;
  number: number;
  title: string;
  level: AlertLevel;
  package?: string;
  range?: string;
  fixedIn?: string;
  path?: string;
  url: string;
  at: Time;
  threadId?: Id;
}
export interface BoardGap {
  repo: string;
  kind: SecurityKind;
  why: GapWhy;
}
export interface BoardPage {
  repo: string;
  prs: boolean;
  after: string;
}
export interface ReviewBoard {
  next?: BoardPage[];
  at: Time;
  login?: string;
  repos: BoardRepo[];
  prs: BoardPr[];
  issues: BoardIssue[];
  alerts: BoardAlert[];
  gaps?: BoardGap[];
  /** Round 29: GitHub is being read again behind this board; the `review.board` event brings what it reads. */
  reading?: boolean;
}
export interface ReviewLinkParams {
  repo: string;
  kind: 'issue' | 'alert';
  number: number;
  alert?: SecurityKind;
  /** Absent: the link is taken away. */
  threadId?: Id;
}

/** Round 29: a read behind a kept board ended: the new board, or why it could not be read (`unavailable`: signed out
 *  or gh missing, the kept board let go). */
export interface ReviewBoardEvents {
  'review.board': { board?: ReviewBoard; error?: ErrorBody };
}

export interface ReviewBoardMethods {
  'review.board': { params: { fresh?: boolean; page?: BoardPage }; reply: ReviewBoard };
  'review.link': { params: ReviewLinkParams; reply: Empty };
}
