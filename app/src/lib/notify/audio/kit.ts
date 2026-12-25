// Keep the six tiny PCM files in one lazy chunk. No media URLs or CSP changes.
import ask from './ask.wav?inline';
import attach from './attach.wav?inline';
import failed from './failed.wav?inline';
import helper from './helper.wav?inline';
import reply from './reply.wav?inline';
import send from './send.wav?inline';

export const clips = { ask, attach, failed, helper, reply, send };
