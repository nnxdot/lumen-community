// Round 28 (lane folders): which list draws the folders' dialogs where more than one is on screen (the first drawn).
let seq = 0;
const on = $state<{ ids: number[] }>({ ids: [] });
export const hosts = {
  take() {
    const id = ++seq;
    on.ids = [...on.ids, id];
    return id;
  },
  give(id: number) {
    on.ids = on.ids.filter((x) => x !== id);
  },
  first: () => on.ids[0],
};
