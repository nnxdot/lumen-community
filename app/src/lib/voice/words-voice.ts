// The words of voice (round 9, lane voice): dictation, reading aloud, calls with a bot, and why any of it is off on a
// device. Plain words, whole sentences (UI-RULES.md section 12).

export type Why =
  /** The system has nothing that hears on the device here. */
  | 'none'
  /** The system hears only through a server, which Lumen never uses. */
  | 'online'
  /** On-device speech exists and can be downloaded, with her key. */
  | 'download'
  /** She said no to the microphone, or the system did. */
  | 'denied'
  /** No microphone. */
  | 'no-mic'
  /** Not built on this platform yet. */
  | 'not-built'
  /** No voice of the system's own is installed. */
  | 'no-voices';

export type Os = 'mac' | 'windows' | 'linux' | 'android' | 'ios' | 'browser';

const where: Record<Os, string> = {
  mac: 'this Mac',
  windows: 'this PC',
  linux: 'this computer',
  android: 'this phone',
  ios: 'this iPhone or iPad',
  browser: 'this browser',
};

export const WV = {
  // Dictation in the message box.
  dictate: 'Dictate',
  dictateTip: 'Dictate: say it, and your words go in the box. Nothing is sent until you send it.',
  stopDictating: 'Stop dictating',
  discardDictation: 'Discard dictation',
  listening: 'Listening',
  starting: 'Starting',
  heardNothing: 'Nothing was heard.',
  // Reading aloud.
  readAloud: 'Read aloud',
  stopReading: 'Stop reading',
  // A call with a bot.
  call: (name: string) => `Call ${name}`,
  callTip: (name: string) => `Call ${name}. Audio stays here. Each spoken turn is sent as text.`,
  callPrivacy: 'Audio stays here. Each turn goes to the bot as text.',
  onComputer: (computer: string) => `on ${computer}`,
  speaking: (name: string) => `${name} is speaking`,
  thinking: (name: string) => `${name} is thinking`,
  muted: 'Muted',
  connecting: 'Starting the call',
  you: 'You',
  sayIt: 'Say what you need.',
  mute: 'Mute',
  unmute: 'Unmute',
  speaker: 'Speaker',
  speakerOff: 'Speaker off',
  type: 'Type',
  end: 'End',
  endCall: 'End the call',
  small: 'Keep using the app',
  big: (name: string) => `Back to the call with ${name}`,
  typeHere: (name: string) => `Message ${name}`,
  send: 'Send',
  callEmpty: 'There was no spoken answer. Check the bot chat for results.',
  callFailed: 'The reply failed. Open the bot chat for details.',
  callStopped: 'The reply stopped.',
  callAudio: 'Audio playback failed. The reply is shown here. Tap Speaker to try again.',
  callMissing: 'I couldn’t confirm a reply. Check the bot chat before trying again.',
  callWaiting: 'Answer the pending question or approval in Lumen first.',
  callBusy: (name: string) => `${name} is busy. Say it again in a moment.`,
  allowOnce: 'Allow once',
  deny: 'Deny',
  asksToRun: (agent: string) => `${agent} · asks to run a command`,
  asksTo: (agent: string) => `${agent} · asks you`,
  tooLongHere: 'The command is too long to show here. Open the thread to see it all.',
  openThread: 'Open the thread',
  openChat: 'Open the chat',
  noSpeaker: (name: string) => `${name}'s answers are written here; this device has no voice to read them.`,
  // The call's line in the chat.
  callLine: (len: string) => `Call · ${len}`,
  callWhat: (n: number) => (n === 1 ? 'One thing said' : `${n} things said`),
  showSaid: 'Show what was said',
  hideSaid: 'Hide what was said',
  nothingSaid: 'Nothing was said.',
  // Settings.
  voiceHead: 'Voice',
  dictation: 'Dictation',
  dictationCalls: 'Dictation and calls',
  tryVoice: 'Try the voice',
  hearHelp: 'One sentence, in the voice and pace chosen.',
  dictationOn: (os: Os) => `On ${where[os]}, speech recognition runs locally.`,
  calls: 'Calls with bots',
  callsOn: 'Calls send each spoken turn as text to the bot.',
  readReplies: 'Read replies aloud',
  readRepliesHelp: 'Each reply in the thread on screen is read as it finishes.',
  voice: 'Voice',
  systemVoice: "The system's own",
  pace: 'Pace',
  paces: { slow: 'Slower', usual: 'Usual', fast: 'Faster' } as Record<'slow' | 'usual' | 'fast', string>,
  hear: 'Hear it',
  sample: (name: string) => `This is how ${name} sounds.`,
  sampleYou: 'This is how replies sound.',
  botVoice: 'Voice on this device',
  botVoiceHelp: 'How its answers sound in a call. Each device has its own voices.',
  getSpeech: 'Download speech',
  gettingSpeech: 'Downloading speech',
  getSpeechHelp: (os: Os) => `${cap(where[os])} can hear you on the device once its speech is downloaded. It is downloaded once, when you press the key; after that it works offline.`,
  why: (w: Why, os: Os): string => {
    switch (w) {
      case 'online':
        return `${cap(where[os])} recognises speech only through a server, and Lumen never uploads audio, so it is off here.`;
      case 'download':
        return `${cap(where[os])} can recognise speech on the device once it is downloaded.`;
      case 'denied':
        return "Lumen doesn't have permission to use the microphone. Allow it in the system's settings, then press the key again.";
      case 'no-mic':
        return `No microphone was found on ${where[os]}.`;
      case 'not-built':
        return `Speech on ${where[os]} is not built yet.`;
      case 'no-voices':
        return `${cap(where[os])} has no voice of its own installed, so nothing is read aloud.`;
      default:
        return `${cap(where[os])} has no speech recognition that works on the device, so it is off here.`;
    }
  },
  failed: 'Listening stopped. Press the key to try again.',
};

function cap(s: string) {
  return s.charAt(0).toUpperCase() + s.slice(1);
}

/** A call's length as a clock: 0:08, 12:05, 1:02:09 (the engine's `call::length`). */
export function clockOf(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  const h = Math.floor(s / 3600),
    m = Math.floor(s / 60) % 60,
    r = s % 60;
  const two = (n: number) => String(n).padStart(2, '0');
  return h ? `${h}:${two(m)}:${two(r)}` : `${m}:${two(r)}`;
}
