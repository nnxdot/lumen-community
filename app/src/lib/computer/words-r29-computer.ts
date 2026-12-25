// r29-computer (item 128): the live card's done state, once the turn that used the app has ended.
export const WCU29 = {
  used: (app: string) => `Used ${app}`,
  done: (app: string) => `Done using ${app}`,
};
